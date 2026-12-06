Type: prototype
Status: resolved
Blocked by: 03, 04

# Protótipo da janela compacta, controles e feedback de lote

## Question

Validar visualmente e interativamente a ergonomia da janela única compacta do **Quick Image Converter** antes da implementação final:

1. **Hierarquia visual e tamanho da janela:** Como dispor controles de saída (Formato, Qualidade, Resolução, Destino, EXIF, Sempre no topo) acima ou ao lado da área de drop mantendo a janela compacta e imediatamente utilizável ao abrir.
2. **Estados da Área de Drop:** Aparência e microcopy nos estados *pronto para soltar*, *arrastando arquivos sobre a janela* e *convertendo lote*.
3. **Log de Resultados e Ações Pós-Conversão:** Exibição clara de economia de tamanho (`2.4 MB → 310 KB (-87%)`), caminho de saída clicável / botão "Abrir pasta", indicadores de erro por item e botão para limpar histórico da sessão.


## Answer

Decisões fechadas a partir do protótipo ([prototype-ui.html?variant=C](../prototype-ui.html?variant=C)):

1. **Layout Vencedor — Variante C (`Split Two-Column Workbench`):**
   - Janela horizontal compacta (~`700×455`, redimensionável com mínimo confortável ex.: `620×420`).
   - **Barra superior:** Título do app, badge `Portable` (indicando modo portátil ativo ou fallback caso pasta seja somente leitura) e botão de fixação **"Fixar / No topo"** (`setAlwaysOnTop`).
   - **Coluna esquerda (`~275px`, barra lateral de regras):** Todos os controles sempre visíveis sem precisar expandir gavetas:
     - Formato (`WEBP | JPEG | PNG`),
     - Qualidade (`1–100` + presets `Compacta 70`, `Balanceada 85`, `Alta 95`, aviso de lossless em WebP `100` e bloco informativo *100% Sem Perda* quando `PNG`),
     - Resolução (`Preservar resolução original` vs `Máx px` / `Escala %` sem upscale),
     - Destino (`<pasta raiz original>/quick-converted-images/` vs `Alterar...` / `Usar padrão`),
     - Toggles `Remover EXIF (manter cor ICC)` e `Sobrescrever`,
     - Prévia fixa no rodapé da sidebar mostrando o padrão de saída ativo (`→ <origem>\quick-converted-images\` ou pasta customizada).
   - **Coluna direita (área principal):**
     - **Zona de Drop** ocupando toda a coluna quando a lista está vazia (`idle`/`drag_over`) e compactando automaticamente para o topo quando há resultados (`converting`/`done`).
     - **Lista de resultados do lote** abaixo do drop com contador de sucesso/erro, economia total (`-XX%` e bytes economizados), botão global **"Abrir pasta"** + **"Limpar"**, e por item: nome antes → depois, dimensões, economia `%`, ícone 📂 para abrir pasta e botão rápido `"Definir pasta"` em erros de permissão de escrita.
2. **Persistência Automática das Últimas Configurações:**
   - Salvar automaticamente em `./app-data/settings.json` (via `app_config_dir()`, respeitando o fallback caso o `.exe` esteja em pasta somente leitura) **a cada alteração de controle (com debounce) e ao executar conversão**, restaurando todas as preferências na abertura seguinte (incluindo `alwaysOnTop`).
