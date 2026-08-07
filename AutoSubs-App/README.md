# AutoSubs App

Cliente Windows x64 y backend local para DaVinci Resolve.

## Flujo

```text
src/ (React/TypeScript)
  -> comandos Tauri
src-tauri/src/ (Rust)
  -> motor local en crates/transcription-engine y crates/diarize
  -> resolve_bridge.rs -> 127.0.0.1:56002
src-tauri/resources/modules/autosubs_core.lua
  -> API de scripting de DaVinci Resolve
```

El frontend selecciona pistas de la timeline, Rust solicita la exportación al servidor Lua, procesa el audio localmente y devuelve un documento de subtítulos. La inserción vuelve por el mismo puente.

## Comandos

| Comando | Resultado |
|---|---|
| `npm run build:web` | valida TypeScript y genera `dist` |
| `npm run dev:win` | inicia Tauri para Windows |
| `npm run setup:win` | valida toolchain, instala locks npm y prepara FFmpeg fijado |
| `npm run build:win` | genera NSIS x64 unsigned |
| `npm run build:win:signed` | exige certificado y claves del actualizador |

El instalador empaqueta únicamente `AutoSubs.lua`, `caption-bin.drb` y los módulos Lua Resolve declarados explícitamente en `tauri.conf.json`.
