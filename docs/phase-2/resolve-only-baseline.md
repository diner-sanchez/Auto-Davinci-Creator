# Fase 2 — baseline Windows x64 y Resolve-only

- Fecha: 2026-08-06
- Rama: `refactor/phase-2-resolve-only`
- Base: `68b280a` (`build: establish reproducible Windows packaging baseline`)
- Estado: implementado; verificación real de Resolve pendiente por restricción de entorno

## Resultado

El producto tiene una sola superficie: DaVinci Resolve sobre Windows x64. El flujo conservado es:

```text
React -> Tauri IPC -> Rust -> HTTP 127.0.0.1:56002 -> Lua -> Resolve
                    -> transcription-engine / diarize
```

No se añadieron ni cambiaron handlers Lua, comandos del servidor Resolve ni wrappers de `resolve-api.ts`. La skill de Resolve orientó esta decisión: `autosubs_core.lua` sigue siendo el contrato operativo y no se inventaron métodos de scripting.

## Retirado

- extensión Adobe CEP completa, servidor WebSocket `8185`, API/contextos React y dependencias `tokio-tungstenite`/`futures-util` asociadas;
- selector Premiere/After Effects y claves de traducción huérfanas;
- entrada de archivo/standalone visible y selección de host; la transcripción parte siempre de pistas de la timeline Resolve;
- CLI/headless, comandos de instalación en PATH, plugin/capability Tauri CLI y documentación CLI;
- plugins/detección de plataforma usados para macOS/Linux;
- scripts, configs y workflow de empaquetado macOS/Linux;
- hooks NSIS que copiaban CEP o escribían `PlayerDebugMode` en el registro.

## Conservado

- motor local, modelos, diarización, traducción, alineación, caché y formateo;
- documentos JSON, importación/exportación SRT/TXT y edición de subtítulos;
- exportación de audio por pistas e In/Out desde Resolve;
- inserción de captions, presets Fusion, marcadores, navegación temporal y bridge localhost;
- actualizador Windows y build firmado como superficie futura, sin firmar en esta validación.

## Build y distribución

- Cargo solo expone la feature de producto `windows`, que también es el default.
- Tauri solo genera `nsis`; los recursos se enumeran de forma explícita.
- El workflow principal usa `windows-2022` y el JSON de actualización solo declara `windows-x86_64`.
- `build-windows.ps1` elimina `C:\ct\release\resources` antes de compilar. Esto corrige un hallazgo reproducido: Tauri podía conservar un CEP de builds anteriores en staging aunque ya no existiera en el workspace.

El `installer.nsi` generado contiene únicamente `AutoSubs.lua`, `caption-bin.drb` y ocho módulos Lua Resolve, además del ejecutable y sidecars. No contiene instrucciones `File` para Adobe/CEP.

## Compatibilidad y límites

La forma de los documentos existentes no se migra destructivamente. Las nuevas escrituras usan `sourceType: resolve`. La separación formal del motor descrita en ADR-0002 sigue pendiente: los crates son reutilizables, pero Tauri aún coordina descarga, progreso, rutas y ciclo de vida.

No se ejecutó `setup-resolve`, el instalador ni Resolve. El smoke test real requiere autorización para escribir fuera del workspace y un proyecto desechable, expresamente excluidos de esta sesión.
