# Contexto para agentes

Este fork es Windows x64 + DaVinci Resolve exclusivamente. No reintroduzca CLI, entrada standalone, Adobe CEP, macOS o Linux.

## Topología

```text
React/TypeScript -> Tauri IPC -> Rust
Rust -> crates locales de análisis
Rust -> HTTP 127.0.0.1:56002 -> autosubs_core.lua -> Resolve
```

- El frontend nunca llama directamente al servidor Lua; use `resolve_bridge.rs`.
- Preserve el contrato Lua y contraste cualquier ampliación con la documentación Resolve instalada.
- Los recursos empaquetados se enumeran explícitamente en `src-tauri/tauri.conf.json`.
- El build soportado es `npm run build:win`; `npm run setup:win` solo prepara dependencias y FFmpeg, no instala toolchains.
- No ejecute `npm run setup-resolve` sin autorización: escribe fuera del workspace.
- Toda cadena visible debe mantenerse sincronizada en las ocho locales.

Documentación: [README](README.md), [contribución](CONTRIBUTING.md), [integración Resolve](Resolve-Integration/README.md) y [baseline técnico](docs/phase-2/resolve-only-baseline.md).
