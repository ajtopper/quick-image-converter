# Pesquisa Tauri v2 — Empacotamento Portátil, Drag-and-Drop, Capabilities e Ambiente Windows

Pesquisa baseada em fontes primárias oficiais do Tauri v2 (`v2.tauri.app`, código-fonte oficial em `github.com/tauri-apps/tauri` e `github.com/tauri-apps/plugins-workspace`) e inspeção somente leitura do ambiente local Windows.

---

## 1. Modo Portátil com `appDirectoriesOverride`

### 1.1 Versão mínima e sintaxe exata em `tauri.conf.json`

A propriedade `app > appDirectoriesOverride` foi introduzida no **Tauri v2.12.0** (commit [`7dbfc1fe5`](https://github.com/tauri-apps/tauri/commit/7dbfc1fe5c36143b6a4614cbbd9d4c14ee9dfdcf), PR `#14620`, registrado em `crates/tauri/CHANGELOG.md`). Portanto, o `Cargo.toml` do projeto deve exigir **`tauri >= 2.12.0`** (atualmente `2.13.0` na branch `dev`).

Para modo portátil mantendo todos os dados ao lado do executável em uma subpasta dedicada `./app-data`:

```json
{
  "app": {
    "appDirectoriesOverride": "./app-data",
    "windows": [
      {
        "label": "main",
        "title": "Quick Image Converter",
        "width": 460,
        "height": 620,
        "minWidth": 380,
        "minHeight": 500,
        "resizable": true,
        "center": true,
        "alwaysOnTop": false,
        "dragDropEnabled": true
      }
    ]
  },
  "bundle": {
    "active": false
  }
}
```

> **Alternativa de build flavor (CLI):** Caso se deseje manter `tauri.conf.json` agnóstico e ativar o modo portátil apenas no build portátil, o Tauri v2 aceita sobrescrita via CLI (`https://v2.tauri.app/reference/config/#appdirectoriesoverride`):
> ```powershell
> npx tauri build --no-bundle --config '{ "app": { "appDirectoriesOverride": "./app-data" } }'
> ```

### 1.2 Como os caminhos e o WebView2 são resolvidos

Conforme a documentação oficial (`https://v2.tauri.app/reference/config/#appdirectoriesoverride`) e a implementação em `crates/tauri/src/path/mod.rs` (`AppDirectory::root_override_subdirectory` e `PathResolver::resolve_override_path`) e `crates/tauri/src/path/desktop.rs`:

- Quando `appDirectoriesOverride` é uma string única (`AppDirectoriesOverride::Root`):
  - `app_config_dir` (`$APPCONFIG`), `app_data_dir` (`$APPDATA`) e `app_local_data_dir` (`$APPLOCALDATA`) resolvem para `<exe_dir>\app-data`.
  - `app_cache_dir` (`$APPCACHE`) resolve para `<exe_dir>\app-data\caches`.
  - `app_log_dir` (`$APPLOG`) resolve para `<exe_dir>\app-data\logs`.
- **WebView2 User Data Directory no Windows:** Em `crates/tauri/src/manager/webview.rs` (linhas 580–591), quando `window.dataDirectory` **não** está definido (`None`), o Tauri no Windows e Linux resolve automaticamente `manager.path().app_local_data_dir()` e o define como `webview_attributes.data_directory`.
  - **Regra obrigatória:** **NÃO** definir `dataDirectory` na configuração da janela (`WindowConfig`), pois conforme `https://v2.tauri.app/reference/config/#datadirectory` e `crates/tauri-utils/src/config.rs` (linha 2649), *"This path is not affected by the `app > appDirectoriesOverride` config."* Deixando `dataDirectory` omitido, o WebView2 grava automaticamente seus dados (`EBWebView`, cache, `localStorage`) dentro de `./app-data`.
- **Alerta de segurança (nunca usar `"./"`):** A documentação oficial adverte explicitamente contra usar `"./"`, pois permissões baseadas em `$APPDATA`/`$APPCONFIG`/`$APPLOCALDATA` herdariam toda a pasta ao lado do `.exe` (ex.: `Downloads`), e qualquer permissão de escrita permitiria substituição de arquivos/DLLs carregados pelo executável. Usar sempre uma subpasta exclusiva como `"./app-data"`.

### 1.3 O que acontece em pasta somente leitura (ex.: `Program Files`) e fallback seguro no Rust

**Não existe fallback automático no Tauri.** A verificação no código-fonte confirma:
1. Em `crates/tauri/src/path/mod.rs` (`resolve_override_path`, linhas 534–537), caminhos relativos são apenas concatenados a `self.app_binary_dir()?` (`exe_dir`) sem checar se o diretório é gravável.
2. Em `crates/tauri/src/manager/webview.rs` (linhas 593–597), ao criar a webview, o Tauri executa:
   ```rust
   if let Some(user_data_dir) = &pending.webview_attributes.data_directory {
     if !user_data_dir.exists() {
       create_dir_all(user_data_dir)?;
     }
   ```
   Se o `.exe` estiver em `C:\Program Files\...`, em mídia somente leitura ou em pasta sem permissão NTFS de escrita, `create_dir_all` retorna `Err(PermissionDenied)` e aborta a criação da janela/aplicação (e mesmo se `./app-data` já existir sem permissão de escrita, o WebView2 falha ao inicializar seu perfil/arquivos de lock).
3. A própria documentação (`https://v2.tauri.app/reference/config/#appdirectoriesoverride`) confirma: *"A path relative to the executable only works where the executable's directory is writable... Everywhere else every write to an app directory fails at runtime"*.

**Solução recomendada — validação e fallback explícito antes de `Builder::run`:**
A documentação oficial expõe `context.config_mut().app.app_directories_override` justamente para ajuste em tempo de execução. Antes de inicializar o `tauri::Builder`, devemos testar a gravabilidade real de `<exe_dir>/app-data` (criando a pasta e gravando/removendo um arquivo sentinela) e fazer fallback para `None` (que restaura `%LOCALAPPDATA%\<identifier>` / `%APPDATA%\<identifier>`) se a pasta estiver bloqueada:

```rust
use std::path::Path;
use tauri::utils::config::AppDirectoriesOverride;

fn is_dir_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".write-probe");
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(file) => {
            drop(file);
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn run() {
    let mut context = tauri::generate_context!();

    let portable_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("app-data")));

    let using_portable = portable_dir
        .as_deref()
        .map(is_dir_writable)
        .unwrap_or(false);

    if !using_portable {
        // Fallback seguro para diretórios padrão do Windows (%LOCALAPPDATA% / %APPDATA%)
        context.config_mut().app.app_directories_override = None;
    } else if context.config().app.app_directories_override.is_none() {
        context.config_mut().app.app_directories_override =
            Some(AppDirectoriesOverride::Root("./app-data".into()));
    }

    tauri::Builder::default()
        // ... plugins e state (ex.: informar à UI se using_portable == false)
        .run(context)
        .expect("error while running tauri application");
}
```

---

## 2. Drag-and-Drop Nativo e Janela Compacta

### 2.1 Configuração em `tauri.conf.json` (`dragDropEnabled` e janela compacta)

Conforme `https://v2.tauri.app/reference/config/#dragdropenabled`:
- `dragDropEnabled` tem valor padrão **`true`**.
- No Windows, manter `dragDropEnabled: true` faz o Tauri substituir o handler padrão de drag-and-drop do WebView2 para emitir `DragDropEvent` nativos com os caminhos absolutos (`paths`) de arquivos e pastas soltos.
- **Implicação importante para o React:** Com `dragDropEnabled: true`, o drag-and-drop HTML5 padrão do navegador fica desabilitado no Windows. Portanto, não usar eventos DOM `onDrop` para ler arquivos — usar exclusivamente `getCurrentWebview().onDragDropEvent(...)` e estilizar o estado de hover/drop a partir dos eventos `'enter'`, `'over'` e `'leave'` do próprio Tauri.

### 2.2 Listener React com `getCurrentWebview().onDragDropEvent`

Conforme `https://v2.tauri.app/reference/javascript/api/namespacewebview/#ondragdropevent` e `packages/api/src/webview.ts` (linhas 773–825):
Os payloads possíveis de `DragDropEvent` são:
- `{ type: 'enter', paths: string[], position: PhysicalPosition }` (dispara ao entrar na janela arrastando arquivos e/ou pastas)
- `{ type: 'over', position: PhysicalPosition }`
- `{ type: 'drop', paths: string[], position: PhysicalPosition }` (contém os caminhos completos de arquivos e pastas soltas)
- `{ type: 'leave' }`

Exemplo seguro em React (tratando desmontagem assíncrona antes de `Promise` resolver):

```tsx
import { useEffect, useState } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';

export function useTauriFileDrop(onDropPaths: (paths: string[]) => void) {
  const [isDragging, setIsDragging] = useState(false);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active) return;
        const { payload } = event;
        if (payload.type === 'enter') {
          setIsDragging(true);
        } else if (payload.type === 'drop') {
          setIsDragging(false);
          if (payload.paths.length > 0) {
            onDropPaths(payload.paths);
          }
        } else if (payload.type === 'leave') {
          setIsDragging(false);
        }
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [onDropPaths]);

  return isDragging;
}
```

### 2.3 Botão "Sempre no topo" (`setAlwaysOnTop`)

Conforme `https://v2.tauri.app/reference/javascript/api/namespacewindow/#setalwaysontop` e `packages/api/src/window.ts` (linhas 931–936 e 1533–1538):
- `await getCurrentWindow().setAlwaysOnTop(alwaysOnTop: boolean): Promise<void>`
  - **Requer explicitamente** a permissão `core:window:allow-set-always-on-top` (NÃO incluída em `core:window:default`).
- `await getCurrentWindow().isAlwaysOnTop(): Promise<boolean>`
  - Usa `core:window:allow-is-always-on-top`, já incluída em `core:window:default`.

```ts
import { getCurrentWindow } from '@tauri-apps/api/window';

const win = getCurrentWindow();
const current = await win.isAlwaysOnTop();
await win.setAlwaysOnTop(!current);
```

---

## 3. Capabilities e Plugins Mínimos (Princípio do Menor Privilégio)

### 3.1 `@tauri-apps/plugin-dialog` (`tauri-plugin-dialog`) — Seleção de pasta de saída

- Fonte: `https://v2.tauri.app/plugin/dialog/` e `plugins/dialog/permissions/default.toml` em `tauri-apps/plugins-workspace`.
- Uso no frontend para selecionar pasta customizada:
  ```ts
  import { open } from '@tauri-apps/plugin-dialog';

  const selectedDir = await open({
    directory: true,
    multiple: false,
    title: 'Selecionar pasta de saída',
  });
  ```
- **Menor privilégio:** `"dialog:default"` concede `allow-message`, `allow-save` e `allow-open`. Se o app usa apenas o seletor de pasta no frontend, conceder **somente `"dialog:allow-open"`**.

### 3.2 `@tauri-apps/plugin-opener` (`tauri-plugin-opener`) — Abrir pasta de saída no Windows Explorer

A inspeção do código-fonte oficial em `github.com/tauri-apps/plugins-workspace` (`plugins/opener/src/reveal_item_in_dir.rs`, `src/open.rs`, `src/commands.rs`, `src/scope.rs` e `permissions/default.toml`) revela **duas nuances críticas**:

1. **`revealItemInDir(path)` vs `openPath(path)` no Windows:**
   - `reveal_item_in_dir.rs` chama `SHOpenFolderAndSelectItems(parent, [item])` no Windows. Se você passar o caminho da **pasta** `C:\Imagens\Convertidas`, o Explorer abrirá `C:\Imagens` com a pasta `Convertidas` selecionada (não *dentro* dela). Já se você passar o caminho de um **arquivo** convertido (`C:\Imagens\Convertidas\foto.webp`), o Explorer abrirá `C:\Imagens\Convertidas` com `foto.webp` selecionado!
   - `openPath(outputDir)` (`open::that_detached(path)`) abre diretamente a pasta `C:\Imagens\Convertidas` no Explorer.
2. **Problema de escopo em `opener:allow-open-path` para pastas arbitrárias:**
   - `"opener:default"` inclui `allow-open-url`, `allow-reveal-item-in-dir` e `allow-default-urls` — **não** inclui `allow-open-path`.
   - O comando `open_path` verifica escopo de path e programa (`scope.is_path_allowed`). Para permitir que o frontend abra *qualquer* pasta escolhida pelo usuário em tempo de execução via `openPath`, seria preciso liberar um glob amplo (ex.: `"**"`), o que viola o menor privilégio porque `openPath` também permite abrir executáveis/scripts arbitrários.
3. **Estratégia recomendada (menor privilégio estrito):**
   - **Opção A (mais segura para abrir a pasta em si):** Não conceder `opener:allow-open-path` ao frontend! Criar um comando Rust dedicado `open_output_dir(app: AppHandle, path: PathBuf)` que valida `path.is_dir()` (e opcionalmente que o caminho corresponde ao último diretório de saída usado) e chama `app.opener().open_path(path, None::<&str>)` diretamente no Rust via `tauri_plugin_opener::OpenerExt`. Assim o frontend não ganha capacidade de abrir arquivos arbitrários nem URLs.
   - **Opção B (se usar apenas API JS do plugin para revelar o arquivo convertido):** Conceder apenas `"opener:allow-reveal-item-in-dir"` (em vez de `"opener:default"`), passando o caminho de um arquivo recém-convertido para abrir a pasta de saída com o item selecionado.

### 3.3 Arquivo `src-tauri/capabilities/default.json` mínimo recomendado

Considerando `core:event:default` (necessário para `onDragDropEvent`: `allow-listen`, `allow-unlisten`), `core:window:allow-is-always-on-top`, `core:window:allow-set-always-on-top` e `dialog:allow-open` (e utilizando comando Rust validado com `OpenerExt` para abrir o diretório de saída, ou adicionando `"opener:allow-reveal-item-in-dir"` caso o frontend chame `revealItemInDir`):

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Least-privilege capability for Quick Image Converter main window",
  "windows": ["main"],
  "permissions": [
    "core:event:default",
    "core:window:allow-is-always-on-top",
    "core:window:allow-set-always-on-top",
    "dialog:allow-open"
  ]
}
```

> Nota: Caso comandos adicionais da janela/webview venham a ser usados no frontend (ex.: `close`, `minimize`, `startDragging` se houver barra de título customizada), adicionar apenas as permissões granulares correspondentes (`core:window:allow-minimize`, etc.) ou usar `"core:default"` como base se preferir conveniência sobre granularidade mínima.

---

## 4. Prontidão do Ambiente Local Windows (Build MSVC)

Inspeção somente leitura executada no host Windows atual:

| Requisito | Status | Detalhes encontrados na máquina |
|---|---|---|
| **Rust / Cargo** | OK | `rustc 1.100.0 (0ef1bc386 2026-11-09)`, `cargo 1.100.0 (3acc79c0c 2026-11-05)` |
| **Target MSVC** | OK | `x86_64-pc-windows-msvc` instalado via `rustup` |
| **Node.js / npm** | OK | `node v26.13.1`, `npm 11.6.2` |
| **Visual Studio / MSVC Build Tools** | OK | `vswhere.exe` detectou instâncias completas (`isComplete: true`): VS Community 2022 (`17.12.4`), VS 2026 Build Tools (`18.7.1`), VS 2022 Build Tools (`17.12.4`) e VS 2019 Build Tools (`16.11.43`). `cl.exe` e `link.exe` (`Hostx64\x64`) presentes (`14.51.36231`, `14.42.34433`, `14.29.30133`). |
| **Windows 10/11 SDK** | OK | `10.0.19041.0`, `10.0.22621.0` e `10.0.26100.0` em `C:\Program Files (x86)\Windows Kits\10\` |
| **WebView2 Runtime** | OK | Versão `158.0.4370.61` em `C:\Program Files (x86)\Microsoft\EdgeWebView\Application` |
| **Tauri CLI (`cargo-tauri`)** | Não global (normal) | Não instalado globalmente no PATH; deve ser instalado como devDependency do projeto (`@tauri-apps/cli@^2`) e invocado via `npm run tauri ...` |

### Conclusão de prontidão e empacotamento portable

- **Ambiente 100% pronto** para compilar um projeto Tauri v2 com toolchain MSVC no Windows sem necessidade de instalar Visual Studio Build Tools, Windows SDK ou WebView2 adicionais.
- Para gerar apenas o executável portátil `src-tauri/target/release/<app>.exe` sem gerar instaladores MSI/NSIS:
  - Definir `"bundle": { "active": false }` no `tauri.conf.json` ou rodar `npm run tauri build -- --no-bundle`.
  - O `.exe` resultante utiliza o Microsoft Edge WebView2 Evergreen Runtime já presente no Windows 10/11 (evitando embutir ~180 MB do Fixed Version Runtime descrito em `webviewInstallMode: "fixedRuntime"`).

---

## Fontes Primárias Consultadas

1. Tauri v2 Configuration Reference (`appDirectoriesOverride`, `dataDirectory`, `dragDropEnabled`, `alwaysOnTop`, `WebviewInstallMode`): `https://v2.tauri.app/reference/config/`
2. Tauri v2 CLI Reference (`--no-bundle`, `--config`): `https://v2.tauri.app/reference/cli/`
3. Tauri v2 JS API — Webview (`getCurrentWebview`, `onDragDropEvent`): `https://v2.tauri.app/reference/javascript/api/namespacewebview/` e `packages/api/src/webview.ts`
4. Tauri v2 JS API — Window (`getCurrentWindow`, `setAlwaysOnTop`, `isAlwaysOnTop`): `https://v2.tauri.app/reference/javascript/api/namespacewindow/` e `packages/api/src/window.ts`
5. Tauri v2 ACL Core Permissions (`core:default`, `core:event:default`, `core:window:default`, `core:window:allow-set-always-on-top`): `https://v2.tauri.app/reference/acl/core-permissions/`
6. Tauri v2 Dialog & Opener Plugins Docs: `https://v2.tauri.app/plugin/dialog/` e `https://v2.tauri.app/plugin/opener/`
7. Tauri v2 Rust Source (`tauri-apps/tauri` `dev`):
   - `crates/tauri/CHANGELOG.md` (entrada `2.12.0` / commit `7dbfc1fe5` / PR `#14620`)
   - `crates/tauri-utils/src/config.rs` (`AppDirectoriesOverride`, `AppDirectoryOverrides`, `WindowConfig`)
   - `crates/tauri/src/path/mod.rs` & `crates/tauri/src/path/desktop.rs` (`resolve_override_path`, `app_local_data_dir`)
   - `crates/tauri/src/manager/webview.rs` (uso de `app_local_data_dir` e `create_dir_all` no Windows)
8. Tauri Plugins Workspace Source (`tauri-apps/plugins-workspace` `v2`):
   - `plugins/dialog/permissions/default.toml`
   - `plugins/opener/src/commands.rs`, `plugins/opener/src/open.rs`, `plugins/opener/src/reveal_item_in_dir.rs`, `plugins/opener/src/scope.rs`, `plugins/opener/permissions/default.toml`
