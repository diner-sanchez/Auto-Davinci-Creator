# Índice canónico de Fases 1–7

Este índice describe la línea funcional acumulativa del fork Windows x64 + DaVinci Resolve. Los documentos de una fase registran el estado alcanzado en ese momento; las restricciones operativas vigentes están en `AGENTS.md`, `README.md` y `CONTRIBUTING.md`.

| Fase | Resultado | Documento | Evidencia |
|---:|---|---|---|
| 1 | Build Windows x64 reproducible | [baseline](phase-1/windows-build-baseline.md) | incluida en el baseline |
| 2 | Producto exclusivo Resolve | [baseline](phase-2/resolve-only-baseline.md) | [pruebas](phase-2/test-evidence.md) |
| 3 | Explorador de Media Pool y timelines | [diseño](phase-3/media-pool-explorer.md) | [pruebas](phase-3/test-evidence.md) |
| 4 | Pipeline de análisis reanudable | [diseño](phase-4/basic-analysis-pipeline.md) | [pruebas](phase-4/test-evidence.md) |
| 5 | Highlights explicables y revisión persistente | [diseño](phase-5/basic-highlight-selection.md) | [pruebas](phase-5/test-evidence.md) |
| 6 | Arquetipos y secuenciación determinista | [diseño](phase-6/archetypes-sequencing.md) | [pruebas](phase-6/test-evidence.md) |
| 7 | Escritura transaccional en timelines | [diseño](phase-7/timeline-writing.md) | [pruebas](phase-7/test-evidence.md) |

La arquitectura acumulada es:

```text
React/TypeScript -> Tauri IPC -> Rust -> crates locales de análisis
                                  -> resolve_bridge.rs
                                  -> HTTP 127.0.0.1:56002
                                  -> autosubs_core.lua
                                  -> DaVinci Resolve
```

React nunca accede directamente al servidor Lua. Las escrituras de Fase 7 requieren preflight confirmado, una timeline nueva o duplicada y verificación posterior antes de registrar éxito.
