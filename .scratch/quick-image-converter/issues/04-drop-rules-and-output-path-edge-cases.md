Type: grilling
Status: resolved

# Regras de caminho de saída, pastas arrastadas e bordas do lote

## Question

Fechar todas as regras de borda sobre origem, destino e conflitos de arquivos no lote:

1. **Pastas arrastadas com subpastas e recursão:**
   - Ao arrastar uma pasta que contém uma subpasta `quick-converted-images/` de uma conversão anterior, ela deve ser **ignorada automaticamente** para evitar reprocessamento em loop?
   - Symlinks/junctions de diretório no Windows devem ser ignorados para evitar loops infinitos?
2. **Pasta de Destino Customizada + Pastas Arrastadas:**
   - Quando a **Pasta de Destino Customizada** estiver ativa e o usuário arrastar uma pasta `Viagem/` com subpastas `Dia1/`, preservamos `Dia1/` dentro da pasta customizada ou salvamos tudo achatado na pasta customizada?
   - E se o usuário arrastar dois arquivos com o mesmo nome vindos de pastas diferentes (`Dia1/foto.jpg` e `Dia2/foto.jpg`) no mesmo lote para a mesma pasta customizada?
3. **Conflito de Nomes e Sobrescrita:**
   - Confirmar padrão de nomenclatura incremental (`foto_1.webp`, `foto_2.webp`) e decidir se haverá um checkbox/opção explícita para "Sobrescrever arquivos existentes".
4. **Falha de escrita na pasta de origem (ex.: pasta protegida):**
   - Caso não haja permissão de escrita em `<pasta_original>/quick-converted-images/`, reportar erro claro no item da lista (sugerindo escolher uma pasta de destino customizada) sem travar o restante do lote?


## Answer

Decisões fechadas com o usuário:

1. **Varredura de Pastas Arrastadas:**
   - Recursão ilimitada em subpastas reais, **ignorando automaticamente** diretórios chamados `quick-converted-images` (case-insensitive no Windows), **symlinks/junctions** (via `symlink_metadata()` para evitar loops) e **arquivos/pastas ocultos** (`FILE_ATTRIBUTE_HIDDEN` no Windows ou prefixo `.`).
   - Arquivos cuja extensão ou assinatura não corresponda a `JPEG, PNG, WebP, BMP, TIFF, GIF` são ignorados silenciosamente na varredura (contabilizando opcionalmente quantos arquivos não suportados foram ignorados no resumo do lote).
2. **Resolução de Caminhos no Modo Padrão vs Pasta de Destino Customizada:**
   - **Modo Padrão:**
     - Arquivo avulso `<dir>/<nome>.<ext>` → `<dir>/quick-converted-images/<nome>.<out_ext>`.
     - Pasta arrastada `<pai>/<pasta_arrastada>/<sub...>/<nome>.<ext>` → `<pai>/<pasta_arrastada>/quick-converted-images/<sub...>/<nome>.<out_ext>`.
   - **Modo Pasta de Destino Customizada (`<custom_dir>`):**
     - Arquivo avulso → `<custom_dir>/<nome>.<out_ext>`.
     - Pasta arrastada `<pai>/<pasta_arrastada>/<sub...>/<nome>.<ext>` → `<custom_dir>/<pasta_arrastada>/<sub...>/<nome>.<out_ext>` (preserva a pasta arrastada e suas subpastas internas, evitando colisões ao arrastar várias pastas no mesmo lote).
3. **Conflito de Nomes, Sobrescrita e Determinismo Paralelo:**
   - Padrão: **sufixo incremental** (`nome_1.ext`, `nome_2.ext`, ...) quando o caminho destino já existe no disco ou já foi reservado no mesmo lote.
   - Disponibilizar toggle opcional **"Sobrescrever existentes"** (desligado por padrão).
   - **Invariante de concorrência:** o planejamento dos caminhos de saída de todo o lote ocorre sequencialmente *antes* da execução paralela (`rayon`), mantendo um `HashSet` de caminhos já reservados para eliminar *race conditions* entre threads.
   - *Proteção contra auto-sobrescrita:* se a origem estiver dentro de uma Pasta Customizada idêntica ao destino e "Sobrescrever existentes" estiver ativo, evitar ler e truncar o mesmo arquivo simultaneamente (decodificar para memória antes de escrever, ou gravar em arquivo temporário e substituir atomicamente).
4. **Erros de Permissão e GIFs Animados:**
   - Falha de escrita (ex.: pasta protegida/somente leitura) ou arquivo corrompido registra erro claro no item correspondente (sugerindo escolher uma Pasta de Destino Customizada quando for erro de permissão) e **continua o processamento do restante do lote**.
   - **GIF animado na entrada:** converte o **1º frame** normalmente para o formato estático escolhido.
