# Quick Image Converter

Utilitário desktop portátil para Windows focado em conversão rápida de imagens via drag-and-drop com configuração prévia de formato, compressão, resolução e destino.

## Language

**Pasta Raiz da Imagem Original**:
O diretório de origem usado para ancorar a saída padrão: para um arquivo solto avulso, é a sua pasta pai imediata; para uma pasta arrastada, é a própria pasta arrastada (preservando subpastas relativas abaixo dela).
_Avoid_: Diretório corrente, pasta temporária, raiz do drive

**Subpasta de Saída Padrão**:
A subpasta `quick-converted-images` criada automaticamente dentro da Pasta Raiz da Imagem Original quando nenhum destino customizado está ativo.
_Avoid_: Pasta de saída fixa, pasta de cache

**Pasta de Destino Customizada**:
Um diretório explícito escolhido pelo usuário que substitui a Subpasta de Saída Padrão para todas as imagens convertidas enquanto estiver ativo.
_Avoid_: Pasta padrão, diretório de origem

**Conversão Imediata**:
Execução automática da fila de conversão no instante em que o usuário solta arquivos ou pastas na área de drop, utilizando as configurações já selecionadas na tela.
_Avoid_: Fila manual, envio em duas etapas

**Preservar Resolução Original**:
Modo em que largura e altura em pixels da imagem de entrada são mantidas idênticas na saída (após aplicar eventual correção de orientação EXIF).
_Avoid_: Redimensionar sem corte, escala 100% com reamostragem
