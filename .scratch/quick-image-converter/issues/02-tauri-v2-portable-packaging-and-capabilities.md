Type: research
Status: resolved

# Empacotamento portátil Tauri v2 e permissões no Windows

## Question

Investigar na documentação oficial do Tauri v2 e inspecionar o ambiente local Windows para responder às decisões de empacotamento e permissões:

1. **Modo Portátil com `appDirectoriesOverride`:** Sintaxe exata no `tauri.conf.json` (Tauri v2) para redirecionar dados/cache/WebView2 user data para `./app-data` ao lado do `.exe`, e o que acontece se o `.exe` estiver em uma pasta somente leitura (ex.: `Program Files` ou mídia bloqueada) — existe fallback seguro ou precisamos validar/tratar no Rust?
2. **Drag-and-Drop Nativo e Janela:** Configuração exata em `tauri.conf.json` e React (`getCurrentWebview().onDragDropEvent`) para receber `paths` de arquivos e pastas soltas, além da API Tauri v2 para o botão **"Sempre no topo"** (`setAlwaysOnTop`) e configurações de janela compacta.
3. **Capabilities e Plugins Mínimos:** Quais plugins oficiais do Tauri v2 (`@tauri-apps/plugin-dialog` para selecionar pasta customizada, `@tauri-apps/plugin-opener` para abrir a pasta de saída no Windows Explorer) e quais `capabilities/*.json` são estritamente necessários, mantendo o princípio do menor privilégio.
4. **Prontidão do Ambiente Local Windows (Build MSVC):** Verificar no sistema atual (sem modificar nada fora do repo) se Visual Studio Build Tools / `cl.exe` / Windows SDK / WebView2 estão presentes para compilar um projeto Tauri v2 Rust no Windows, e documentar eventuais pré-requisitos faltantes para o build portable `target/release/<app>.exe`.

## Answer

Pesquisa completa documentada em [docs/research-02-tauri-v2-portable.md](../../../docs/research-02-tauri-v2-portable.md).

**Síntese das decisões verificadas em fontes primárias:**

1. **Modo Portátil (`appDirectoriesOverride`, Tauri `>= 2.12.0`):**
   - Configurar `"app": { "appDirectoriesOverride": "./app-data" }` e **omitir** `window.dataDirectory` (deixando `null`), para que `app_local_data_dir()` — usado pelo WebView2 no Windows — aponte para `<exe_dir>\app-data`, cache para `caches` e logs para `logs`. Nunca usar `"./"` por risco de exposição de arquivos vizinhos e DLL hijacking.
   - **Sem fallback automático:** Tauri resolve `./app-data` sem testar escrita e chama `create_dir_all` na criação da WebView, falhando em pastas somente leitura (ex.: `Program Files`). É necessário testar gravabilidade no Rust antes de `Builder::run` e, se falhar, redefinir `context.config_mut().app.app_directories_override = None` para cair nos diretórios padrão do Windows (`%LOCALAPPDATA%` / `%APPDATA%`).
2. **Drag-and-Drop Nativo e Janela Compacta:**
   - Manter `dragDropEnabled: true` no `WindowConfig` (desabilita o drop HTML5 padrão no Windows e emite eventos nativos com `paths` de arquivos e pastas). Usar `getCurrentWebview().onDragDropEvent(...)` (`@tauri-apps/api/webview`) tratando `'enter'`, `'over'`, `'drop'` e `'leave'`.
   - Botão "Sempre no topo": `getCurrentWindow().setAlwaysOnTop(bool)` / `isAlwaysOnTop()` (`@tauri-apps/api/window`). Configurar janela compacta (`width: 460`, `height: 620`, `minWidth: 380`, `minHeight: 500`, `alwaysOnTop: false`) e `"bundle": { "active": false }` (ou `tauri build --no-bundle`) para gerar apenas `target/release/<app>.exe`.
3. **Capabilities e Plugins Mínimos (Menor Privilégio):**
   - `@tauri-apps/plugin-dialog`: usar apenas `"dialog:allow-open"` (em vez de `"dialog:default"`) para `open({ directory: true, multiple: false })`.
   - `@tauri-apps/plugin-opener`: `revealItemInDir` no Windows seleciona o item na pasta *pai* (`SHOpenFolderAndSelectItems`), enquanto `opener:allow-open-path` em pastas dinâmicas exigiria escopo glob amplo (`"**"`). Recomendado expor um comando Rust validado (`path.is_dir()`) chamando `OpenerExt::open_path` no backend sem liberar `opener:allow-open-path` no frontend (ou usar `"opener:allow-reveal-item-in-dir"` apenas em arquivos convertidos).
   - Capabilities mínimas em `src-tauri/capabilities/default.json` (`windows: ["main"]`): `"core:event:default"`, `"core:window:allow-is-always-on-top"`, `"core:window:allow-set-always-on-top"`, `"dialog:allow-open"`.
4. **Ambiente Local Windows (Pronto):**
   - `rustc 1.100.0`, `cargo 1.100.0` (`x86_64-pc-windows-msvc`), `node v26.13.1`, `npm 11.6.2`, VS 2022/2026 Build Tools com `cl.exe`/`link.exe`, Windows SDK (`10.0.19041.0` / `22621.0` / `26100.0`) e WebView2 Runtime (`158.0.4370.61`) estão presentes e completos. Apenas `@tauri-apps/cli` será instalado localmente no projeto (`devDependencies`).
