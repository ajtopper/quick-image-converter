use crate::path_planner::ConversionJob;
use crate::settings::{AppSettings, OutputFormat, ResizeMode};
use fast_image_resize::images::Image as FirImage;
use fast_image_resize::{IntoImageView, PixelType, ResizeOptions, Resizer};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Rgb, RgbImage, RgbaImage};
use img_parts::{webp::WebP as WebPContainer, Bytes, ImageEXIF, ImageICC};
use serde::Serialize;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemResult {
    pub src_path: String,
    pub file_name: String,
    pub out_path: Option<String>,
    pub out_name: Option<String>,
    pub out_dir: String,
    pub src_dims: String,
    pub dst_dims: Option<String>,
    pub src_bytes: u64,
    pub dst_bytes: Option<u64>,
    pub ok: bool,
    pub renamed_conflict: bool,
    pub error: Option<String>,
}

pub fn compute_target_dims(src_w: u32, src_h: u32, settings: &AppSettings) -> (u32, u32) {
    if settings.preserve_resolution || src_w == 0 || src_h == 0 {
        return (src_w, src_h);
    }
    match settings.resize_mode {
        ResizeMode::Px => {
            let max = settings.max_px.max(16);
            if src_w <= max && src_h <= max {
                return (src_w, src_h);
            }
            let scale = (max as f64 / src_w as f64).min(max as f64 / src_h as f64);
            let dst_w = ((src_w as f64 * scale).round() as u32).max(1);
            let dst_h = ((src_h as f64 * scale).round() as u32).max(1);
            (dst_w, dst_h)
        }
        ResizeMode::Percent => {
            let pct = settings.scale_percent.clamp(5, 100);
            if pct >= 100 {
                return (src_w, src_h);
            }
            let factor = pct as f64 / 100.0;
            let dst_w = ((src_w as f64 * factor).round() as u32).max(1);
            let dst_h = ((src_h as f64 * factor).round() as u32).max(1);
            (dst_w, dst_h)
        }
    }
}

fn composite_over_white(rgba: &RgbaImage) -> RgbImage {
    let (w, h) = rgba.dimensions();
    let mut rgb = RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let [r, g, b, a] = px.0;
        let alpha = a as u16;
        let inv = 255 - alpha;
        let out_r = ((r as u16 * alpha + 255 * inv) / 255) as u8;
        let out_g = ((g as u16 * alpha + 255 * inv) / 255) as u8;
        let out_b = ((b as u16 * alpha + 255 * inv) / 255) as u8;
        rgb.put_pixel(x, y, Rgb([out_r, out_g, out_b]));
    }
    rgb
}

fn normalize_8bit(img: DynamicImage) -> DynamicImage {
    match img {
        DynamicImage::ImageLuma8(_)
        | DynamicImage::ImageLumaA8(_)
        | DynamicImage::ImageRgb8(_)
        | DynamicImage::ImageRgba8(_) => img,
        other if other.color().has_alpha() => DynamicImage::ImageRgba8(other.to_rgba8()),
        other => DynamicImage::ImageRgb8(other.to_rgb8()),
    }
}

fn resize_if_needed(
    resizer: &mut Resizer,
    img: DynamicImage,
    dst_w: u32,
    dst_h: u32,
) -> Result<DynamicImage, String> {
    if img.width() == dst_w && img.height() == dst_h {
        return Ok(img);
    }
    let normalized = normalize_8bit(img);
    let pixel_type = normalized
        .pixel_type()
        .unwrap_or(if normalized.color().has_alpha() {
            PixelType::U8x4
        } else {
            PixelType::U8x3
        });

    let mut dst_img = FirImage::new(dst_w, dst_h, pixel_type);
    resizer
        .resize(&normalized, &mut dst_img, &ResizeOptions::default())
        .map_err(|e| format!("Falha ao redimensionar imagem: {e}"))?;

    let buf = dst_img.into_vec();
    match pixel_type {
        PixelType::U8 => image::GrayImage::from_raw(dst_w, dst_h, buf)
            .map(DynamicImage::ImageLuma8),
        PixelType::U8x2 => image::GrayAlphaImage::from_raw(dst_w, dst_h, buf)
            .map(DynamicImage::ImageLumaA8),
        PixelType::U8x3 => RgbImage::from_raw(dst_w, dst_h, buf)
            .map(DynamicImage::ImageRgb8),
        PixelType::U8x4 => RgbaImage::from_raw(dst_w, dst_h, buf)
            .map(DynamicImage::ImageRgba8),
        _ => None,
    }
    .ok_or_else(|| "Falha ao reconstruir buffer redimensionado".to_string())
}

