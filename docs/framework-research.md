# Pesquisa Técnica de Frameworks e Stacks — Quick Image Converter

**Objetivo:** Avaliar arquiteturas e stacks para construir o **Quick Image Converter**, um aplicativo desktop portátil para Windows no qual o usuário arrasta e solta imagens, configura formato de saída, nível de compressão, preservação de resolução (ou redimensionamento) e pasta de destino opcional (padrão: `<original_image_root>/quick-converted-images/`).

> **Nota metodológica:** Todas as afirmações factuais deste documento foram verificadas diretamente em **fontes primárias** (documentação oficial da Microsoft Learn, Tauri v2, Electron, electron-builder, sharp, Wails, Avalonia, SixLabors ImageSharp, Magick.NET, Docs.rs para `egui`/`iced`/`image`/`fast_image_resize`/`libheif-rs`, Go `pkg.go.dev`, PyInstaller, Nuitka, Qt for Python/PySide6 e Pillow). *(Observação: o servidor MCP Context7 não possuía ferramentas habilitadas neste ambiente de execução, portanto a verificação de documentação primária foi conduzida integralmente via busca direta em domínios oficiais.)*

---

## 1. Requisitos Críticos do Projeto e Implicações Técnicas

1. **Executável Portátil no Windows (`.exe` único):**
   - Idealmente, o app deve ser distribuído como um único arquivo `.exe` executável diretamente (sem instalador MSI/NSIS obrigatório), sem extração lenta de dezenas/centenas de MB em `%TEMP%` a cada inicialização e sem depender de runtimes ausentes em máquinas Windows 10/11 limpas.
2. **Caminhos Reais do Sistema de Arquivos no Drag-and-Drop:**
   - Como o destino padrão de saída é `<original_image_root>/quick-converted-images/`, o app **precisa obter o caminho físico absoluto no disco** dos arquivos soltos na janela — e **não apenas** um stream/buffer em memória (`File` da Web API padrão sem path).
3. **Processamento e Compressão de Imagens:**
   - Suporte sólido a JPEG, PNG, WebP (com controle de qualidade lossy e lossless), AVIF, TIFF e idealmente HEIC/HEIF, além de redimensionamento de alta qualidade (ex.: Lanczos) e controle de qualidade/compressão, avaliando o impacto de dependências nativas C/C++ (como `libvips`, `ImageMagick`, `libwebp`, `dav1d`, `libheif`) no empacotamento portátil.

---

## 2. Fatos Fundamentais sobre Runtimes no Windows 10/11 (Microsoft Learn)

Antes de comparar os frameworks, dois fatos documentados pela Microsoft determinam o comportamento portátil no Windows:

