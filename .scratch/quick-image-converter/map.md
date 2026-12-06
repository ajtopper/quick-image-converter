# Quick Image Converter — Wayfinder Map

## Destination

Especificação arquitetural completa (`.scratch/quick-image-converter/spec.md`) e plano de implementação para o **Quick Image Converter** em **Tauri v2 (Rust + WebView2)** como executável `.exe` portátil para Windows, antes de iniciar a escrita de código de produção.

## Notes

- **Rastreador:** Local Markdown em `.scratch/quick-image-converter/` (`map.md` + `issues/NN-*.md`).
- **Skills para consultar nas sessões:** `domain-modeling`, `grilling`, `research`, `prototype`, `wayfinder`.
- **Glossário do domínio:** [GLOSSARY.md](../../GLOSSARY.md) (sempre validar termos novos contra ele).
- **Preferências já fechadas pelo usuário (Rodadas 1 e 2):**
  - **Stack:** Tauri v2 (Rust backend + WebView2 Evergreen) com frontend **React + TypeScript + Vite + Tailwind CSS**.
  - **Portabilidade:** Executável `.exe` portátil verdadeiro sem extração em `%TEMP%`, com persistência de preferências ao lado do executável via `appDirectoriesOverride` (`./app-data`).
  - **Formatos no v1:** Entrada em `JPEG, PNG, WebP, BMP, TIFF, GIF`; saída em **`JPEG, PNG, WebP (lossy + lossless)`**.
  - **Destino de saída:** Padrão `<Pasta Raiz da Imagem Original>/quick-converted-images/` (arquivo avulso = pasta pai; pasta arrastada = raiz da pasta preservando subpastas), com opção de Pasta de Destino Customizada.
  - **Resolução:** Preservar resolução original ou aplicar limite proporcional por lado máximo (`px`) / escala (`%`) sem ampliar imagens menores (*no upscale*).
  - **Fluxo & UX:** Conversão imediata ao soltar; arquivos no mesmo formato de saída também são convertidos; arquivos não-imagem são ignorados; sufixo incremental (`_1`) em conflitos de nome por padrão; controle único de qualidade (`1–100`) + remoção opcional de EXIF (mantendo orientação); layout horizontal **Split Two-Column Workbench (Variante C)** com opção "sempre no topo", log de economia de tamanho, botão para abrir a pasta de saída e **persistência automática da última configuração em `./app-data/settings.json`** (a cada alteração com debounce e ao converter).

## Decisions so far

<!-- Um item por ticket fechado: - [Título do Ticket](issues/NN-slug.md): resumo em uma linha -->
- [Pipeline Rust de compressão, resize e orientação EXIF](issues/01-rust-image-pipeline-and-codecs.md): `image 0.25.10` (`apply_orientation` + `JpegEncoder` 4:4:4) + `fast_image_resize 6.2.0` (`Lanczos3`, `mul_div_alpha: true`) + `webp 0.3.1` (`libwebp` estático sem DLL) + `oxipng 10.2.1` (MIT) + `img-parts 0.4.2` (`Orientation::remove_from_exif_chunk`), executando em `rayon`.
- [Empacotamento portátil Tauri v2 e permissões no Windows](issues/02-tauri-v2-portable-packaging-and-capabilities.md): `tauri >= 2.12.0` com `appDirectoriesOverride: "./app-data"` + probe de escrita em Rust para fallback seguro, `onDragDropEvent` (`dragDropEnabled: true`), capabilities mínimas (`dialog:allow-open`, comando Rust `OpenerExt::open_path`) e ambiente local 100% pronto para MSVC (`--no-bundle`).
- [Semântica de compressão por formato e política de metadados](issues/03-compression-semantics-and-metadata-policy.md): PNG sempre lossless (`PngEncoder` + `oxipng` rápido); WebP `1–99` lossy e `100` lossless; JPEG via `image::JpegEncoder` (`4:4:4`) compondo alfa sobre branco; padrão qualidade `85` (presets `70`/`85`/`95`), remover EXIF por padrão e preservar perfil ICC.
- [Regras de caminho de saída, pastas arrastadas e bordas do lote](issues/04-drop-rules-and-output-path-edge-cases.md): ignorar `quick-converted-images`, symlinks e ocultos; pasta customizada preserva `<pasta_arrastada>/<sub...>`; sufixo `_1` por padrão + toggle opcional "Sobrescrever"; planejamento sequencial pré-`rayon`; erros por item sem parar lote; GIF animado usa 1º frame.
- [Protótipo da janela compacta, controles e feedback de lote](issues/05-ui-layout-and-batch-feedback-prototype.md): layout vencedor **Variante C (Split Two-Column Workbench ~700×455)** com sidebar esquerda fixa de regras, área direita drop + resultados e persistência automática de `settings.json` em `./app-data` (debounce + conversão).
- [Consolidar spec.md e plano de execução em Tauri v2](issues/06-spec-and-implementation-plan.md): especificação completa e plano de implementação em 5 fases publicados em [spec.md](spec.md).

## Not yet specified

- Estratégia de tratamento de falhas parciais e cancelamento em lotes muito grandes (centenas/milhares de imagens, uso de memória e fila concorrente).
- Estratégia de empacotamento/distribuição final (ícone oficial `.ico`, metadados de versão do `.exe`, checksums de release e eventual assinatura ou orientações sobre SmartScreen).
- Escopo de testes automatizados (testes unitários Rust de resolução de caminhos e conversão vs testes E2E/integração).
- Eventual integração opcional futura com Windows (menu de contexto "Enviar para" / CLI args ao arrastar arquivos em cima do `.exe`).

## Out of scope

- Saída em **AVIF** e **HEIC/HEIF** no v1 (deixados para etapa futura por dependerem de `dav1d`/`libheif` via `vcpkg`).
- Instaladores obrigatórios (MSI/NSIS como fluxo principal — o entregável principal é o `.exe` portátil).
- Redimensionamento com recorte (*crop*) ou distorção de proporção (*stretch*).
- Ampliação (*upscale*) de imagens menores que o limite configurado.
- Pré-visualização lado a lado (antes/depois) de cada imagem na janela principal do v1.
