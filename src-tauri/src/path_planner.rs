use crate::settings::AppSettings;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_SUBDIR: &str = "quick-converted-images";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionJob {
    pub src_path: PathBuf,
    pub dest_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchPlan {
    pub jobs: Vec<ConversionJob>,
    pub skipped_non_images: usize,
}

#[derive(Debug)]
struct DiscoveredInput {
    src_path: PathBuf,
    default_out_dir: PathBuf,
    custom_rel_dir: Option<PathBuf>,
}

pub fn is_supported_image_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tif" | "tiff" | "gif"
    )
}

fn is_hidden_entry(path: &Path, meta: &fs::Metadata) -> bool {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        if name.starts_with('.') {
            return true;
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        if (meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0 {
            return true;
        }
    }
    let _ = meta;
    false
}

fn is_default_output_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case(DEFAULT_SUBDIR))
        .unwrap_or(false)
}

fn collect_from_folder(
    root_folder: &Path,
    current_dir: &Path,
    out: &mut Vec<DiscoveredInput>,
    skipped_non_images: &mut usize,
) {
    let Ok(entries) = fs::read_dir(current_dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();

    let folder_name = root_folder
        .file_name()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dropped-folder"));

    for entry_path in paths {
        let Ok(meta) = fs::symlink_metadata(&entry_path) else {
            continue;
        };
        if meta.file_type().is_symlink() || is_hidden_entry(&entry_path, &meta) {
            continue;
        }
        if meta.is_dir() {
            if is_default_output_dir(&entry_path) {
                continue;
            }
            collect_from_folder(root_folder, &entry_path, out, skipped_non_images);
        } else if meta.is_file() {
            if !is_supported_image_extension(&entry_path) {
                *skipped_non_images += 1;
                continue;
            }
            let rel_parent = entry_path
                .parent()
                .and_then(|p| p.strip_prefix(root_folder).ok())
                .unwrap_or_else(|| Path::new(""));

            let default_out_dir = root_folder.join(DEFAULT_SUBDIR).join(rel_parent);
            let custom_rel_dir = Some(folder_name.join(rel_parent));
            out.push(DiscoveredInput {
                src_path: entry_path,
                default_out_dir,
                custom_rel_dir,
            });
        }
    }
}

fn normalize_conflict_key(path: &Path) -> String {
    #[cfg(windows)]
    {
        path.to_string_lossy().to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        path.to_string_lossy().to_string()
    }
}

fn resolve_unique_dest(
    out_dir: &Path,
    stem: &str,
    out_ext: &str,
    overwrite_existing: bool,
    reserved: &mut HashSet<String>,
) -> PathBuf {
    let mut index: usize = 0;
    loop {
        let filename = if index == 0 {
            format!("{stem}.{out_ext}")
        } else {
            format!("{stem}_{index}.{out_ext}")
        };
        let candidate = out_dir.join(filename);
        let key = normalize_conflict_key(&candidate);
        let taken_in_batch = reserved.contains(&key);
        let taken_on_disk = !overwrite_existing && candidate.exists();

        if !taken_in_batch && !taken_on_disk {
            reserved.insert(key);
            return candidate;
        }
        index += 1;
    }
}

pub fn plan_batch(dropped_paths: &[PathBuf], settings: &AppSettings) -> BatchPlan {
    let mut discovered = Vec::new();
    let mut skipped_non_images = 0usize;

    for raw in dropped_paths {
        let Ok(meta) = fs::symlink_metadata(raw) else {
            continue;
        };
        if meta.file_type().is_symlink() || is_hidden_entry(raw, &meta) {
            continue;
        }
        if meta.is_dir() {
            collect_from_folder(raw, raw, &mut discovered, &mut skipped_non_images);
        } else if meta.is_file() {
            if !is_supported_image_extension(raw) {
                skipped_non_images += 1;
                continue;
            }
            let Some(parent) = raw.parent() else {
                continue;
            };
            discovered.push(DiscoveredInput {
                src_path: raw.clone(),
                default_out_dir: parent.join(DEFAULT_SUBDIR),
                custom_rel_dir: None,
            });
        }
    }

    let out_ext = settings.format.extension();
    let custom_dir = settings.active_custom_dir();
    let mut reserved = HashSet::new();
    let mut jobs = Vec::with_capacity(discovered.len());

    for item in discovered {
        let stem = item
            .src_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image");

        let out_dir = match custom_dir {
            Some(base) => match item.custom_rel_dir {
                Some(rel) => base.join(rel),
                None => base.to_path_buf(),
            },
            None => item.default_out_dir,
        };

        let dest_path = resolve_unique_dest(
            &out_dir,
            stem,
            out_ext,
            settings.overwrite_existing,
            &mut reserved,
        );

        jobs.push(ConversionJob {
            src_path: item.src_path,
            dest_path,
        });
    }

    BatchPlan {
        jobs,
        skipped_non_images,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::OutputFormat;
    use tempfile::tempdir;

    #[test]
    fn loose_file_uses_parent_quick_converted_images_and_skips_non_images() {
        let dir = tempdir().unwrap();
        let img = dir.path().join("photo.jpg");
        let txt = dir.path().join("notes.txt");
        fs::write(&img, b"fake").unwrap();
        fs::write(&txt, b"hello").unwrap();

        let settings = AppSettings::default();
        let plan = plan_batch(&[img.clone(), txt], &settings);

        assert_eq!(plan.skipped_non_images, 1);
        assert_eq!(plan.jobs.len(), 1);
        assert_eq!(plan.jobs[0].src_path, img);
        assert_eq!(
            plan.jobs[0].dest_path,
            dir.path().join("quick-converted-images").join("photo.webp")
        );
    }

    #[test]
    fn dropped_folder_preserves_subfolders_and_ignores_previous_output_and_hidden() {
        let dir = tempdir().unwrap();
        let trip = dir.path().join("Viagem");
        let day1 = trip.join("Dia1");
        let prev_out = trip.join("quick-converted-images");
        let hidden_dir = trip.join(".hidden");
        fs::create_dir_all(&day1).unwrap();
        fs::create_dir_all(&prev_out).unwrap();
        fs::create_dir_all(&hidden_dir).unwrap();

        let a = day1.join("praia.png");
        let b = prev_out.join("old.webp");
        let c = hidden_dir.join("secret.jpg");
        fs::write(&a, b"1").unwrap();
        fs::write(&b, b"2").unwrap();
        fs::write(&c, b"3").unwrap();

        let plan = plan_batch(&[trip.clone()], &AppSettings::default());
        assert_eq!(plan.jobs.len(), 1);
        assert_eq!(
            plan.jobs[0].dest_path,
            trip.join("quick-converted-images")
                .join("Dia1")
                .join("praia.webp")
        );
    }

    #[test]
    fn custom_dir_preserves_dropped_folder_name_and_resolves_batch_collisions() {
        let dir = tempdir().unwrap();
        let d1 = dir.path().join("D1");
        let d2 = dir.path().join("D2");
        let trip = dir.path().join("Viagem");
        let trip_sub = trip.join("Dia1");
        let custom = dir.path().join("CustomOut");
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        fs::create_dir_all(&trip_sub).unwrap();
        fs::create_dir_all(&custom).unwrap();

        let f1 = d1.join("foto.jpg");
        let f2 = d2.join("foto.png");
        let f3 = trip_sub.join("foto.jpg");
        fs::write(&f1, b"1").unwrap();
        fs::write(&f2, b"2").unwrap();
        fs::write(&f3, b"3").unwrap();

        let settings = AppSettings {
            format: OutputFormat::Jpeg,
            use_custom_dir: true,
            custom_dir: Some(custom.to_string_lossy().to_string()),
            ..Default::default()
        };

        let plan = plan_batch(&[f1, f2, trip], &settings);
        assert_eq!(plan.jobs.len(), 3);
        assert_eq!(plan.jobs[0].dest_path, custom.join("foto.jpg"));
        assert_eq!(plan.jobs[1].dest_path, custom.join("foto_1.jpg"));
        assert_eq!(
            plan.jobs[2].dest_path,
            custom.join("Viagem").join("Dia1").join("foto.jpg")
        );
    }

    #[test]
    fn respects_overwrite_flag_for_existing_files_on_disk() {
        let dir = tempdir().unwrap();
        let img = dir.path().join("pic.png");
        let out_dir = dir.path().join("quick-converted-images");
        fs::create_dir_all(&out_dir).unwrap();
        fs::write(&img, b"src").unwrap();
        fs::write(out_dir.join("pic.webp"), b"existing").unwrap();

        let no_overwrite = AppSettings::default();
        let plan_safe = plan_batch(&[img.clone()], &no_overwrite);
        assert_eq!(plan_safe.jobs[0].dest_path, out_dir.join("pic_1.webp"));

        let overwrite = AppSettings {
            overwrite_existing: true,
            ..Default::default()
        };
        let plan_ow = plan_batch(&[img], &overwrite);
        assert_eq!(plan_ow.jobs[0].dest_path, out_dir.join("pic.webp"));
    }
}
