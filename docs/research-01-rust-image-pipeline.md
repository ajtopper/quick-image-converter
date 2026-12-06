# Pesquisa Técnica: Pipeline Rust de Compressão, Resize e Orientação EXIF

**Objetivo:** Definir com precisão de fontes primárias a arquitetura do motor de processamento de imagens em Rust para o **Quick Image Converter** (v1), operando como executável único portátil no Windows (`x86_64-pc-windows-msvc`) **sem DLLs externas**.

> **Nota metodológica:** Todas as versões, assinaturas, comportamentos internos, flags de compilação e licenças deste documento foram verificados diretamente em **fontes primárias**: registros da [crates.io](https://crates.io), documentação oficial no [Docs.rs](https://docs.rs) e código-fonte / `Cargo.toml` / `build.rs` nos repositórios oficiais do GitHub das respectivas crates.

---

## 1. Resumo das Versões e Dependências Verificadas

| Crate | Versão Verificada (`crates.io`) | Licença | MSRV / Observação | Link Primário |
| :--- | :--- | :--- | :--- | :--- |
| `image` | `0.25.10` | `MIT OR Apache-2.0` | `rust-version = "1.88.0"` | [GitHub `image-rs/image`](https://github.com/image-rs/image) / [Docs.rs](https://docs.rs/image/latest/image/) |
| `fast_image_resize` | `6.2.0` | `MIT OR Apache-2.0` | `rust-version = "1.87.0"` | [GitHub `cykooz/fast_image_resize`](https://github.com/cykooz/fast_image_resize) / [Docs.rs](https://docs.rs/fast_image_resize/latest/fast_image_resize/) |
| `webp` | `0.3.1` | `MIT OR Apache-2.0` | Wraps `libwebp-sys` (`cc` estático) | [GitHub `jaredforth/webp`](https://github.com/jaredforth/webp) / [Docs.rs](https://docs.rs/webp/latest/webp/) |
| `libwebp-sys` | `0.14.5` (`webp 0.3.1` usa `^0.9.3`) | `MIT` | Compila C via `cc` (`cl.exe` no MSVC) | [GitHub `NoXF/libwebp-sys`](https://github.com/NoXF/libwebp-sys) |
| `oxipng` | `10.2.1` | `MIT` | Usa `libdeflater` (`cc` estático) + `rayon` | [GitHub `oxipng/oxipng`](https://github.com/oxipng/oxipng) / [Docs.rs](https://docs.rs/oxipng/latest/oxipng/) |
| `imagequant` | `4.4.1` | **`GPL-3.0-or-later`** (ou comercial) | **Incompatível com app MIT/fechado sem licença comercial** | [GitHub `ImageOptim/libimagequant`](https://github.com/ImageOptim/libimagequant) / [Docs.rs](https://docs.rs/imagequant/latest/imagequant/) |
| `quantizr` | `1.4.3` | `MIT` | Alternativa MIT para quantização PNG-8 | [GitHub `DarthSim/quantizr`](https://github.com/DarthSim/quantizr) |
| `kamadak-exif` (`exif`) | `0.6.2` | `BSD-2-Clause` | Parser EXIF em Rust puro | [GitHub `kamadak/exif-rs`](https://github.com/kamadak/exif-rs) / [Docs.rs](https://docs.rs/kamadak-exif/latest/exif/) |
| `img-parts` | `0.4.2` | `MIT OR Apache-2.0` | `#![forbid(unsafe_code)]`; containers JPEG/PNG/RIFF/WebP | [GitHub `paolobarbolini/img-parts`](https://github.com/paolobarbolini/img-parts) / [Docs.rs](https://docs.rs/img-parts/latest/img_parts/) |
| `rayon` | `1.12.0` | `MIT OR Apache-2.0` | Pool de threads work-stealing | [GitHub `rayon-rs/rayon`](https://github.com/rayon-rs/rayon) / [Docs.rs](https://docs.rs/rayon/latest/rayon/) |

---

## 2. Decodificação e Auto-Orientação EXIF (`image` e `kamadak-exif`)

### 2.1. Leitura dos formatos de entrada (`JPEG, PNG, WebP, BMP, TIFF, GIF`)

Na `image` `0.25.10`, a feature padrão `default-formats` habilita `jpeg` (`zune-jpeg`), `png` (`png`), `webp` (`image-webp`), `bmp`, `tiff` (`tiff`) e `gif` (`gif`), todos em Rust puro ([`Cargo.toml`](https://github.com/image-rs/image/blob/v0.25.10/Cargo.toml)).
- *Dica de build enxuto:* Se o v1 não precisar de `avif`/`exr`/`qoi`/`pnm`/`tga`/`hdr`/`dds`/`ff`, é possível configurar `default-features = false` e habilitar apenas `["rayon", "jpeg", "png", "webp", "bmp", "tiff", "gif"]` (e `ico` se desejado), reduzindo dependências e tempo de compilação.

Para obter **tanto os pixels quanto a orientação e os metadados**, deve-se construir o `ImageDecoder` antes de decodificar, porque `DynamicImage::from_decoder` consome o decoder ([Docs.rs — `ImageReader`](https://docs.rs/image/latest/image/struct.ImageReader.html), [`DynamicImage::from_decoder`](https://docs.rs/image/latest/image/enum.DynamicImage.html#method.from_decoder)):

```rust
use image::{DynamicImage, ImageDecoder, ImageReader};
use image::metadata::Orientation;

let mut decoder = ImageReader::open(&input_path)?
    .with_guessed_format()?
    .into_decoder()?;

// 1. Extrair orientação e metadados ANTES de consumir o decoder
let orientation = decoder.orientation()?;
let icc_profile = decoder.icc_profile()?;
let exif_bytes = decoder.exif_metadata()?;

// 2. Decodificar pixels e aplicar orientação EXIF
let mut img = DynamicImage::from_decoder(decoder)?;
img.apply_orientation(orientation);
```

### 2.2. Como `ImageDecoder::orientation` funciona por formato

No código-fonte de `image` `0.25.10` ([`src/decoder.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/decoder.rs)), a implementação padrão de `ImageDecoder::orientation(&mut self)` é:

```rust
fn orientation(&mut self) -> ImageResult<Orientation> {
    Ok(self
        .exif_metadata()?
        .and_then(|chunk| Orientation::from_exif_chunk(&chunk))
        .unwrap_or(Orientation::NoTransforms))
}
```

Comportamento verificado em cada codec de `image` `0.25.10`:
- **JPEG (`JpegDecoder`):** Sobrescreve `icc_profile()`, `exif_metadata()` e `orientation()` (com cache interno via `zune-jpeg`) ([`src/codecs/jpeg/decoder.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/jpeg/decoder.rs)).
- **WebP (`WebPDecoder`):** Sobrescreve `icc_profile()`, `exif_metadata()` e `orientation()` (via `image-webp`) ([`src/codecs/webp/decoder.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/webp/decoder.rs)).
- **PNG (`PngDecoder`):** Sobrescreve `icc_profile()` e `exif_metadata()` (chunk `eXIf`); por herança da implementação padrão em `ImageDecoder`, **`decoder.orientation()` também funciona automaticamente para PNGs com chunk `eXIf`** ([`src/codecs/png.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/png.rs)).
- **TIFF (`TiffDecoder`):** Sobrescreve `icc_profile()` e `orientation()` lendo diretamente a tag TIFF `Tag::Orientation` do IFD primário (note que `exif_metadata()` não é sobrescrito e retorna `Ok(None)`) ([`src/codecs/tiff.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/tiff.rs)).
- **GIF (`GifDecoder`):** Sobrescreve apenas `icc_profile()`; não possui EXIF (`orientation()` retorna `NoTransforms`) ([`src/codecs/gif.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/gif.rs)).
- **BMP (`BmpDecoder`):** Não possui EXIF nem ICC (`orientation()` retorna `NoTransforms`) ([`src/codecs/bmp/decoder.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/bmp/decoder.rs)).

### 2.3. `DynamicImage::apply_orientation` e o papel de `kamadak-exif`

- `DynamicImage::apply_orientation(&mut self, orientation: Orientation)` ([`src/images/dynimage.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/images/dynimage.rs)) mapeia os 8 valores EXIF (`1..=8`) para `rotate90()`, `rotate180_in_place()`, `rotate270()`, `fliph_in_place()`, `flipv_in_place()`, `Rotate90FlipH` e `Rotate270FlipH`. Deve ser chamado **antes** do redimensionamento para que largura/altura máximas (`max_w`, `max_h`) sejam aplicadas sobre as dimensões visuais reais.
- **`kamadak-exif` (`exif = "0.6.2"`):** Sua API `Reader::new().read_from_container(&mut bufreader)` lê containers JPEG, TIFF, PNG, WebP e ISO BMFF/HEIF ([`src/reader.rs`](https://github.com/kamadak/exif-rs/blob/master/src/reader.rs)), permitindo consultar `exif.get_field(Tag::Orientation, In::PRIMARY)` ([Docs.rs — `kamadak-exif`](https://docs.rs/kamadak-exif/latest/exif/struct.Reader.html)). Para apenas auto-orientar no v1, **`image::ImageDecoder::orientation()` já cobre JPEG, PNG (`eXIf`), WebP e TIFF sem precisar adicionar `kamadak-exif`**; `kamadak-exif` só é necessária se o app precisar ler/exibir tags EXIF individuais na UI (câmera, ISO, GPS, data).

---

## 3. Codificação e Controle de Qualidade (`JPEG`, `PNG`, `WebP`)

### 3.1. JPEG (`image::codecs::jpeg::JpegEncoder`)

Verificado diretamente em [`src/codecs/jpeg/encoder.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/jpeg/encoder.rs) (`image` `0.25.10`):

- **Qualidade (`1..=100`):**
  - `JpegEncoder::new(w)` usa qualidade padrão `75`.
  - `JpegEncoder::new_with_quality(w, quality: u8)` aplica `clamp(quality, 1, 100)` às tabelas de quantização padrão (`STD_LUMA_QTABLE`, `STD_CHROMA_QTABLE`).
- **Chroma Subsampling padrão (achado crítico no código-fonte):**
  - Embora o doc-comment da função `encode_image` diga *"The Image in encoded with subsampling ratio 4:2:2"*, a implementação real inicializa `LUMAID`, `CHROMABLUEID` e `CHROMAREDID` com **`h: 1, v: 1`** (ou seja, **4:4:4 — sem subamostragem de croma**) e processa blocos 8×8 de Y, Cb e Cr em proporção 1:1:1 usando tabelas Huffman padrão fixas (`STD_*_HUFF_LUT`).
  - **Não há método público** no `JpegEncoder` da crate `image` para alterar o fator de subamostragem (4:2:0 vs 4:4:4) ou ativar JPEG progressivo / otimização de Huffman.
  - *Implicação:* JPEGs gerados pela `image` têm fidelidade de cor máxima (ótimo para texto/gráficos finos), mas ficam maiores que os gerados por encoders 4:2:0 com Huffman otimizado (ex.: `mozjpeg` ou `jpeg-encoder` com `SamplingFactor::F_2_2`). Se tamanho mínimo em JPEG for prioridade no v2, pode-se avaliar a crate `jpeg-encoder` (Rust puro, MIT/Apache-2.0) no lugar do `JpegEncoder` da `image`.
- **Metadados:** Implementa `set_icc_profile(Vec<u8>)` (grava chunks APP2 `"ICC_PROFILE\0"`) e `set_exif_metadata(Vec<u8>)` (grava APP1 com prefixo `"Exif\0\0"`).
- **Canal Alfa:** JPEG não suporta transparência. Se a imagem de entrada for `Rgba8`/`LumaA8` (ex.: PNG transparente sendo convertido para JPEG), é recomendável **compor manualmente sobre um fundo sólido** (ex.: branco `#FFFFFF`) antes de converter para `Rgb8`, evitando que pixels transparentes com RGB sujo/preto apareçam como manchas pretas no JPEG.

### 3.2. WebP (`image::codecs::webp::WebPEncoder` vs crate `webp`)

- **`image::codecs::webp::WebPEncoder` (Rust puro via `image-webp = "0.2.0"`):**
  - Verificado em [`src/codecs/webp/encoder.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/codecs/webp/encoder.rs): expõe **apenas** `WebPEncoder::new_lossless(w)` (VP8L lossless). Aceita `L8`, `La8`, `Rgb8` e `Rgba8`, além de `set_icc_profile` e `set_exif_metadata`.
  - **Não suporta WebP lossy nem parâmetro de qualidade.** A própria documentação da `image` ressalta que a taxa de compressão lossless do `image-webp` é inferior à do `libwebp` e recomenda explicitamente a crate `webp` para compressão lossy ou máxima eficiência lossless.

- **Crate `webp` (`0.3.1`) + `libwebp-sys` (`^0.9.3`):**
  - Verificado em [`jaredforth/webp/src/encoder.rs`](https://github.com/jaredforth/webp/blob/main/src/encoder.rs) e [`Cargo.toml`](https://github.com/jaredforth/webp/blob/main/Cargo.toml):
    - Construtores: `Encoder::from_rgb(slice, w, h)`, `Encoder::from_rgba(slice, w, h)` e `Encoder::from_image(&DynamicImage)`.
    - **Atenção em `Encoder::from_image`:** aceita **apenas `DynamicImage::ImageRgb8` e `DynamicImage::ImageRgba8`**, retornando `Err("Unimplemented")` para `Luma8`, `LumaA8`, 16-bit ou float! Sempre normalize antes com `img.to_rgb8()` ou `img.to_rgba8()` (conforme `img.color().has_alpha()`).
    - **Atenção a `panic` em `encode`:** `encoder.encode(quality: f32)` (`0.0..=100.0`) e `encoder.encode_lossless()` chamam `.unwrap()` internamente sobre `encode_simple`. Para evitar pânico em dimensões `0` ou qualidade fora do intervalo, prefira **`encoder.encode_simple(lossless: bool, quality: f32) -> Result<WebPMemory, WebPEncodingError>`** ou **`encoder.encode_advanced(&config)`** (que permite configurar `config.method = 4` ou `6`, `config.lossless`, `config.quality`, `config.exact`, etc.).
  - **Compilação estática no Windows x64 MSVC (`x86_64-pc-windows-msvc`) sem DLLs externas:**
    - Verificado em [`NoXF/libwebp-sys/Cargo.toml`](https://github.com/NoXF/libwebp-sys/blob/master/Cargo.toml) e [`build.rs`](https://github.com/NoXF/libwebp-sys/blob/master/build.rs): `libwebp-sys` traz os fontes C do `libwebp` (`vendor/src` e `vendor/sharpyuv`) e compila a biblioteca estática `"webpsys"` diretamente via crate **`cc`**.
    - **Não exige CMake, NASM, vcpkg nem `bindgen`/`clang`** em builds normais (os bindings `src/ffi.rs` vêm pré-gerados; `bindgen` só roda se a feature opcional `generate-bindings` for ligada, e `pkg-config` só com `system-dylib`). No Windows MSVC, requer apenas o compilador C da Microsoft (`cl.exe`, instalado com *Visual Studio Build Tools — Desktop development with C++*).
    - O `build.rs` compila arquivos `*_sse41.c` e `*_avx2.c` definindo `WEBP_HAVE_SSE2`, `WEBP_HAVE_SSE41` e `WEBP_HAVE_AVX2` (dispatch em runtime via `VP8GetCPUInfo`) sem precisar passar `-msse4.1`/`-mavx2` para o `cl.exe`.
    - **Resultado:** linkagem 100% estática dentro do `.exe` final, **zero DLLs externas** no Windows.
  - **Limitação da crate `webp` quanto a metadados:** `webp::Encoder` gera o container RIFF WebP básico sem métodos para gravar ICC ou EXIF. Para preservar ICC/EXIF em WebP com `webp`, injetar pós-codificação com `img-parts` (Seção 4).

### 3.3. PNG (`image::codecs::png::PngEncoder` vs `oxipng` vs `imagequant`/`quantizr`)

| Abordagem | Tipo | Licença | Rust puro? | Controle de Qualidade / Velocidade |
| :--- | :--- | :--- | :--- | :--- |
| **`image::codecs::png::PngEncoder`** (`png 0.18.0`) | Lossless | `MIT OR Apache-2.0` | **Sim** | `CompressionType` (`Fast` [padrão], `Default`, `Best`, `Uncompressed`, `Level(u8)`) e `FilterType` (`Adaptive` [padrão], `NoFilter`, `Sub`, `Up`, `Avg`, `Paeth`). Rápido, porém arquivos geralmente 10–30% maiores que `oxipng`. |
| **`oxipng` (`10.2.1`)** | Lossless | **`MIT`** | **Não 100%:** usa `libdeflater` (`libdeflate` em C via `cc` estático, sem DLL); `zopfli` opcional é Rust puro | `optimize_from_memory(&png_bytes, &Options::from_preset(level))`. Presets `0..=6`: `1–2` são muito rápidos (`Libdeflater` + heurística `Bigrams`/`Entropy`) e já reduzem bastante o tamanho; `4–6` testam filtros `Brute` com custo alto de CPU. `StripChunks::Safe` vs `StripChunks::All` e `optimize_alpha: true` (limpa RGB de pixels com alfa=0). |
| **`imagequant` (`4.4.1`)** | **Lossy** (PNG-8 paleta 256 cores) | **`GPL-3.0-or-later`** *(ou comercial)* | Sim (v4 reescrita em Rust) | Redução drástica (50–80%) com perda controlada. **Bloqueio de licença** para apps não-GPL sem licença comercial paga! |
| **`quantizr` (`1.4.3`)** | **Lossy** (PNG-8 paleta 256 cores) | **`MIT`** | Sim | Alternativa MIT inspirada no `libimagequant` para quantização RGBA -> paleta 8-bit, caso o v2 queira "PNG lossy". |

**Recomendação para PNG no v1:**
- Usar `PngEncoder::new_with_quality(buf, CompressionType::Best, FilterType::Adaptive)` (ou `CompressionType::Fast` quando combinado com `oxipng`), e opcionalmente passar o buffer por `oxipng::optimize_from_memory` com preset `1` ou `2` (desabilitando features CLI de `oxipng`: `default-features = false`, com `libdeflater` linkado estaticamente via `cc` sem DLL).
- **Evitar `imagequant`** devido à licença `GPL-3.0-or-later`.

---

## 4. Preservação ou Remoção de Metadados (`image` e `img-parts`)

### 4.1. O bug clássico da dupla rotação e como evitá-lo

Se o motor decodifica a imagem, lê `orientation`, rotaciona os pixels via `img.apply_orientation(orientation)` e **re-grava o bloco EXIF original sem alterá-lo**, qualquer visualizador moderno lerá a tag EXIF `Orientation` antiga (ex.: `6` = 90°) e **rotacionará a imagem uma segunda vez**.

A `image` `0.25.10` fornece a solução exata em [`src/metadata.rs`](https://github.com/image-rs/image/blob/v0.25.10/src/metadata.rs):

```rust
use image::metadata::Orientation;

if let Some(ref mut exif) = exif_bytes {
    // Atualiza a tag 0x112 (Orientation) in-place para 1 (NoTransforms),
    // preservando todo o restante do bloco EXIF (câmera, data, lente, etc.).
    let _ = Orientation::remove_from_exif_chunk(exif);
}
```

> **Nota sobre formato dos bytes EXIF:** `ImageDecoder::exif_metadata()`, `Orientation::remove_from_exif_chunk()`, `JpegEncoder::set_exif_metadata()`, `PngEncoder::set_exif_metadata()`, `WebPEncoder::set_exif_metadata()` e `img_parts::ImageEXIF::exif()` trabalham todos com o payload TIFF bruto iniciando em `II*\0` (`0x49 0x49 0x2A 0x00`) ou `MM\0*` (`0x4D 0x4D 0x00 0x2A`), **sem** o prefixo `"Exif\0\0"` (o próprio `JpegEncoder` e `img-parts` adicionam/removem `"Exif\0\0"` no segmento APP1 JPEG quando necessário).

### 4.2. Preservar vs Remover via `image` e `img-parts` (`0.4.2`)

1. **Remoção total de EXIF (recomendada como padrão de privacidade ou toggle "Remover metadados"):**
   - Basta não chamar `set_exif_metadata` nos encoders da `image` (ou usar `oxipng` com `StripChunks::All`).
   - **Atenção ao perfil ICC:** Mesmo quando o usuário remove metadados EXIF (GPS, câmera), vale avaliar **preservar o `icc_profile`** (via `encoder.set_icc_profile(icc)`) para que fotos em *Display P3* ou *Adobe RGB* não fiquem lavadas/dessaturadas após a conversão! (Ou disponibilizar opção separada/clara na UI).

2. **Preservação de EXIF + ICC em todos os formatos de saída:**
   - **JPEG / PNG / WebP lossless (`image`):** Chamar `encoder.set_icc_profile(icc)` e `encoder.set_exif_metadata(exif)` (com `Orientation` já zerada para `1` via `remove_from_exif_chunk`). Limite no JPEG: segmento APP1 suporta no máximo **65.527 bytes** de EXIF (`img-parts` descarta acima disso; no `JpegEncoder`, `write_segment` falhará se exceder 64 KiB).
   - **WebP via crate `webp` (lossy/avançado):** Como `webp::Encoder` não aceita EXIF/ICC, usa-se **`img-parts`** (`0.4.2`) sobre o buffer WebP gerado:

```rust
use img_parts::{Bytes, ImageEXIF, ImageICC, webp::WebP};

let webp_bytes: Vec<u8> = webp_encoder.encode_simple(lossless, quality)?.to_vec();
let mut container = WebP::from_bytes(Bytes::from(webp_bytes))?;
if let Some(icc) = icc_profile {
    container.set_icc_profile(Some(Bytes::from(icc)));
}
if let Some(exif) = exif_bytes {
    container.set_exif(Some(Bytes::from(exif)));
}
container.encoder().write_to(&mut out_writer)?;
```

- Verificado em [`img-parts/src/webp/mod.rs`](https://github.com/paolobarbolini/img-parts/blob/master/src/webp/mod.rs): `WebP::set_icc_profile` e `WebP::set_exif` inserem/atualizam os chunks `VP8X`, `ICCP` e `EXIF` automaticamente na ordem exigida pela especificação RIFF WebP.

---

## 5. Resize de Alta Qualidade (`fast_image_resize`) e Paralelismo (`rayon`)

### 5.1. `fast_image_resize` (`6.2.0`): `Lanczos3` e Alfa Pré-Multiplicado

Habilitando a feature `image` (`fast_image_resize = { version = "6.2", features = ["image"] }`), `DynamicImage` implementa `IntoImageView` e `IntoImageViewMut` ([`Cargo.toml`](https://github.com/cykooz/fast_image_resize/blob/v6.2.0/Cargo.toml)):

- **`ResizeOptions::default()` / `ResizeOptions::new()`** ([`src/resizer.rs`](https://github.com/cykooz/fast_image_resize/blob/v6.2.0/src/resizer.rs)):
  - `algorithm`: **`ResizeAlg::Convolution(FilterType::Lanczos3)`** (padrão).
  - `mul_div_alpha`: **`true`** (padrão).
- **Por que `mul_div_alpha: true` é crítico para PNG e WebP transparentes:**
  - Quando `mul_div_alpha` é `true` e o `PixelType` possui canal alfa (`U8x2`, `U8x4`, `U16x2`, `U16x4`, `F32x2`, `F32x4` — verificado em [`src/mul_div.rs`](https://github.com/cykooz/fast_image_resize/blob/v6.2.0/src/mul_div.rs)), `Resizer::resize` executa automaticamente:
    1. `self.mul_div.multiply_alpha_typed(...)` para um buffer temporário (`alpha_buffer`);
    2. convolução `Lanczos3` nos pixels pré-multiplicados;
    3. `self.mul_div.divide_alpha_inplace_typed(...)` no buffer de destino.
  - Isso evita o defeito clássico de **halos escuros/sujos** ao redor de bordas semitransparentes (que ocorre no resize padrão da crate `image`, pois ela não pré-multiplica pelo alfa).
  - *Observação de benchmark (README oficial):* Em `x86_64` com AVX2, redimensionar `4928×3279 -> 852×567` (`Lanczos3`, `U8x3`) leva **13,26 ms** no `fast_image_resize` contra **173,98 ms** na crate `image` (~13× mais rápido), com detecção automática de SSE4.1/AVX2 em runtime.

### 5.2. Trava *No Upscale* (Sem Ampliação)

Antes de chamar o `Resizer`, calcular as dimensões alvo após aplicar `apply_orientation`:

```rust
fn compute_target_dims(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if src_w <= max_w && src_h <= max_h {
        return (src_w, src_h); // Trava no-upscale: mantém dimensões originais
    }
    let scale = (max_w as f64 / src_w as f64)
        .min(max_h as f64 / src_h as f64)
        .min(1.0);
    let dst_w = ((src_w as f64 * scale).round() as u32).max(1);
    let dst_h = ((src_h as f64 * scale).round() as u32).max(1);
    (dst_w, dst_h)
}
```

Se `(dst_w, dst_h) == (src_w, src_h)`, **pular o `Resizer` completamente** — evita perda de nitidez por reamostragem e zera o custo de CPU do resize. Caso contrário, alocar `Image::new(dst_w, dst_h, src_img.pixel_type().unwrap())` (ou converter formatos exóticos antes) e executar `resizer.resize(&src_img, &mut dst_image, None)?`.

### 5.3. Paralelismo Seguro com `rayon` (`1.12.0`)

Verificado em [`src/resizer.rs`](https://github.com/cykooz/fast_image_resize/blob/v6.2.0/src/resizer.rs): `Resizer` armazena três buffers internos reutilizáveis (`alpha_buffer`, `convolution_buffer`, `super_sampling_buffer`) e seu método `resize(&mut self, ...)` exige acesso exclusivo (`&mut self`). Assim, uma mesma instância de `Resizer` é `Send`, mas **não** pode ser compartilhada via `&Resizer` entre threads.

**Padrão ideal para processamento em lote:** paralelizar **no nível de arquivo** usando `par_iter().map_init(...)` do `rayon`:

```rust
use fast_image_resize::Resizer;
use rayon::prelude::*;

let results: Vec<Result<(), ConversionError>> = files
    .par_iter()
    .map_init(Resizer::new, |resizer, file_job| {
        process_single_file(resizer, file_job)
    })
    .collect();
```

Vantagens desta abordagem:
1. Cada worker thread do pool global do `rayon` instancia um único `Resizer` e o reutiliza para todas as imagens processadas por aquela thread — zero contenção de locks e reutilização dos buffers internos sem realocações repetidas.
2. Evita *oversubscription* de threads ao não competir entre múltiplas imagens tentando paralelizar cada linha internamente; por isso, para lotes de múltiplos arquivos, a feature `rayon` do `fast_image_resize` pode permanecer desativada (ou, se ligada para imagens gigantes unitárias, testar impacto em lotes).
3. **Atenção ao `oxipng`:** Por padrão, a feature `parallel` do `oxipng` também usa o pool global do `rayon`. Como `rayon` usa *work-stealing*, chamadas aninhadas no pool global não causam deadlock, mas em lotes com muitos arquivos pequenos é recomendável medir (ou desabilitar `parallel` em `oxipng` com `default-features = false` para manter paralelismo 100% determinístico por arquivo).