fn encode_jpeg(
    img: &DynamicImage,
    quality: u8,
    icc_profile: Option<Vec<u8>>,
    exif_bytes: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let rgb_img = if img.color().has_alpha() {
        composite_over_white(&img.to_rgba8())
    } else {
        img.to_rgb8()
    };
    let (w, h) = rgb_img.dimensions();
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    if let Some(icc) = icc_profile {
        let _ = encoder.set_icc_profile(icc);
    }
    if let Some(exif) = exif_bytes {
        if exif.len() <= 65_527 {
            let _ = encoder.set_exif_metadata(exif);
        }
    }
    encoder
        .write_image(rgb_img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("Falha ao codificar JPEG: {e}"))?;
    Ok(out)
}

fn encode_webp(
    img: &DynamicImage,
    quality: u8,
    icc_profile: Option<Vec<u8>>,
    exif_bytes: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let lossless = quality >= 100;
    let q = quality.clamp(1, 100) as f32;

    let raw_webp: Vec<u8> = if img.color().has_alpha() {
        let rgba = img.to_rgba8();
        let encoder = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
        encoder
            .encode_simple(lossless, q)
            .map_err(|e| format!("Falha ao codificar WebP RGBA: {e:?}"))?
            .to_vec()
    } else {
        let rgb = img.to_rgb8();
        let encoder = webp::Encoder::from_rgb(rgb.as_raw(), rgb.width(), rgb.height());
        encoder
            .encode_simple(lossless, q)
            .map_err(|e| format!("Falha ao codificar WebP RGB: {e:?}"))?
            .to_vec()
    };

    if icc_profile.is_none() && exif_bytes.is_none() {
        return Ok(raw_webp);
    }

    let mut container = WebPContainer::from_bytes(Bytes::from(raw_webp))
        .map_err(|e| format!("Falha ao montar container WebP: {e}"))?;
    if let Some(icc) = icc_profile {
        container.set_icc_profile(Some(Bytes::from(icc)));
    }
    if let Some(exif) = exif_bytes {
        container.set_exif(Some(Bytes::from(exif)));
    }

    let mut out = Vec::new();
    container
        .encoder()
        .write_to(&mut out)
        .map_err(|e| format!("Falha ao gravar metadados WebP: {e}"))?;
    Ok(out)
}

fn encode_png(
    img: &DynamicImage,
    strip_exif: bool,
    icc_profile: Option<Vec<u8>>,
    exif_bytes: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let mut raw_png = Vec::new();
    let mut encoder =
        PngEncoder::new_with_quality(&mut raw_png, CompressionType::Fast, FilterType::Adaptive);
    if let Some(icc) = icc_profile {
        let _ = encoder.set_icc_profile(icc);
    }
    if !strip_exif {
        if let Some(exif) = exif_bytes {
            let _ = encoder.set_exif_metadata(exif);
        }
    }

    let normalized = normalize_8bit(img.clone());
    normalized
        .write_with_encoder(encoder)
        .map_err(|e| format!("Falha ao codificar PNG: {e}"))?;

    let mut opts = oxipng::Options::from_preset(2);
    opts.strip = if strip_exif {
        oxipng::StripChunks::Safe
    } else {
        oxipng::StripChunks::None
    };

    oxipng::optimize_from_memory(&raw_png, &opts)
        .map_err(|e| format!("Falha ao otimizar PNG: {e}"))
}

fn write_atomic_output(dest_path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = dest_path
        .parent()
        .ok_or_else(|| "Caminho de saída sem diretório pai".to_string())?;

    if let Err(e) = fs::create_dir_all(parent) {
        return Err(map_io_error("criar pasta de saída", &e));
    }

    let file_name = dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));

    if let Err(e) = fs::write(&tmp_path, bytes) {
        let _ = fs::remove_file(&tmp_path);
        return Err(map_io_error("gravar arquivo convertido", &e));
    }
    if let Err(e) = fs::rename(&tmp_path, dest_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(map_io_error("finalizar arquivo convertido", &e));
    }
    Ok(())
}

fn map_io_error(action: &str, err: &std::io::Error) -> String {
    if err.kind() == ErrorKind::PermissionDenied {
        format!(
            "Sem permissão de escrita ao {action}. Selecione uma Pasta de Destino Customizada."
        )
    } else {
        format!("Erro de E/S ao {action}: {err}")
    }
}

