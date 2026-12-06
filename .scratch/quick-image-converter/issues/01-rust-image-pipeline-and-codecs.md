Type: research
Status: resolved

# Pipeline Rust de compressão, resize e orientação EXIF

## Question

Investigar em fontes primárias (docs.rs, repositórios oficiais das crates e documentação Rust MSVC) os detalhes técnicos exatos para implementar o motor de imagem do v1 sem DLLs externas no Windows:

1. **Decodificação e Auto-Orientação EXIF:** Como a crate `image` (versão atual) lê `JPEG, PNG, WebP, BMP, TIFF, GIF` e aplica orientação EXIF (ex.: `ImageDecoder::orientation` / `apply_orientation` ou leitura via `kamadak-exif` / `exif`) antes de redimensionar e re-codificar.
2. **Codificação e Controle de Qualidade (`JPEG`, `PNG`, `WebP`):**
   - `JPEG`: API exata de qualidade `1–100` (`JpegEncoder::new_with_quality`), chroma subsampling padrão e comportamento de perfil ICC/EXIF.
   - `WebP`: Diferença entre `image::codecs::webp::WebPEncoder` (apenas lossless) e a crate `webp` (`libwebp` C compilada estaticamente via `cc` no Windows MSVC) para `lossy` (0–100) vs `lossless`. Confirmar se `webp` compila limpo no Windows x64 MSVC sem dependências externas.
   - `PNG`: Opções reais disponíveis na crate `image` (`CompressionType`, `FilterType`) vs eventuais crates Rust puras (`oxipng` ou `imagequant`) — verificar impacto de qualidade/velocidade/licença.
3. **Preservação ou Remoção de Metadados:** Como preservar ou remover EXIF/ICC na gravação em Rust (ex.: `img-parts` ou `encoder.set_icc_profile`) mantendo a orientação visual correta dos pixels.
4. **Resize de Alta Qualidade e Paralelismo:** Uso de `fast_image_resize` (`Lanczos3`, alfa pré-multiplicado / não-multiplicado em PNG/WebP transparente!) + trava *no upscale* + paralelismo seguro com `rayon`.

## Answer

Pesquisa concluída e documentada com citações de fontes primárias em [docs/research-01-rust-image-pipeline.md](../../../docs/research-01-rust-image-pipeline.md).

### Síntese das descobertas verificadas

1. **Decodificação e Auto-Orientação EXIF (`image 0.25.10`, `kamadak-exif 0.6.2`):**
   - `image 0.25.10` decodifica `JPEG, PNG, WebP, BMP, TIFF, GIF` em Rust puro via `ImageReader::open(...)?.with_guessed_format()?.into_decoder()?`.
   - `decoder.orientation()`, `decoder.icc_profile()` e `decoder.exif_metadata()` devem ser lidos **antes** de `DynamicImage::from_decoder(decoder)?`, seguido de `img.apply_orientation(orientation)`.
   - `ImageDecoder::orientation()` já funciona para **JPEG**, **WebP**, **TIFF** (`Tag::Orientation`) e **PNG** (via `exif_metadata()` no chunk `eXIf` + implementação padrão do trait em `src/decoder.rs`); `kamadak-exif` (`0.6.2`, `BSD-2-Clause`) só é necessária caso a UI queira ler/exibir tags EXIF específicas.

2. **Codificação e Controle de Qualidade (`JPEG`, `WebP`, `PNG`):**
   - **JPEG (`JpegEncoder`):** `JpegEncoder::new_with_quality(w, quality)` (`1..=100`, padrão `75`). **Achado no código (`src/codecs/jpeg/encoder.rs`):** apesar da docstring citar `4:2:2`, o encoder real usa `h: 1, v: 1` (**4:4:4**, sem subamostragem de croma) e Huffman fixo, sem opção pública para 4:2:0. Suporta `set_icc_profile` e `set_exif_metadata`. Imagens com alfa precisam ser compostas sobre fundo sólido antes de converter para `Rgb8`.
   - **WebP:** `image::codecs::webp::WebPEncoder` (`image-webp 0.2.0`) suporta **apenas lossless** (`new_lossless`). Para **WebP lossy (`0.0..=100.0`) e lossless avançado**, usar a crate `webp` (`0.3.1`) com `Encoder::from_rgb`/`from_rgba` (atenção: `Encoder::from_image` só aceita `Rgb8`/`Rgba8`) e `encode_simple` (evita `.unwrap()` de `encode`). Sua dependência `libwebp-sys` compila `libwebp` C estaticamente via `cc` (`cl.exe` do MSVC Build Tools, sem CMake/NASM/vcpkg e **sem DLLs externas** no `.exe`).
   - **PNG:** `PngEncoder::new_with_quality(w, CompressionType, FilterType)` (`Fast` [padrão], `Default`, `Best`, `Uncompressed`, `Level(u8)` + `Adaptive`/`NoFilter`/`Sub`/`Up`/`Avg`/`Paeth`) é Rust puro e lossless. `oxipng` (`10.2.1`, **`MIT`**) otimiza lossless em memória (`optimize_from_memory` com `Options::from_preset(1..=2)`), mas **não é 100% Rust puro** por padrão (usa `libdeflater` C estático via `cc`, sem DLL). `imagequant` (`4.4.1`) é **`GPL-3.0-or-later`** (incompatível com app proprietário/MIT sem licença comercial; alternativa MIT para PNG-8 lossy: `quantizr 1.4.3`).

3. **Preservação ou Remoção de Metadados (`image`, `img-parts 0.4.2`):**
   - Ao preservar EXIF após `apply_orientation()`, é obrigatório chamar `Orientation::remove_from_exif_chunk(&mut exif_bytes)` (reseta tag `0x112` para `1` in-place) para impedir dupla rotação.
   - `JpegEncoder`, `PngEncoder` e `WebPEncoder` (lossless) aceitam `set_icc_profile` e `set_exif_metadata` (bytes TIFF brutos, sem `"Exif\0\0"`). Para WebP via crate `webp`, usar `img-parts` (`WebP::from_bytes`, `set_icc_profile`, `set_exif`). Para remoção de metadados, omitir `set_exif_metadata` (avaliando manter `icc_profile` para fidelidade de cor).

4. **Resize (`fast_image_resize 6.2.0`) e Paralelismo (`rayon 1.12.0`):**
   - `ResizeOptions::default()` já usa `Lanczos3` e `mul_div_alpha: true` (pré-multiplica e divide pelo alfa automaticamente em `U8x2`/`U8x4`/`U16x2`/`U16x4`, eliminando halos escuros em PNG/WebP transparentes).
   - Aplicar trava *no upscale* antes de chamar o `Resizer` (pular resize se `src_w <= max_w && src_h <= max_h`).
   - Como `Resizer::resize(&mut self, ...)` reutiliza buffers internos, paralelizar por arquivo com `par_iter().map_init(Resizer::new, |resizer, job| ...)` no `rayon`.
