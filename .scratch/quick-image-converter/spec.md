# Quick Image Converter — Especificação Técnica e Plano de Execução

**Status:** Spec consolidada (pronta para implementação)  
**Stack:** Tauri v2 (`>= 2.12.0`, Rust + WebView2 Evergreen) · React + TypeScript + Vite + Tailwind CSS  
**Alvo:** Executável portátil único para Windows (`x64` MSVC, `--no-bundle`)  
**Glossário de domínio:** [GLOSSARY.md](../../GLOSSARY.md)

---

## 1. Problema e Solução

- **Problema:** Converter ou comprimir imagens no Windows frequentemente exige ferramentas web com upload lento e limites de tamanho, ou aplicativos pesados com instalador que obrigam o usuário a escolher pastas repetidamente a cada lote.
- **Solução:** Um utilitário desktop portátil (`.exe` único sem instalador e sem extração em `%TEMP%`) com janela compacta sempre pronta. O usuário mantém suas preferências salvas automaticamente, arrasta arquivos ou pastas e recebe **Conversão Imediata** na **Subpasta de Saída Padrão** (`<Pasta Raiz da Imagem Original>/quick-converted-images/`) ou em uma **Pasta de Destino Customizada**.

---

## 2. User Stories

1. Como usuário do Windows, quero executar o `quick-image-converter.exe` de qualquer pasta ou pendrive sem instalador, para usá-lo imediatamente quando precisar.
2. Como usuário, quero que minhas últimas configurações (formato, qualidade, resolução, destino, remoção de EXIF, sobrescrita e "Sempre no topo") sejam restauradas automaticamente ao reabrir o app, para não reconfigurar tudo a cada uso.
3. Como usuário, quero arrastar e soltar imagens avulsas ou pastas inteiras na janela e iniciar a **Conversão Imediata** sem etapas extras de confirmação, para converter lotes em segundos.
4. Como usuário, quero que arquivos soltos avulsos sejam salvos automaticamente na **Subpasta de Saída Padrão** (`quick-converted-images`) dentro da sua pasta pai imediata, para encontrar os resultados organizados ao lado dos originais.
5. Como usuário, quero que ao arrastar uma pasta inteira com subpastas, a estrutura relativa seja preservada dentro de `quick-converted-images/` (e pastas `quick-converted-images` pré-existentes sejam ignoradas), para não misturar arquivos nem reprocessar saídas antigas.
6. Como usuário, quero poder definir uma **Pasta de Destino Customizada** quando quiser centralizar todas as saídas em um único diretório (e voltar facilmente ao modo padrão).
7. Como usuário, quero escolher o formato de saída (`WebP`, `JPEG` ou `PNG`), controlar a qualidade (`1–100`, com presets `Compacta 70`, `Balanceada 85`, `Alta 95`, WebP `100` em modo *lossless*, e PNG sempre *lossless*), e decidir se removo metadados EXIF mantendo as cores (ICC) e a orientação correta.
8. Como usuário, quero poder desmarcar **Preservar Resolução Original** e definir um limite proporcional em pixels (`Máx px`) ou porcentagem (`Escala %`) sem jamais ampliar imagens menores (*no upscale*).
9. Como usuário, quero ver no log de resultados o quanto economizei de espaço por imagem e no total, abrir a pasta de saída com um clique e nunca perder um lote inteiro caso um arquivo falhe por permissão ou corrupção.

---

## 3. Arquitetura do Sistema

### 3.1 Estrutura de Diretórios Prevista

```text
quick-image-converter/
├── package.json                      # React + Vite + TS + Tailwind + @tauri-apps/api/cli/plugin-dialog
├── index.html
├── src/                              # Frontend React (Variante C: Split Two-Column Workbench)
│   ├── App.tsx
│   ├── types/converter.ts            # Contratos tipados espelhando comandos/eventos Rust
│   ├── hooks/
│   │   ├── useTauriFileDrop.ts       # Listener getCurrentWebview().onDragDropEvent
│   │   └── usePersistentSettings.ts  # Carregamento inicial + auto-save com debounce
│   └── components/
│       ├── TitleBar.tsx              # Título + badge Portable/Fallback + botão Fixar (alwaysOnTop)
│       ├── ConfigSidebar.tsx         # Controles fixos + prévia da regra de saída
│       ├── DropZone.tsx              # Estados idle / drag_over / converting
│       └── ResultsFeed.tsx           # Resumo de economia + itens + erro/abrir pasta
└── src-tauri/
    ├── Cargo.toml                    # tauri >= 2.12, image 0.25, fast_image_resize 6.2, webp 0.3, oxipng 10.2, img-parts 0.4, rayon 1.12
    ├── tauri.conf.json               # appDirectoriesOverride: "./app-data", bundle.active: false, janela 700x455
    ├── capabilities/default.json     # Permissões mínimas (menor privilégio)
    └── src/
        ├── lib.rs                    # Probe portátil + Tauri Builder + registro de comandos
        ├── settings.rs               # Leitura/escrita atômica de settings.json em app_config_dir()
        ├── path_planner.rs           # Varredura segura de pastas + resolução determinística pré-rayon
        ├── image_pipeline.rs         # Decode, auto-orientação, resize SIMD, encode, EXIF/ICC
        └── commands.rs               # convert_batch, load_settings, save_settings, open_output_dir, get_runtime_info
```