pub fn process_single_job(
    resizer: &mut Resizer,
    job: &ConversionJob,
    settings: &AppSettings,
) -> ItemResult {
    let file_name = job
        .src_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("imagem")
        .to_string();
    let out_dir = job
        .dest_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let src_bytes = fs::metadata(&job.src_path).map(|m| m.len()).unwrap_or(0);

    let src_stem = job
        .src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let dst_stem = job
        .dest_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let renamed_conflict = src_stem != dst_stem;

    let fail = |msg: String, src_dims: String| ItemResult {
        src_path: job.src_path.to_string_lossy().to_string(),
        file_name: file_name.clone(),
        out_path: None,
        out_name: None,
        out_dir: out_dir.clone(),
        src_dims,
        dst_dims: None,
        src_bytes,
        dst_bytes: None,
        ok: false,
        renamed_conflict,
        error: Some(msg),
    };

    let reader = match ImageReader::open(&job.src_path) {
        Ok(r) => r,
        Err(e) => return fail(map_io_error("abrir imagem original", &e), String::new()),
    };
    let reader = match reader.with_guessed_format() {
        Ok(r) => r,
        Err(e) => return fail(format!("Formato de imagem inválido: {e}"), String::new()),
    };
    let mut decoder = match reader.into_decoder() {
        Ok(d) => d,
        Err(e) => return fail(format!("Não foi possível decodificar imagem: {e}"), String::new()),
    };

    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let icc_profile = decoder.icc_profile().ok().flatten();
    let mut exif_bytes = if settings.strip_exif {
        None
    } else {
        decoder.exif_metadata().ok().flatten()
    };

    let mut img = match DynamicImage::from_decoder(decoder) {
        Ok(i) => i,
        Err(e) => return fail(format!("Erro ao ler pixels da imagem: {e}"), String::new()),
    };

    img.apply_orientation(orientation);
    if let Some(ref mut exif) = exif_bytes {
        let _ = Orientation::remove_from_exif_chunk(exif);
    }

    let (src_w, src_h) = (img.width(), img.height());
    let src_dims = format!("{src_w}×{src_h}");
    let (dst_w, dst_h) = compute_target_dims(src_w, src_h, settings);

    let processed = match resize_if_needed(resizer, img, dst_w, dst_h) {
        Ok(p) => p,
        Err(e) => return fail(e, src_dims),
    };

    let encoded = match settings.format {
        OutputFormat::Jpeg => encode_jpeg(&processed, settings.quality, icc_profile, exif_bytes),
        OutputFormat::Webp => encode_webp(&processed, settings.quality, icc_profile, exif_bytes),
        OutputFormat::Png => encode_png(&processed, settings.strip_exif, icc_profile, exif_bytes),
    };

    let bytes = match encoded {
        Ok(b) => b,
        Err(e) => return fail(e, src_dims),
    };

    if let Err(e) = write_atomic_output(&job.dest_path, &bytes) {
        return fail(e, src_dims);
    }

    let out_name = job
        .dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string());

    ItemResult {
        src_path: job.src_path.to_string_lossy().to_string(),
        file_name,
        out_path: Some(job.dest_path.to_string_lossy().to_string()),
        out_name,
        out_dir,
        src_dims,
        dst_dims: Some(format!("{dst_w}×{dst_h}")),
        src_bytes,
        dst_bytes: Some(bytes.len() as u64),
        ok: true,
        renamed_conflict,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba};
    use tempfile::tempdir;

    #[test]
    fn target_dims_never_upscale_and_preserve_aspect_ratio() {
        let px_settings = AppSettings {
            preserve_resolution: false,
            resize_mode: ResizeMode::Px,
            max_px: 1000,
            ..Default::default()
        };
        assert_eq!(compute_target_dims(800, 600, &px_settings), (800, 600));
        assert_eq!(compute_target_dims(4000, 2000, &px_settings), (1000, 500));

        let pct_settings = AppSettings {
            preserve_resolution: false,
            resize_mode: ResizeMode::Percent,
            scale_percent: 50,
            ..Default::default()
        };
        assert_eq!(compute_target_dims(1000, 500, &pct_settings), (500, 250));
    }

    #[test]
    fn converts_transparent_png_to_webp_lossy_and_lossless_and_jpeg_over_white() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("alpha.png");
        let mut img = RgbaImage::new(40, 20);
        // Half transparent red, half fully transparent (dirty black RGB)
        for x in 0..40 {
            for y in 0..20 {
                let px = if x < 20 {
                    Rgba([255, 0, 0, 255])
                } else {
                    Rgba([0, 0, 0, 0])
                };
                img.put_pixel(x, y, px);
            }
        }
        DynamicImage::ImageRgba8(img)
            .save_with_format(&src, ImageFormat::Png)
            .unwrap();

        let mut resizer = Resizer::new();

        // 1. WebP lossless (quality 100) + resize down
        let dest_webp = dir.path().join("out_lossless.webp");
        let job_webp = ConversionJob {
            src_path: src.clone(),
            dest_path: dest_webp.clone(),
        };
        let webp_settings = AppSettings {
            format: OutputFormat::Webp,
            quality: 100,
            preserve_resolution: false,
            resize_mode: ResizeMode::Percent,
            scale_percent: 50,
            ..Default::default()
        };
        let res_webp = process_single_job(&mut resizer, &job_webp, &webp_settings);
        assert!(res_webp.ok, "webp failed: {:?}", res_webp.error);
        assert_eq!(res_webp.dst_dims.as_deref(), Some("20×10"));
        let decoded_webp = ImageReader::open(&dest_webp).unwrap().decode().unwrap();
        assert_eq!((decoded_webp.width(), decoded_webp.height()), (20, 10));
        assert!(decoded_webp.color().has_alpha());

        // 2. JPEG composites transparent region over white instead of black
        let dest_jpg = dir.path().join("out.jpg");
        let job_jpg = ConversionJob {
            src_path: src,
            dest_path: dest_jpg.clone(),
        };
        let jpg_settings = AppSettings {
            format: OutputFormat::Jpeg,
            quality: 95,
            ..Default::default()
        };
        let res_jpg = process_single_job(&mut resizer, &job_jpg, &jpg_settings);
        assert!(res_jpg.ok, "jpeg failed: {:?}", res_jpg.error);
        let decoded_jpg = ImageReader::open(&dest_jpg).unwrap().decode().unwrap().to_rgb8();
        let bg_pixel = decoded_jpg.get_pixel(35, 10).0;
        assert!(
            bg_pixel[0] > 240 && bg_pixel[1] > 240 && bg_pixel[2] > 240,
            "expected white background on transparent area, got {:?}",
            bg_pixel
        );
    }

    #[test]
    fn applies_exif_orientation_and_resets_tag_when_preserved() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("rotated.jpg");
        // Create 20x10 RGB JPEG with EXIF Orientation = 6 (90° CW -> visual becomes 10x20)
        let img = RgbImage::from_pixel(20, 10, Rgb([10, 120, 240]));
        let mut raw_jpg = Vec::new();
        // Minimal little-endian TIFF EXIF with Orientation=6 (tag 0x0112, SHORT=3, count=1, value=6)
        let exif_tiff: Vec<u8> = vec![
            b'I', b'I', 0x2A, 0x00, // TIFF LE header
            0x08, 0x00, 0x00, 0x00, // IFD0 offset = 8
            0x01, 0x00,             // 1 entry
            0x12, 0x01,             // Tag 0x0112 (Orientation)
            0x03, 0x00,             // Type SHORT
            0x01, 0x00, 0x00, 0x00, // Count 1
            0x06, 0x00, 0x00, 0x00, // Value 6
            0x00, 0x00, 0x00, 0x00, // Next IFD = 0
        ];
        let mut enc = JpegEncoder::new_with_quality(&mut raw_jpg, 90);
        enc.set_exif_metadata(exif_tiff).unwrap();
        enc.write_image(img.as_raw(), 20, 10, image::ExtendedColorType::Rgb8)
            .unwrap();
        fs::write(&src, raw_jpg).unwrap();

        let dest = dir.path().join("fixed.png");
        let job = ConversionJob {
            src_path: src,
            dest_path: dest.clone(),
        };
        let settings = AppSettings {
            format: OutputFormat::Png,
            strip_exif: false,
            ..Default::default()
        };
        let mut resizer = Resizer::new();
        let res = process_single_job(&mut resizer, &job, &settings);
        assert!(res.ok, "png failed: {:?}", res.error);
        assert_eq!(res.src_dims, "10×20");

        let mut decoder = ImageReader::open(&dest).unwrap().into_decoder().unwrap();
        assert_eq!(decoder.orientation().unwrap(), Orientation::NoTransforms);
    }
}