- **Evergreen WebView2 Runtime:** Segundo a documentação oficial da Microsoft, o *Evergreen WebView2 Runtime* vem **pré-instalado nativamente como parte do Windows 11** e está presente na grande maioria dos dispositivos Windows 10 atualizados, atualizando-se de forma autônoma em segundo plano ([Microsoft Learn — Distribute your app and the WebView2 Runtime](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribute-runtime); [Evergreen vs. Fixed Version](https://learn.microsoft.com/microsoft-edge/webview2/concepts/evergreen-vs-fixed)). Aplicativos que usam WebView2 Evergreen não precisam embutir o motor Chromium no `.exe`, embora a Microsoft recomende verificar a presença do runtime na inicialização para máquinas Windows 10 antigas/corporativas.
- **.NET 8 / .NET 9 Desktop Runtime:** Diferentemente do antigo .NET Framework 4.x, o **.NET moderno (.NET 8, .NET 9 e posteriores) não é pré-instalado no Windows 10 ou Windows 11** ([Microsoft Learn — .NET Desktop Runtime](https://learn.microsoft.com/en-us/dotnet/core/install/windows)). Portanto, um app WPF/Avalonia/WinUI 3 portátil precisa ser publicado como **Self-Contained** (embutindo o runtime) ou **Native AOT**, caso contrário exigirá instalação prévia manual do runtime pelo usuário.

---

## 3. Tabela Comparativa Geral

| Candidato | `.exe` Único Verdadeiro (Sem extração em `%TEMP%`?) | Dependência de Runtime no Win 10/11 | Caminho Real no Drag-and-Drop | Stack de Imagem (Formatos + Compressão + Resize) | Pegada / Startup / Memória |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Tauri v2** (Rust + WebView2) | **Sim.** Binário nativo único (`target/release/<app>.exe`), sem extração em `%TEMP%`. Suporta modo portátil de dados via `appDirectoriesOverride`. | WebView2 Evergreen (pré-instalado no Win 11 / maioria do Win 10). *Fixed Runtime* opcional adiciona ~180 MB em pasta ao lado. | **Nativo e direto:** `DragDropEvent::Drop` retorna `paths: Vec<PathBuf>` / `string[]` com `dragDropEnabled: true` (padrão). | `image` + `fast_image_resize` (SIMD). JPEG/PNG/TIFF/AVIF enc (`ravif`) em Rust puro; **atenção:** WebP lossy exige crate `webp` (`libwebp` C); AVIF dec usa `dav1d`; HEIC exige `libheif-rs` (vcpkg/MSVC). | Binário muito pequeno (~poucos MB); startup rápido; baixo consumo de RAM comparado ao Electron (usa WebView2 do SO). |
| **Rust Native GUI (`egui`/`eframe` ou `iced`)** | **Sim.** Binário nativo 100% autocontido, zero extração em `%TEMP%`. | **Zero** (nem WebView2, nem .NET). Apenas drivers gráficos padrão do Windows (`glow`/OpenGL ou `wgpu`/DX12). | **Nativo e direto:** `egui::DroppedFile.path` (`Option<PathBuf>`); `iced::window::Event::FileDropped(PathBuf)`. | Mesmo stack Rust acima (`image`, `fast_image_resize`, `webp`, `ravif`/`dav1d`, `libheif-rs`). | **Menor pegada possível:** `eframe` ~15–28+ MB padrão, **~4–6,5 MB** com `lto="fat"` + `strip=true`; startup instantâneo; memória mínima. |
| **.NET 8/9 + WPF** | **Parcial.** `PublishSingleFile=true` + `IncludeNativeLibrariesForSelfExtract=true` gera um `.exe`, mas **extrai DLLs nativas do WPF/runtime para `%TEMP%\.net\<app>-<hash>`** no startup. Não suporta Native AOT. | Se Self-Contained: nenhum. Se Framework-Dependent: exige .NET Desktop Runtime (não vem no Windows). | **Nativo e direto:** `AllowDrop="True"` + `e.Data.GetData(DataFormats.FileDrop)` (`string[]`). | **`SixLabors.ImageSharp`** (100% C# gerenciado): JPEG, PNG, WebP, TIFF, resize ótimo — **sem AVIF/HEIC nativos**. **`Magick.NET`**: todos os formatos (AVIF/HEIC/WebP), mas traz `Magick.Native-*.dll` nativa. | Pacote Self-Contained grande; startup rápido após extração inicial em `%TEMP%`; RAM moderada. |
| **.NET 8/9 + Avalonia** | **Parcial/Avançado.** Suporta `PublishSingleFile` (extração em `%TEMP%`) e **suporta Native AOT (`PublishAot=true`)**, mas DLLs nativas (`libSkiaSharp.dll`, `libHarfBuzzSharp.dll`, `av_libglesv2.dll`) ficam ao lado do `.exe` salvo uso de pacotes comunitários de linkagem estática. | Se Self-Contained ou Native AOT: nenhum runtime prévio exigido. | **Nativo e direto:** `DragDrop.AllowDrop` + `e.DataTransfer.GetFiles()` + `item.TryGetLocalPath()`. | Mesmo ecossistema .NET: `ImageSharp` (sem C/C++, sem AVIF/HEIC nativos) ou `Magick.NET` (completo, mas com `Magick.Native-*.dll`). | Com Native AOT: **~15–20 MB** (ou menos com static linking), startup muito rápido sem JIT e menor RAM que WPF JIT. |
| **WinUI 3 (Windows App SDK)** | **Fraco para portátil.** Desde o WinAppSDK 1.5 suporta `PublishSingleFile` apenas em apps *unpackaged + self-contained*, **extraindo todo o SDK e runtime para `%TEMP%`**. `PublishTrimmed` causa crash (`0xc000027b`). | Nenhum quando `WindowsAppSDKSelfContained=true` + `SelfContained=true`, porém perde identidade de pacote MSIX. | **Nativo com armadilhas:** `AllowDrop="True"` + `e.DataView.GetStorageItemsAsync()` (`StorageFile.Path`). Exige `Background` não-nulo (ex.: `Transparent`) e sofre bloqueio UIPI se elevado. | Mesmo ecossistema .NET (`ImageSharp` / `Magick.NET`). | Pacote muito pesado (embute .NET + todo Windows App SDK); startup com extração pesada em `%TEMP%`. |
| **Go + Wails (v2/v3)** | **Sim.** Binário nativo único com assets embarcados (`embed.FS`), zero extração em `%TEMP%`. | WebView2 Evergreen (pré-instalado no Win 11 / maioria do Win 10). | **Nativo via bridge WebView2:** `EnableFileDrop: true`, atributo HTML `data-file-drop-target` e callback `OnFileDrop(..., paths []string)`. | **Ponto fraco em Go puro:** stdlib só tem JPEG/PNG/GIF; `golang.org/x/image/webp` é **decode-only** (não codifica WebP). WebP encode/AVIF/HEIC ou `bimg` (`libvips`) exigem **CGo + DLLs externas no Windows**, quebrando a simplicidade de `.exe` único. | Binário enxuto; startup rápido; memória baixa (WebView2). |
| **Electron + `sharp`** | **Não é verdadeiro `.exe` estático.** O target `portable` do `electron-builder` é um SFX (NSIS/7z) que **descompacta todo o Chromium + Node + `sharp` em `%TEMP%` a cada execução**. | Nenhum (embute Chromium + Node.js completos). | **Requer API específica:** `File.path` foi **removido no Electron 32**; exige `webUtils.getPathForFile(file)` no preload script para obter o path real. | **Excelente (exceto HEIC):** `sharp` (`libvips` pré-compilado) faz JPEG, PNG, WebP, **AVIF** e TIFF com velocidade extrema. Porém, **HEIC/HEVC é excluído dos binários pré-compilados** por patentes H.265. | Maior pegada de disco, startup mais lento (extração SFX em `%TEMP%` + boot do Chromium) e maior consumo de RAM. |
| **Python + PySide6 / CustomTkinter** | **Não.** PyInstaller `--onefile` extrai todo o interpretador + Qt/Tk para `%TEMP%\_MEIxxxxxx` a cada boot. Nuitka `--onefile` também extrai para `%TEMP%` (ou usa cache em `%LOCALAPPDATA%` com `--onefile-cache-mode=cached`). | Nenhum (embute Python + Qt/Tk). | **PySide6:** nativo via `setAcceptDrops(True)` + `dropEvent` -> `mimeData().urls()` -> `url.toLocalFile()`. **CustomTkinter:** **não possui DnD nativo** (exige extensão C `tkinterdnd2` + hook manual no PyInstaller). | **Excelente (Pillow 11.3+):** JPEG, PNG, WebP, TIFF e **AVIF nativo** nos wheels (via `libavif` >= 1.0); HEIC via `pillow-heif` (`libheif`); resize `Image.Resampling.LANCZOS`. | Pacote grande com PySide6 (centenas de MB extraídos no `--onefile`), startup lento sem cache e risco de falsos positivos de antivírus no `%TEMP%`. |

---

## 4. Análise Detalhada por Candidato

### 4.1. Tauri v2 (Rust Backend + WebView2 Frontend)

- **Executável Portátil no Windows:**
  - Ao executar `tauri build`, além dos instaladores NSIS/WiX, o Tauri gera o executável compilado diretamente em `src-tauri/target/release/<app>.exe` ([Tauri v2 Windows Installer Docs](https://v2.tauri.app/distribute/windows-installer/)).
  - Não há extração de arquivos para `%TEMP%`: trata-se de um binário Rust nativo que utiliza dinamicamente o **Evergreen WebView2 Runtime** já presente no Windows 11 e na maioria dos Windows 10 ([Microsoft Learn — WebView2 Distribution](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribute-runtime)).
  - Se houver necessidade de rodar em Windows 10 antigos sem WebView2 e sem internet, o Tauri suporta `webviewInstallMode` com `type: "fixedRuntime"`, porém isso exige distribuir a pasta do runtime (~180 MB) junto com o executável ([Tauri v2 WindowsConfig](https://v2.tauri.app/reference/config/#windowsconfig)).
  - **Modo portátil verdadeiro de configurações:** Por padrão, o WebView2 e apps Tauri gravam dados/cache em `%APPDATA%` / `%LOCALAPPDATA%`. A opção `app.appDirectoriesOverride` no `tauri.conf.json` (ex.: `"./app-data"`) redireciona os diretórios de dados, cache (inclusive o *user data* do WebView2 no Windows) e logs para uma pasta relativa ao executável ([Tauri v2 AppDirectoriesOverride](https://v2.tauri.app/reference/config/#appdirectoriesoverride)).
- **Caminhos Reais no Drag-and-Drop:**
  - Na configuração padrão (`"dragDropEnabled": true` em `app.windows`), o backend nativo do Tauri intercepta o evento de soltura do SO antes do navegador, fornecendo os caminhos absolutos no disco via `onDragDropEvent` (`DragDropEvent::Drop` com `event.payload.paths` contendo `string[]` no JS ou `PathBuf` no Rust) ([Tauri v2 Webview `onDragDropEvent`](https://v2.tauri.app/reference/javascript/api/namespace/webview/#ondragdropevent); [WindowsConfig](https://v2.tauri.app/reference/config/#windowsconfig)).
  - *Atenção importante:* com `dragDropEnabled: true`, eventos HTML5 padrão (`onDrop` do DOM) **não** disparam para arquivos — toda a zona de drop e feedback visual (`over`, `drop`, `leave`) deve usar `onDragDropEvent`.
- **Stack de Imagem em Rust:**
  - **`image` + `fast_image_resize`:** A crate `image` suporta leitura/escrita de JPEG, PNG e TIFF em Rust puro ([Docs.rs — `image`](https://docs.rs/image/latest/image/)), enquanto `fast_image_resize` fornece redimensionamento extremamente rápido com SIMD (SSE4.1, AVX2, Neon) incluindo `Lanczos3` ([Docs.rs — `fast_image_resize`](https://docs.rs/fast_image_resize/latest/fast_image_resize/)).
  - **Pegadinhas importantes de codecs no ecossistema Rust:**
    1. **WebP lossy:** O `WebPEncoder` embutido na crate `image` (baseado em `image-webp`) **suporta apenas codificação lossless (VP8L)** (`WebPEncoder::new_lossless`). Para comprimir WebP **lossy** com controle de qualidade (`0–100`), a própria documentação da crate `image` recomenda usar `libwebp` (via crate `webp`, que compila C via `cc` — linkagem estática fácil no MSVC, sem DLL externa) ([Docs.rs — `image::codecs::webp::WebPEncoder`](https://docs.rs/image/latest/image/codecs/webp/struct.WebPEncoder.html)).
    2. **AVIF:** A codificação (`AvifEncoder::new_with_speed_quality`) usa a crate `ravif` em Rust puro com paralelismo via `rayon` ([Docs.rs — `AvifEncoder`](https://docs.rs/image/latest/image/codecs/avif/struct.AvifEncoder.html)), mas a **decodificação** de AVIF (`AvifDecoder`) tradicionalmente depende de `dav1d` (C/Assembly via `dav1d-sys`), exigindo atenção no setup de build no Windows (`nasm`/MSVC).
    3. **HEIC/HEIF:** Requer a crate `libheif-rs`, que no Windows MSVC depende de `vcpkg` (`cargo-vcpkg`). Para manter um único `.exe` sem DLLs extras (`heif.dll`, `libde265.dll`), é necessário compilar com o triplet estático `VCPKG_DEFAULT_TRIPLET=x64-windows-static` ([GitHub — `libheif-rs`](https://github.com/Cykooz/libheif-rs)).
- **DX e Performance:** Excelente UX moderna com HTML/CSS/TypeScript (React/Svelte/Solid/Vanilla) aliada a processamento paralelo multi-thread em Rust (`rayon`) sem gargalos de IPC quando os caminhos dos arquivos são passados diretamente para comandos Rust.

---

### 4.2. Rust Native GUI (`egui`/`eframe` ou `iced`)

- **Executável Portátil no Windows:**
  - É o padrão-ouro em portabilidade pura: compila para um único `.exe` estático nativo sem WebView2, sem .NET, sem Python e sem extração em `%TEMP%`.
  - Com perfil de release otimizado (`opt-level = 3` ou `"z"`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`) e `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`, um binário `eframe` cai de **15–28+ MB** (perfil padrão) para **4–6,5 MB** ([Docs.rs — `eframe`](https://docs.rs/eframe/latest/eframe/); [GitHub — `emilk/egui`](https://github.com/emilk/egui)).
  - **Ressalva gráfica no Windows:** Tanto `eframe` (`glow`/OpenGL ou `wgpu`/DX12) quanto `iced` (`wgpu`) renderizam via GPU. Em máquinas muito antigas, sessões RDP ou VMs sem aceleração gráfica decente, `glow` (OpenGL) ou `wgpu` podem exigir fallback de driver ou configuração cuidadosa de backend.
- **Caminhos Reais no Drag-and-Drop:**
  - **`egui` / `eframe`:** Via `ctx.input(|i| i.raw.dropped_files.clone())`, cada item é um `egui::DroppedFile` com o campo `pub path: Option<PathBuf>` preenchido automaticamente pelo backend `egui-winit` no Windows ([Docs.rs — `egui::DroppedFile`](https://docs.rs/egui/latest/egui/struct.DroppedFile.html)).
  - **`iced`:** Via subscription de eventos de janela (`iced::window::events()`), emite `iced::window::Event::FileDropped(PathBuf)` e `FileHovered(PathBuf)` — um evento para cada arquivo solto ([Docs.rs — `iced::window::Event`](https://docs.rs/iced/latest/iced/window/enum.Event.html)).
- **Stack de Imagem:** Idêntico ao do backend Rust do Tauri v2 (`image` + `fast_image_resize` + `webp` para lossy WebP + `ravif`/`dav1d` opcional + `libheif-rs` opcional).
- **DX:** UI imediata (`egui`) é excelente para ferramentas utilitárias rápidas e compactas, embora criar uma interface visual altamente polida (animações, temas, tabelas complexas, seletores customizados) exija mais código manual do que CSS/HTML ou XAML.

---

### 4.3. .NET 8/9 + WPF e .NET 8/9 + Avalonia

- **Executável Portátil no Windows:**
  - Como o .NET 8/9 Desktop Runtime **não** vem pré-instalado no Windows 10/11 ([Microsoft Learn](https://learn.microsoft.com/en-us/dotnet/core/install/windows)), a distribuição portátil exige `--self-contained true`.
  - **WPF (`.NET 8/9`):**
    - **Não suporta Native AOT** devido à dependência intensa de reflection dinâmica e COM interop ([Microsoft Learn — Native AOT deployment](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/)).
    - Usando `<PublishSingleFile>true</PublishSingleFile>` + `<IncludeNativeLibrariesForSelfExtract>true</IncludeNativeLibrariesForSelfExtract>`, todas as DLLs gerenciadas são carregadas da memória, mas as bibliotecas nativas do WPF e do runtime (`PresentationNative_cor3.dll`, `wpfgfx_cor3.dll`, etc.) **são extraídas para `%TEMP%\.net\<app>-<hash>`** na inicialização ([Microsoft Learn — Single-file deployment](https://learn.microsoft.com/en-us/dotnet/core/deploying/single-file/overview)).
  - **Avalonia (`.NET 8/9`):**
    - Suporta `PublishSingleFile` padrão (mesma extração em `%TEMP%` para nativos) **e suporta Native AOT (`<PublishAot>true</PublishAot>`)**, gerando inicialização muito rápida sem JIT e menor consumo de RAM, com tamanho típico em torno de ~15–20 MB em apps básicos ([Avalonia Docs — Native AOT](https://docs.avaloniaui.net/docs/deployment/native-aot)). Requer `x:CompileBindings="True"` e atenção a trimming.
    - **Pegadinha do Native AOT Single-File no Avalonia:** O mecanismo padrão `IncludeNativeLibrariesForSelfExtract` **não embute** automaticamente as DLLs nativas do SkiaSharp/HarfBuzz/ANGLE (`libSkiaSharp.dll`, `libHarfBuzzSharp.dll`, `av_libglesv2.dll`) dentro do executável AOT ([AvaloniaUI/Avalonia #9503](https://github.com/AvaloniaUI/Avalonia/issues/9503)). Sem usar pacotes comunitários de linkagem estática (como `peaceshi/Avalonia-NativeAOT-SingleFile`), essas 3 DLLs precisam acompanhar o `.exe` na mesma pasta (ou ser empacotadas com weavers como Costura/Fody, que voltam a extrair em temp).
- **Caminhos Reais no Drag-and-Drop:**
  - **WPF:** `AllowDrop="True"` no controle, manipulando `DragOver`/`Drop` com `e.Data.GetData(DataFormats.FileDrop) as string[]` ([Microsoft Learn — WPF Drag and Drop Overview](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/advanced/drag-and-drop-overview)).
  - **Avalonia:** `DragDrop.AllowDrop="True"`, checando `e.DataTransfer.Contains(DataFormat.File)` e iterando `e.DataTransfer.GetFiles()` com `item.TryGetLocalPath()` ([Avalonia Docs — Drag and Drop](https://docs.avaloniaui.net/docs/guides/input-and-interaction/drag-and-drop)).
- **Stack de Imagem:**
  - **`SixLabors.ImageSharp`:** Biblioteca 100% gerenciada em C# (zero C/C++ nativo!). Suporta nativamente leitura/escrita e controle de qualidade/resize para **JPEG, PNG, WebP (lossy e lossless), TIFF, GIF, BMP, TGA, QOI** ([SixLabors Docs — Image Formats](https://docs.sixlabors.com/articles/imagesharp/formats.html); [Resize](https://docs.sixlabors.com/articles/imagesharp/resize.html)). **Limitação:** **não suporta AVIF nem HEIC nativamente** — requer extensões de terceiros que envolvem `libheif` nativo (como `HeyRed.ImageSharp.Heif`). Além disso, atente para a licença comercial/dual do ImageSharp para uso comercial acima de certo faturamento.
  - **`Magick.NET` (`dlemstra/Magick.NET`):** Wrapper completo do ImageMagick com suporte a **JPEG, PNG, WebP, AVIF, HEIC, TIFF**, etc. Porém, depende da biblioteca nativa `Magick.Native-*.dll`, exigindo `IncludeNativeLibrariesForSelfExtract=true` (extração em `%TEMP%`) ou envio da DLL ao lado do `.exe` ([GitHub — `dlemstra/Magick.NET`](https://github.com/dlemstra/Magick.NET)).

---

### 4.4. WinUI 3 (Windows App SDK) — Por que sua história portátil difere

- **Por que o WinUI 3 é problemático para um `.exe` portátil:**
  - O WinUI 3 foi projetado primariamente para distribuição empacotada (**MSIX**). O suporte a `PublishSingleFile` em modo *unpackaged* só passou a existir a partir do **Windows App SDK 1.5**, e funciona **exclusivamente** quando combinado com `WindowsPackageType=None`, `WindowsAppSDKSelfContained=true`, `SelfContained=true` e `IncludeAllContentForSelfExtract=true` ([Microsoft Learn — Deploy unpackaged apps](https://learn.microsoft.com/windows/apps/windows-app-sdk/distribute-unpackaged-app)).
  - Na prática, esse modo empacota o .NET inteiro **mais** todo o Windows App SDK em um executável muito grande que **descompacta todas as dependências para uma pasta temporária na primeira execução**.
  - **Não suporta Trimming (`PublishTrimmed=true`):** A Microsoft documenta que habilitar trimming quebra metadados WinRT/XAML essenciais, causando crash imediato na inicialização (`0xc000027b` em `Microsoft.UI.Xaml.dll`).
  - Por ser *unpackaged*, também perde recursos atrelados à identidade de pacote MSIX.
- **Drag-and-Drop:** Usa `AllowDrop="True"` + `e.DataView.GetStorageItemsAsync()` retornando `StorageFile` com `.Path` ([Microsoft Learn — `DragEventArgs.DataView`](https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.drageventargs.dataview)), exigindo explicitamente um `Background` não-nulo no painel (ex.: `Background="Transparent"`) para que eventos de mouse/drop disparem, e respeitando o isolamento UIPI do Windows.
- **Conclusão sobre WinUI 3:** Apesar da aparência nativa do Windows 11, sua engenharia de empacotamento portátil é muito inferior à de Avalonia, Tauri v2 ou Rust nativo.

---

### 4.5. Go + Wails (v2 / v3)

- **Executável Portátil no Windows:**
  - Compila o backend Go e os assets web (`embed.FS`) em um **único `.exe` estático** sem extração em `%TEMP%`, usando o **WebView2** do sistema operacional ([Wails Docs](https://wails.io/docs/introduction)).
- **Caminhos Reais no Drag-and-Drop:**
  - Muito bem resolvido: habilita-se `EnableFileDrop: true` nas opções da janela, marca-se os elementos HTML aceitos com `data-file-drop-target` (recebendo automaticamente a classe CSS `wails-drop-target-active` durante o hover) e recebe-se os caminhos reais via `runtime.OnFileDrop(ctx, func(x, y int, paths []string) { ... })` ([Wails Docs — Drag and Drop](https://wails.io/docs/reference/runtime/drag-and-drop)).
- **O Grande Gargalo: Stack de Imagem em Go:**
  - A biblioteca padrão do Go (`image/jpeg`, `image/png`, `image/gif`) e `golang.org/x/image/tiff` cobrem apenas formatos clássicos.
  - O pacote oficial `golang.org/x/image/webp` é **estritamente decode-only** — ele lê WebP, mas **não codifica WebP** ([pkg.go.dev — `golang.org/x/image/webp`](https://pkg.go.dev/golang.org/x/image/webp)).
  - Não há suporte nativo na stdlib para **AVIF** ou **HEIC**.
  - Para suportar WebP lossy, AVIF e HEIC com qualidade/velocidade em Go, recorre-se a pacotes com **CGo** (como `bimg` com `libvips`, `chai2010/webp`, etc.). No Windows, usar `bimg`/`libvips` via CGo exige toolchain C (MinGW/MSYS2), configuração manual de `CFLAGS`/`LDFLAGS` e resulta na necessidade de distribuir dezenas de `.dll`s do `libvips` junto ao `.exe` (ou compilar estaticamente de forma complexa), **destruindo o benefício de "binário único Go puro"** ([libvips Windows Docs](https://www.libvips.org/install.html); [pkg.go.dev — `bimg`](https://pkg.go.dev/gopkg.in/h2non/bimg.v1)).

---

### 4.6. Electron + `sharp`

- **Executável Portátil no Windows:**
  - O target `portable` do `electron-builder` gera um único `.exe` empacotado com NSIS/7z (`LZMA`). Entretanto, **não é um binário executável diretamente**: a cada inicialização, o launcher descompacta o bundle completo (Electron + Chromium + Node.js + `@img/sharp-win32-x64`) para `%TEMP%` (configurável via `portable.unpackDirName`, por padrão um KSUID único/pasta temporária) ([electron-builder — Portable](https://www.electron.build/configuration/nsis#portable)).
- **Caminhos Reais no Drag-and-Drop:**
  - A partir do **Electron 32**, a propriedade não-padrão `file.path` em objetos Web `File` foi **completamente removida** por alinhamento aos padrões web e segurança. Para obter o caminho real no disco após o drop, o app deve usar **`webUtils.getPathForFile(file)`** dentro do *preload script* e enviá-lo ao processo principal via IPC ([Electron Docs — `webUtils`](https://www.electronjs.org/docs/latest/api/web-utils)).
- **Stack de Imagem (`sharp`):**
  - Baseado em `libvips` com binários pré-compilados rápidos e baixo uso de memória no pipeline de imagem.
  - Suporta leitura e escrita com controle fino de qualidade e resize (`fit: 'inside'`, `withoutEnlargement: true`) para **JPEG, PNG (incluindo quantização via `quality` e `compressionLevel`), WebP, AVIF e TIFF** ([sharp Docs — Output API](https://sharp.pixelplumbing.com/api-output)).
  - **Restrição importante em HEIC:** Os binários pré-compilados oficiais do `sharp` (`@img/sharp-libvips`) **não incluem suporte a HEIC/HEVC (H.265)** devido a riscos de licenciamento de patentes (apenas AVIF royalty-free é incluído). Suportar HEIC exige compilar `libvips` + `libheif` + `libde265`/`x265` manualmente a partir do código-fonte ([sharp Docs — Output HEIF](https://sharp.pixelplumbing.com/api-output#heif)).
- **Pegada e Startup:** Pior relação peso/benefício para um utilitário portátil simples: pacote grande, startup mais lento pela descompactação em `%TEMP%` + inicialização do Chromium, e maior uso de RAM.

---

### 4.7. Python + PySide6 / CustomTkinter + PyInstaller / Nuitka

- **Executável Portátil no Windows:**
  - **PyInstaller (`--onefile --windowed`):** Cria um `.exe` único, mas na execução o bootloader extrai o interpretador Python, DLLs do Qt/Tk e bibliotecas (frequentemente centenas de MB com PySide6) para `%TEMP%\_MEIxxxxxx` (`sys._MEIPASS`) antes de iniciar o processo principal ([PyInstaller Docs — Runtime Information](https://pyinstaller.org/en/stable/runtime-information.html)). Isso causa inicialização visivelmente lenta (vários segundos) e frequentes alertas falsos-positivos de antivírus/Windows Defender.
  - **Nuitka (`--onefile`):** Compila Python para C, mas em modo `--onefile` também extrai binários e assets para `%TEMP%\onefile_%PID%_%TIME%` por padrão. O Nuitka ameniza o problema de startup recorrente oferecendo `--onefile-cache-mode=cached` combinado com `--onefile-tempdir-spec="%LOCALAPPDATA%\..."`, evitando re-extração em execuções seguintes ([Nuitka User Manual — Onefile](https://nuitka.net/doc/user-manual.html#onefile-finding-files)).
- **Caminhos Reais no Drag-and-Drop:**
  - **PySide6 (Qt 6):** Suporte nativo robusto com `setAcceptDrops(True)` e tratamento de `dragEnterEvent`/`dropEvent` extraindo `event.mimeData().urls()` -> `url.isLocalFile()` -> `url.toLocalFile()` ([Qt for Python Docs — `QMimeData`](https://doc.qt.io/qtforpython-6/PySide6/QtCore/QMimeData.html)).
  - **CustomTkinter:** **Não possui drag-and-drop de arquivos nativo.** Exige integrar a biblioteca externa `tkinterdnd2` (que injeta o binário nativo `tkdnd`), frequentemente exigindo hooks extras no PyInstaller (`collect_data_files('tkinterdnd2')`) para evitar falhas de Empacotamento `--onefile` ([PyPI — `tkinterdnd2`](https://pypi.org/project/tkinterdnd2/)).
- **Stack de Imagem (Pillow):**
  - A partir do **Pillow 11.3.0**, suporte de leitura e escrita a **AVIF** foi integrado diretamente aos wheels oficiais (via `libavif` >= 1.0.0), somando-se a **JPEG, PNG, WebP (lossy e lossless) e TIFF**, além de `Image.Resampling.LANCZOS` ([Pillow Docs — Image File Formats](https://pillow.readthedocs.io/en/latest/handbook/image-file-formats.html)).
  - Para **HEIC/HEIF**, utiliza-se o plugin `pillow-heif` (baseado em `libheif`).
- **DX:** Desenvolvimento muito rápido em Python, mas experiência de distribuição portátil no Windows frágil (tamanho final elevado com PySide6, lentidão no `--onefile` sem cache e atrito com antivírus).

---

## 5. Recomendações Arquiteturais para o Quick Image Converter

Independentemente da escolha final de UI, os requisitos exatos do projeto sugerem as seguintes decisões de arquitetura:

1. **Resolução de Caminho de Saída Seguro (`<original_image_root>/quick-converted-images/`):**
   - Sempre derive o diretório de saída a partir do `PathBuf`/`Path.GetDirectoryName` do caminho real entregue pelo evento nativo de Drop (`DragDropEvent::Drop`, `DroppedFile.path`, `TryGetLocalPath()` ou `DataFormats.FileDrop`).
   - Se o usuário arrastar arquivos de múltiplos diretórios diferentes no mesmo lote, calcule `<original_image_root>/quick-converted-images/` **por arquivo de origem** (quando o caminho customizado estiver desativado), ou grave tudo na pasta customizada escolhida.
   - Evite sobrescrever arquivos existentes silenciosamente caso o usuário converta no mesmo formato: implemente sufixo incremental ou opção clara de conflito (`image.webp` → `image_1.webp` ou opção "Sobrescrever").
2. **Preservação de Metadados / Orientação EXIF:**
   - Fotos de smartphones frequentemente usam a tag EXIF `Orientation` (ex.: rotação 90°/270°). Se a biblioteca decodificar apenas os pixels brutos sem aplicar auto-orientação antes de redimensionar e re-codificar, as fotos sairão rotacionadas. Aplique auto-orientação explícita no pipeline de decodificação (ou copie/atualize EXIF conforme preferência do usuário).
3. **Processamento em Lote Paralelo Sem Travar a UI:**
   - Redimensionamento e compressão AVIF/WebP são intensivos em CPU. Execute a fila de conversão em *worker threads* dedicadas (ex.: `rayon` / `tokio::task::spawn_blocking` em Rust, ou `Parallel.ForEachAsync` / `Task.Run` em .NET) reportando progresso incremental para a UI.
4. **Estratégia Prática para Formatos Modernos (HEIC vs AVIF/WebP/JPEG/PNG):**
   - **JPEG, PNG, WebP (lossy/lossless) e AVIF** cobrem 95%+ dos fluxos desktop/web com excelente suporte sem problemas severos de licenciamento ou complexidade de build.
   - Se **HEIC/HEIF** (fotos de iPhone no Windows) for requisito obrigatório desde o dia 1, o stack precisa de `libheif` (`libheif-rs` com `vcpkg` estático em Rust, ou `Magick.NET` em .NET, ou `pillow-heif` em Python) — ciente do custo em complexidade de build ou tamanho do binário.

---

## 6. Top Recomendações Concretas e Trade-offs

### 1ª Recomendação (Melhor Equilíbrio UX + Portabilidade + Stack de Imagem): **Tauri v2 (Rust + WebView2)**
- **Por quê:** Produz um **único `.exe` portátil verdadeiro sem extração em `%TEMP%`**, aproveita o **WebView2 Evergreen já pré-instalado no Windows 11 (e na maioria do Windows 10)**, suporta isolamento portátil de dados via `appDirectoriesOverride: "./app-data"`, entrega caminhos reais no drop via `onDragDropEvent` (`dragDropEnabled: true`), permite uma UI web extremamente polida e responsiva para pré-visualização/configuração de lotes e processa tudo em Rust nativo multi-thread (`image` + `fast_image_resize` + `webp` para lossy WebP + `ravif`).
- **Trade-offs:**
  - Exige conhecimento de Rust + Frontend Web (HTML/TS/CSS).
  - Em máquinas Windows 10 muito antigas/corporativas sem WebView2 Evergreen e sem internet, seria necessário enviar a pasta `fixedRuntime` (~180 MB) ao lado do `.exe`.
  - Suporte a WebP lossy exige a crate `webp` (`libwebp` C compilado estaticamente), decodificação AVIF usa `dav1d` (C/ASM) e HEIC exige `libheif-rs` com `vcpkg` (`x64-windows-static`).

### 2ª Recomendação (Melhor Portabilidade Pura / Zero Dependências do SO): **Rust Native GUI (`egui`/`eframe` ou `iced`)**
- **Por quê:** Se a prioridade máxima for um **`.exe` único minúsculo (~4–6,5 MB otimizado no `eframe`)** que abre instantaneamente e funciona até em Windows sem WebView2 e sem .NET — sem nenhuma extração em `%TEMP%` e com acesso direto a `PathBuf` no `DroppedFile` (`egui`) ou `FileDropped` (`iced`).
- **Trade-offs:**
  - Experiência visual e estilização de UI (sliders elaborados, listas com miniaturas, layout responsivo) exigem mais código manual do que HTML/CSS ou XAML.
  - Compartilha os mesmos detalhes de build das crates C/C++ opcionais (`libwebp`, `dav1d`, `libheif-rs` via `vcpkg` estático) caso queira WebP lossy, decode AVIF e HEIC.
  - Depende de renderização OpenGL (`glow`) ou DX12/Vulkan (`wgpu`), podendo exigir atenção em ambientes sem aceleração gráfica (VMs/RDP antigos).

### 3ª Recomendação (Melhor Opção para Ecossistema C#/.NET): **.NET 8/9 + Avalonia (Self-Contained Single-File ou Native AOT)**
- **Por quê:** Se o time preferir produtividade em C#/XAML ao invés de Rust. Avalonia possui drag-and-drop limpo com `TryGetLocalPath()`, UI moderna consistente e `SixLabors.ImageSharp` entrega JPEG/PNG/WebP (lossy + lossless)/TIFF/resize em **100% C# gerenciado** sem nenhuma DLL C/C++ de imagem. Com Native AOT, oferece startup rápido sem JIT e pegada reduzida (~15–20 MB base).
- **Trade-offs:**
  - `ImageSharp` **não suporta AVIF nem HEIC** nativamente (e possui licença comercial paga acima do limite gratuito). Adicionar `Magick.NET` resolve todos os formatos, mas reintroduz `Magick.Native-*.dll` nativa.
  - No modo `PublishSingleFile` tradicional, extrai DLLs nativas em `%TEMP%`; no modo `PublishAot`, requer deixar 3 DLLs do SkiaSharp/HarfBuzz ao lado do `.exe` ou configurar pacotes comunitários de linkagem estática (`Avalonia-NativeAOT-SingleFile`).

### Opções Não Recomendadas para Este Caso Específico
- **Electron + `sharp`:** Descompactação em `%TEMP%` a cada execução no target `portable`, consumo pesado de RAM/disco e ausência de HEIC nos binários pré-compilados do `sharp`.
- **WinUI 3:** Empacotamento *unpackaged* single-file pesado com extração obrigatória do Windows App SDK inteiro em `%TEMP%` e proibição de trimming.
- **Go + Wails:** Excelente para `.exe` portátil, mas o ecossistema de imagens em Go puro carece de WebP encoding (`golang.org/x/image/webp` é *decode-only*), AVIF e HEIC, forçando CGo + `libvips` DLLs no Windows.
- **Python + PyInstaller/Nuitka:** Extração de centenas de MB (PySide6) em `%TEMP%\_MEIxxxxxx`, startup lento no `--onefile` e alta taxa de falsos positivos em antivírus.