### 3.2 Layout e Ergonomia da UI (Variante C — *Split Two-Column Workbench*)

Decisão validada no protótipo ([prototype-ui.html?variant=C](prototype-ui.html?variant=C)):

- **Janela principal:** `width: 700`, `height: 455`, `minWidth: 620`, `minHeight: 420`, `resizable: true`, `center: true`, `dragDropEnabled: true`.
- **Barra superior:** Título `Quick Image Converter`, badge de status (`Portable` quando `./app-data` está gravável; `Modo Sistema` se houve fallback para `%LOCALAPPDATA%` por pasta protegida) e botão **Fixar / No topo** (`getCurrentWindow().setAlwaysOnTop()`).
- **Barra lateral esquerda (`~275px`, fixa):**
  - Seletor segmentado de formato: `WEBP | JPEG | PNG`.
  - Bloco de qualidade:
    - Para `WEBP`/`JPEG`: presets `Compacta 70` / `Balanceada 85` / `Alta 95` + slider `1–100` (valor inicial `85`). Em `WEBP` com valor `100`, exibe aviso de modo *Lossless* automático.
    - Para `PNG`: badge informativo `100% Sem Perda` explicando otimização automática (`oxipng`).
  - Bloco de resolução: checkbox `Preservar resolução original`; quando desmarcado, alternador `Máx px` (input + atalhos `1920`, `1280`, `800`) ou `Escala %`.
  - Bloco de destino e flags: caminho atual resumido + `Alterar...` (e `Usar padrão` quando customizado estiver ativo), toggles `Remover EXIF (manter cor ICC)` (ligado por padrão) e `Sobrescrever` (desligado por padrão).
  - Rodapé fixo da sidebar com a prévia viva da regra de saída (`→ <origem>\quick-converted-images\` ou pasta customizada).
- **Área principal direita (`flex-1`):**
  - **Zona de Drop:** Ocupa toda a coluna enquanto não há resultados; ao iniciar/concluir um lote, compacta-se no topo da coluna mantendo o drop ativo para novos lotes contínuos. Usa exclusivamente eventos `onDragDropEvent` (`'enter'`, `'over'`, `'drop'`, `'leave'`) pois `dragDropEnabled: true` substitui o drop HTML5 no Windows.
  - **Lista de Resultados:** Cabeçalho com contagem (`X ok`, `Y erro`), economia total (`-XX%` + bytes economizados), botão `Abrir pasta` (abre a pasta de saída do lote/último item válido) e `Limpar`. Cada item exibe origem → saída, dimensões finais, redução de tamanho e ícone de pasta; itens com erro exibem motivo claro (e atalho `"Definir pasta"` em erros de permissão de escrita).

---

## 4. Contratos IPC e Persistência

### 4.1 Tipos Compartilhados (`AppSettings` e Lote)

```ts
export type OutputFormat = "webp" | "jpeg" | "png";
export type ResizeMode = "px" | "percent";

export interface AppSettings {
  format: OutputFormat;          // default: "webp"
  quality: number;               // 1..=100, default: 85
  preserveResolution: boolean;   // default: true
  resizeMode: ResizeMode;        // default: "px"
  maxPx: number;                 // default: 1920 (min 16)
  scalePercent: number;          // default: 75 (5..=100)
  useCustomDir: boolean;         // default: false
  customDir: string | null;      // default: null
  stripExif: boolean;            // default: true
  overwriteExisting: boolean;    // default: false
  alwaysOnTop: boolean;          // default: false
}
```

### 4.2 Comandos e Eventos Tauri

- **`get_runtime_info() -> RuntimeInfo`**
  Retorna `{ portableWritable: boolean, dataDir: string }` para informar a UI se `./app-data` está ativa ou se houve fallback para `%LOCALAPPDATA%`.
- **`load_settings() -> AppSettings`**
  Lê `<app_config_dir>/settings.json`; se ausente ou corrompido, retorna os valores padrão sem travar a inicialização. Na abertura, o frontend aplica `alwaysOnTop` na janela se `true`.
- **`save_settings(settings: AppSettings) -> Result<(), String>`**
  Chamado automaticamente com *debounce* (~250 ms) a cada alteração de controle na UI e de forma imediata ao iniciar conversão. Escreve via arquivo temporário + rename para evitar corrupção em fechamento abrupto.
- **`convert_batch(paths: string[], settings: AppSettings, channel: Channel<BatchEvent>) -> Result<BatchSummary, String>`**
  1. Salva `settings` imediatamente.
  2. Executa `path_planner::plan_batch(&paths, &settings)` sequencialmente no backend.
  3. Emite `BatchStarted { totalFiles, skippedNonImages }` pelo `Channel`.
  4. Processa os jobs em paralelo com `rayon::par_iter().map_init(Resizer::new, ...)` emitindo `ItemFinished(ItemResult)` incrementalmente à medida que cada arquivo termina.
  5. Retorna `BatchSummary { okCount, errorCount, skippedCount, totalSrcBytes, totalDstBytes }`.
- **`open_output_dir(path: string) -> Result<(), String>`**
  Valida no Rust que `path` existe e `path.is_dir()` (e opcionalmente que pertence aos diretórios de saída processados na sessão ou `customDir`), chamando `app.opener().open_path(path, None::<&str>)`.

---

## 5. Regras Determinísticas de Negócio e Pipeline

### 5.1 Varredura de Entrada e Resolução de Caminhos (`path_planner.rs`)

1. **Classificação dos caminhos recebidos no Drop:**
   - Para cada caminho recebido em `DragDropEvent::Drop`:
     - Verificar via `std::fs::symlink_metadata`: ignorar se for symlink/junction.
     - Se for **arquivo**: verificar se não é oculto (`FILE_ATTRIBUTE_HIDDEN` no Windows ou nome iniciado por `.`) e se a extensão/assinatura pertence a `jpg/jpeg, png, webp, bmp, tif/tiff, gif`.
     - Se for **pasta**: percorrer recursivamente suas subpastas reais (sem seguir symlinks/junctions), **ignorando** qualquer diretório chamado `quick-converted-images` (comparação *case-insensitive*) e pastas/arquivos ocultos.
2. **Cálculo do diretório base e caminho relativo de saída:**
   - **Modo Padrão (`useCustomDir = false` ou `customDir` vazio):**
     - Arquivo avulso `<dir>/<nome>.<ext>` → `<dir>/quick-converted-images/<nome>.<out_ext>`
     - Arquivo vindo de pasta arrastada `<pai>/<pasta>/<sub...>/<nome>.<ext>` → `<pai>/<pasta>/quick-converted-images/<sub...>/<nome>.<out_ext>`
   - **Modo Pasta Customizada (`useCustomDir = true` e `customDir` válido):**
     - Arquivo avulso `<dir>/<nome>.<ext>` → `<custom_dir>/<nome>.<out_ext>`
     - Arquivo vindo de pasta arrastada `<pai>/<pasta>/<sub...>/<nome>.<ext>` → `<custom_dir>/<pasta>/<sub...>/<nome>.<out_ext>`
3. **Conflito de nomes e determinismo paralelo (Pré-`rayon`):**
   - O `path_planner` itera todos os itens descobertos **sequencialmente** mantendo um `HashSet<PathBuf>` de destinos reservados (`reserved`, normalizado em lowercase no Windows por ser *case-insensitive*).
   - Se `overwriteExisting == false`: enquanto `candidate.exists() || reserved.contains(&key)`, testa `<stem>_1.<out_ext>`, `<stem>_2.<out_ext>`, etc.
   - Insere o caminho final em `reserved` antes de disparar o pool `rayon`. Assim, duas threads nunca escolhem o mesmo nome ao mesmo tempo (ex.: `Dia1/foto.jpg` e `Dia2/foto.jpg` soltos como avulsos em pasta customizada).
   - Se `overwriteExisting == true` e `source == destination`: como a imagem é decodificada integralmente para memória (`DynamicImage`) antes da gravação e gravada em arquivo temporário na mesma pasta antes de substituir o destino, nunca há truncamento do arquivo de origem durante a leitura.

### 5.2 Pipeline de Imagem (`image_pipeline.rs`)

1. **Decode + Metadados + Orientação:**
   - Abrir com `ImageReader::open(&src_path)?.with_guessed_format()?.into_decoder()?` (cobre inclusive arquivos com extensão trocada; para GIF animado, decodifica o **1º frame**).
   - Extrair **antes** de consumir o decoder:
     - `let orientation = decoder.orientation()?;`
     - `let icc_profile = decoder.icc_profile()?;`
     - `let mut exif_bytes = if settings.strip_exif { None } else { decoder.exif_metadata()? };`
   - Decodificar `let mut img = DynamicImage::from_decoder(decoder)?;`.
   - Aplicar `img.apply_orientation(orientation);` imediatamente (antes de calcular resolução alvo).
   - Se `exif_bytes` estiver presente, chamar `Orientation::remove_from_exif_chunk(&mut exif)` para impedir dupla rotação.
2. **Redimensionamento (`fast_image_resize 6.2.0`):**
   - Se `!settings.preserve_resolution`:
     - Modo `px`: `max_w = max_px`, `max_h = max_px` (lado maior limitado a `max_px`).
     - Modo `percent`: `scale = scale_percent / 100.0`.
     - **Trava *no upscale*:** se as dimensões calculadas forem `>= (src_w, src_h)` (ou no modo `px` `src_w <= max_px && src_h <= max_px`), **pular o `Resizer` completamente**.
   - Quando houver redução: usar `Resizer::resize` com `ResizeOptions::default()` (`Lanczos3` + `mul_div_alpha: true` para preservar bordas limpas em PNG/WebP transparentes). Normalizar formatos de pixel não suportados diretamente pelo `fast_image_resize` para `Rgba8`/`Rgb8` quando necessário.
3. **Codificação por formato:**
   - **JPEG (`image::codecs::jpeg::JpegEncoder`):**
     - Se `img.color().has_alpha()`, compor sobre fundo sólido branco `#FFFFFF` e converter para `Rgb8`.
     - `JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100))` (`4:4:4`, Rust puro).
     - Anexar `icc_profile` via `set_icc_profile` e `exif_bytes` (se `<= 65.527` bytes e `!strip_exif`) via `set_exif_metadata`.
   - **WebP (`webp 0.3.1` + `img-parts 0.4.2`):**
     - Converter para `Rgb8` ou `Rgba8` conforme `img.color().has_alpha()` (evitando `Encoder::from_image` que rejeita `Luma8`/`16-bit`).
     - Chamar `encoder.encode_simple(quality == 100, quality as f32)` (sem `unwrap` de `encode()`).
     - Injetar `icc_profile` e `exif_bytes` (se `!strip_exif`) pós-codificação com `img_parts::webp::WebP::from_bytes`.
   - **PNG (`image::codecs::png::PngEncoder` + `oxipng 10.2.1`):**
     - Codificar com `PngEncoder::new_with_quality(&mut raw_png, CompressionType::Fast, FilterType::Adaptive)`, passando `set_icc_profile` e (se `!strip_exif`) `set_exif_metadata`.
     - Passar `raw_png` por `oxipng::optimize_from_memory(&raw_png, &opts)` (`default-features = false`, `Options::from_preset(2)` com `strip` mantendo `iCCP` e removendo `eXIf` quando `strip_exif == true`).
4. **Gravação resiliente:**
   - `std::fs::create_dir_all(dest_dir)` e gravação atômica (arquivo temporário no destino + rename, ou `write` seguro). Em caso de `PermissionDenied` ou erro de I/O, retornar erro tipado no `ItemResult` com sugestão de usar Pasta Customizada, sem interromper os demais arquivos do lote.

---

## 6. Configuração Portátil e Empacotamento Tauri v2

- **`src-tauri/tauri.conf.json`:**
  - `app.appDirectoriesOverride: "./app-data"` e **`window.dataDirectory` omitido**.
  - `bundle.active: false` (gera apenas `src-tauri/target/release/quick-image-converter.exe`).
- **Fallback em pastas somente leitura (`src-tauri/src/lib.rs`):**
  - Antes de `tauri::Builder::default().run(context)`, testar escrita real em `<exe_dir>/app-data` criando/removendo arquivo sentinela `.write-probe`. Se falhar, definir `context.config_mut().app.app_directories_override = None` e registrar `portable_writable = false` no state gerenciado.
- **`src-tauri/capabilities/default.json` (Menor Privilégio):**
  - `"core:event:default"`
  - `"core:window:allow-is-always-on-top"`
  - `"core:window:allow-set-always-on-top"`
  - `"dialog:allow-open"`
  - *(Abertura de pasta delegada ao comando Rust validado `open_output_dir` com `OpenerExt::open_path`, sem liberar `opener:allow-open-path` com glob aberto ao frontend.)*
- **`src-tauri/Cargo.toml` (Perfil Release Otimizado):**
  - `tauri = { version = ">=2.12.0", ... }`
  - `oxipng = { version = "10.2", default-features = false }` (MIT, `libdeflater` estático via `cc`, sem `zopfli`/CLI extras e sem paralelismo aninhado competindo com o pool por arquivo)
  - `[profile.release]`: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

---

## 7. Estratégia de Testes e Plano de Execução

### 7.1 Testes Automatizados (`cargo test`)
Testar comportamento externo observável nas fronteiras principais:
1. **`path_planner`:**
   - Arquivo avulso → `<dir>/quick-converted-images/<nome>.<ext>`.
   - Pasta aninhada → preserva subpastas dentro de `quick-converted-images/`, ignora subpastas `quick-converted-images` pré-existentes, ocultos e não-imagens.
   - Pasta customizada → preserva `<pasta_arrastada>/<sub...>` para pastas e raiz para avulsos.
   - Conflitos em lote paralelo → `Dia1/foto.jpg` e `Dia2/foto.jpg` em destino comum geram `foto.webp` e `foto_1.webp` sem colisão; toggle sobrescrever mantém `foto.webp`.
2. **`image_pipeline`:**
   - Resize *no upscale* (imagem `800×600` com limite `1920` mantém `800×600`), proporção correta (`4000×2000` com `1000` → `1000×500`).
   - Auto-orientação EXIF (imagem com tag `Orientation = 6` rotaciona pixels para dimensões corretas e, quando EXIF é preservado, grava tag `1`).
   - Alfa transparente em PNG → JPEG compõe sobre branco sem manchas pretas; PNG → WebP preserva transparência sem halos escuros.
   - WebP `quality = 100` produz WebP lossless; `quality = 80` produz WebP lossy; PNG preserva fidelidade pixel-a-pixel.
3. **`settings`:**
   - Fallback para defaults se `settings.json` estiver ausente ou inválido; round-trip completo de serialização/desserialização.

### 7.2 Fases Incrementais de Implementação

- **Fase 1 — Scaffolding do Projeto:** Inicializar Vite + React + TS + Tailwind CSS + estrutura Tauri v2 (`@tauri-apps/cli`, `tauri >= 2.12.0`, plugins `dialog` e `opener`, capabilities mínimas, `appDirectoriesOverride: "./app-data"`).
- **Fase 2 — Motor Rust & Testes (`path_planner`, `image_pipeline`, `settings`):** Implementar lógica pura e suíte `cargo test` completa verificando todas as regras acima.
- **Fase 3 — Integração IPC & Modo Portátil (`lib.rs`, `commands.rs`):** Conectar *write-probe* fallback, `convert_batch` com `Channel`, persistência de `settings.json` e `open_output_dir`.
- **Fase 4 — Frontend Workbench (Variante C):** Implementar `TitleBar`, `ConfigSidebar`, `DropZone` (`onDragDropEvent`), `ResultsFeed` e `usePersistentSettings` (debounce + conversão).
- **Fase 5 — Build Portable & Verificação Final:** Rodar `npm run tauri build -- --no-bundle`, validar tamanho do `.exe`, executar smoke test real no Windows (drop de arquivos/pastas, criação de `./app-data/settings.json`, fechamento/reabertura restaurando config, "Sempre no topo", erro em pasta somente leitura e abertura de pasta no Explorer).

---

## 8. Fora de Escopo (v1)

- Codificação/decodificação **AVIF** e **HEIC/HEIF** (etapa futura via `dav1d`/`libheif`).
- Instaladores MSI/NSIS obrigatórios.
- Recorte (*crop*), distorção de proporção (*stretch*) ou ampliação (*upscale*).
- Pré-visualização lado a lado (antes/depois) de imagens na janela.
- Cancelamento no meio de lotes gigantes e integração com menu de contexto do Windows Explorer (registrados para avaliação futura).
