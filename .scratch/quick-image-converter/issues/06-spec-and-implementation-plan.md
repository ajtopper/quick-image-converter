Type: task
Status: resolved
Blocked by: 02, 03, 04, 05

# Consolidar spec.md e plano de execução em Tauri v2

## Question

Unificar todas as decisões resolvidas no mapa (`.scratch/quick-image-converter/map.md`), nos tickets fechados (`01` a `05`) e no `GLOSSARY.md` em uma especificação técnica definitiva em `.scratch/quick-image-converter/spec.md`, contendo:

1. Arquitetura completa (frontend React/TS/Tailwind + backend Rust/Tauri v2 + estrutura de pastas).
2. Contratos de comandos IPC (`convert_batch`, eventos de progresso, leitura/gravação de config portátil, abertura de pasta).
3. Regras determinísticas de resolução de caminho, conflito, resize e codecs.
4. Configuração de build portátil (`tauri.conf.json`, `Cargo.toml`, perfil release otimizado).
5. Plano de implementação incremental com critérios de verificação e testes automatizados.


## Answer

Especificação definitiva consolidada em [spec.md](../spec.md), unificando o glossário ([GLOSSARY.md](../../../GLOSSARY.md)), os achados técnicos dos tickets de pesquisa ([01](01-rust-image-pipeline-and-codecs.md), [02](02-tauri-v2-portable-packaging-and-capabilities.md)), as políticas de compressão/metadados ([03](03-compression-semantics-and-metadata-policy.md)), as regras determinísticas de caminho e bordas ([04](04-drop-rules-and-output-path-edge-cases.md)) e o layout vencedor Variante C com persistência automática de `settings.json` ([05](05-ui-layout-and-batch-feedback-prototype.md)).

O plano está dividido em 5 fases incrementais de execução (Scaffolding → Motor Rust + `cargo test` → IPC/Portabilidade → UI Variante C → Build `.exe` `--no-bundle` + Smoke Test).
