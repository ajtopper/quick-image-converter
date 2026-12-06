Type: grilling
Status: resolved
Blocked by: 01

# Semântica de compressão por formato e política de metadados

## Question

Com base nas capacidades e limitações verificadas no pipeline Rust (`01-rust-image-pipeline-and-codecs.md`), decidir junto ao usuário:

1. **Mapeamento do Slider de Qualidade (`1–100`) para PNG:** Como PNG nativo é *lossless* (diferente de JPEG e WebP lossy), o slider deve controlar apenas o nível/esforço de compressão lossless (ou usar valores fixos ótimos e desabilitar o slider para PNG), ou deve aplicar quantização lossy (estilo TinyPNG / redução de paleta) quando qualidade < 100?
2. **Política de Metadados (EXIF vs ICC):** Quando "Remover EXIF" estiver ativo (padrão ou opcional), devemos manter o perfil de cor **ICC** (ou converter para sRGB) para evitar distorção de cores em fotos Wide Gamut/Display P3? E o toggle deve vir ligado ou desligado por padrão?
3. **Valor padrão inicial de qualidade e presets:** Qual valor inicial (ex.: `85`) e se devemos exibir presets rápidos (ex.: `Máxima 95`, `Balanceada 85`, `Compacta 70`) acima/ao lado do slider.


## Answer

Decisões fechadas com o usuário:

1. **PNG (sempre lossless):**
   - Saída PNG é sempre *lossless* usando `image::codecs::png::PngEncoder` + otimização rápida via `oxipng` (`default-features = false`, preset rápido `1`–`2`, licença `MIT`).
   - Na UI, quando `PNG` for o formato selecionado, indicar claramente que PNG é **sem perda** (o slider de qualidade não aplica quantização lossy; pode permanecer desabilitado/informativo ou controlar apenas esforço lossless sem alterar fidelidade visual).
2. **WebP (lossy + lossless no slider único):**
   - Slider `1–99`: WebP **lossy** (`quality: f32`) via crate `webp` (`encode_simple(false, quality)`).
   - Slider `100`: ativa automaticamente WebP **lossless** (`encode_simple(true, 100.0)`).
   - Metadados (ICC/EXIF quando aplicável) são injetados pós-codificação via `img-parts`.
3. **JPEG:**
   - Usar `image::codecs::jpeg::JpegEncoder::new_with_quality` (`1..=100`, `4:4:4`, Rust puro, sem dependência extra no v1).
   - Imagens com canal alfa (`Rgba8`/`La8`) são compostas sobre fundo branco sólido (`#FFFFFF`) antes da conversão para `Rgb8`.
4. **Política de Metadados (EXIF vs ICC) e Orientação:**
   - Sempre aplicar `decoder.orientation()` + `img.apply_orientation(orientation)` antes do redimensionamento e codificação.
   - **Remover metadados EXIF por padrão** (privacidade: GPS, câmera, data) por meio de um toggle ligado por padrão (`Remover EXIF`). Se o usuário desativar o toggle para preservar EXIF, executar `Orientation::remove_from_exif_chunk` antes de gravar para evitar dupla rotação.
   - **Preservar perfil de cor ICC por padrão** em todos os formatos para evitar lavagem/dessaturação de imagens em Display P3 / Wide Gamut.
5. **Qualidade padrão e Presets:**
   - Valor inicial: **`85`**.
   - Presets rápidos clicáveis ao lado do slider: **`Compacta (70)`**, **`Balanceada (85)`** e **`Alta (95)`**.
