# Línea base técnica de fase 0

Fecha: 2026-08-06

Estado: auditoría reproducible; sin cambios funcionales

## Repositorio y alcance

- Fork (`origin`): `https://github.com/diner-sanchez/Auto-Davinci-Creator.git`.
- Original (`upstream`): `https://github.com/tmoroney/auto-subs.git`.
- Línea base: `origin/main` en `15eddb9047b6c33abbb820290889a0f17c83951f`.
- Referencia de release, no línea base: tag `v3.8.0` en `17a5fd4360892091630ed7b0bfd74d9e6bb9dcb4`.
- Ramas locales: `main` intacta, `develop` desde `main` y trabajo en `chore/phase-0-audit`.
- La especificación recibida se preserva en `docs/product-spec.md`.
- Esta fase documenta y prueba. No elimina standalone, CLI, Adobe ni interfaces públicas.

## Entorno observado

| Componente | Versión o estado |
|---|---|
| Git | 2.45.1.windows.1 |
| Node.js | 24.11.1 |
| npm | 11.19.0 |
| Rust / Cargo | 1.97.1, stable `x86_64-pc-windows-msvc` |
| CMake | 3.29.2 (distribución Strawberry Perl) |
| LLVM / Clang | 22.1.8, instalado durante la auditoría |
| Visual Studio Build Tools | 2022 17.14.29 y 2026 18.8.2; para CMake 3.29 se debe usar 2022 |
| Vulkan SDK | 1.4.350.0, instalado durante la auditoría |
| DaVinci Resolve | 21.0.4.5 |
| API local de Resolve | `C:\ProgramData\Blackmagic Design\DaVinci Resolve\Support\Developer\Scripting\README.txt` |

Rust, Clang, MSVC con herramientas C++ y Vulkan SDK son prerrequisitos reales de la feature `windows`. CMake 3.29 no conoce el generador `Visual Studio 18 2026`; debe usarse Build Tools 2022 o actualizar CMake con verificación explícita.

## Arquitectura real

```text
React 18 + TypeScript + Vite
  -> invoke("resolve_bridge", { args: { payload, timeoutSecs } })
  -> comando Tauri / Rust (reqwest)
  -> HTTP POST http://127.0.0.1:56002/
  -> servidor LuaJIT en Resolve
  -> API de Resolve/Fusion
```

La webview no llama directamente a Lua: las respuestas cortas con `Connection: close` bloqueaban el plugin HTTP, por lo que `resolve_bridge.rs` actúa como proxy. El bridge solo acepta loopback fijo y devuelve el cuerpo como texto; TypeScript hace `JSON.parse` y convierte respuestas de error Lua en `ResolveApiError`.

Otros caminos del producto actual:

- React -> Tauri IPC -> `transcription-engine` -> Whisper/ONNX/Pyannote y FFmpeg local.
- Rust -> WebSocket `127.0.0.1:8185` -> extensión CEP -> Premiere Pro / After Effects.
- El mismo ejecutable expone CLI/headless y standalone; comparte tipos de transcripción, modelos, formateo, audio, caché y logging.

## Inventario de componentes

| Área | Ubicación | Responsabilidad | Reutilización / acoplamiento |
|---|---|---|---|
| Frontend | `AutoSubs-App/src` | UI, estado, edición, integraciones | Comparte documentos, modelos y procesamiento entre standalone, Resolve y Adobe |
| Tauri/Rust | `AutoSubs-App/src-tauri/src` | IPC, ciclo de vida, bridges, logging, CLI | Núcleo común; no es seguro borrar módulos por integración sin mapear comandos y eventos |
| Motor IA | `src-tauri/crates/transcription-engine` | descarga, ASR, VAD, traducción, formateo | Reutilizable y candidato a límite independiente |
| Diarización | `src-tauri/crates/diarize` | ONNX y `knf-rs` nativo | Depende de Clang/CMake/MSVC; se usa desde el motor |
| Resolve | `src-tauri/resources/modules`, `Resolve-Integration` | servidor Lua, API Resolve/Fusion y macro | Contrato de dos lados: wrapper TypeScript + dispatcher Lua |
| Adobe | `Adobe-Extension`, `adobe_bridge.rs` | CEP y WebSocket local | Build Windows la compila siempre mediante `beforeBuildCommand` |
| CLI / standalone | `cli.rs`, ventana Tauri y frontend | ejecución headless o con UI | Comparte prácticamente todo el motor y preprocesamiento |
| Instalador | `tauri.conf.json`, `windows/hooks.nsi` | NSIS, launcher Resolve, CEP y registro | El hook escribe fuera de la app y habilita PlayerDebugMode CSXS 6-14 |

## Interfaces existentes

### Comandos Tauri registrados

`transcribe_audio`, `ensure_models`, `cancel_transcription`, `reformat_subtitles`, gestión de modelos, cinco comandos de logging, `resolve_bridge`, `get_resolve_server_version`, `send_to_adobe`, actualizador, picos de audio y tres comandos de instalación/estado de CLI.

### Protocolo Lua de Resolve

El dispatcher reconoce: `GetTimelineInfo`, `GetTemplates`, `JumpToTime`, `ExportAudio`, `GetExportProgress`, `CancelExport`, `CheckTrackConflicts`, `AddSubtitles`, `GeneratePreview`, `StartPresetEdit`, `CapturePresetSettings`, `CancelPresetEdit`, `GetVersion`, `ReloadServer`, `Exit` y `Ping`.

`getRenderJobStatus()` existe en TypeScript y envía `GetRenderJobStatus`, pero el dispatcher Lua no lo reconoce. Es deuda de contrato; fase 0 no la corrige.

### Límite propuesto, no implementado

El siguiente contrato de Resolve debería separar:

1. `MediaPoolNavigator`: lectura de carpetas, clips, IDs y propiedades sin mutación.
2. `EditPlanValidator`: valida IDs, timeline, frames, pistas, bloqueos, solapes y precondiciones; no escribe.
3. `NonDestructiveWriter`: aplica un plan validado sobre una timeline duplicada o destino explícito, registra cambios y restaura estado.

Cada operación debe devolver resultado tipado, evidencia de precondiciones y clasificación de soporte de la matriz. No se añade ningún handler en esta fase.

## Red, privacidad y licencias

- Código principal: MIT. Los crates internos declaran MIT; el código vendorizado conserva sus licencias.
- Loopback: Resolve en `127.0.0.1:56002` y Adobe en `127.0.0.1:8185`. No se observó escucha remota intencional.
- Modelos: se descargan desde Hugging Face (o `HF_ENDPOINT`) y CDN asociados; sus licencias deben validarse por repositorio, no inferirse de la licencia MIT del código.
- Traducción opcional: envía texto a `https://translate.googleapis.com/translate_a/single` mediante el endpoint no autenticado `client=gtx`. No es procesamiento local y requiere divulgación/consentimiento.
- Alineador MMS: 317 MB, `CC-BY-NC-4.0`, uso comercial prohibido; la UI/CLI ya muestran la restricción, pero debe existir una política de producto.
- Actualizador: consulta GitHub Releases de `tmoroney/auto-subs`; el fork aún no controla ese canal.
- Firma: el empaquetado configura un servidor de timestamp externo.
- Telemetría: no se encontró SDK o endpoint de analítica/telemetría. Logs locales y reportes iniciados por usuario no equivalen a telemetría automática.
- La capability Tauri permite más destinos HTTP que los usados en runtime (`*.tauri.app`, Google Docs y comodines localhost); debe reducirse en una fase de hardening.

## Hallazgos y riesgos priorizados

1. **Build no reproducible desde un checkout limpio**: falta `src-tauri/binaries/ffmpeg-x86_64-pc-windows-msvc.exe`; Cargo falla antes de tests y Tauri no puede empaquetar el sidecar.
2. **Whisper/Vulkan falla en CMake**: con toolchain completa, `cmake --build` termina con código 1. Los logs están dominados por warnings CMP0128/CMP0156 y requieren aislar el error del backend Vulkan.
3. **Instalación incompleta en la guía**: `npm ci` en `AutoSubs-App` no instala `Adobe-Extension`; `build:win` falla en `rimraf` hasta ejecutar un segundo `npm ci`.
4. **Supply chain npm**: auditoría reportó 9 vulnerabilidades (5 altas) en la app y 34 (22 críticas) en Adobe. No se ejecutó `npm audit fix` porque alteraría la línea base.
5. **Contrato desalineado**: wrapper `GetRenderJobStatus` sin handler Lua; las funciones desconocidas responden `{message:"OK"}` en vez de un error de protocolo.
6. **Mutaciones de Resolve**: la implementación desbloquea y vuelve a bloquear pistas, borra clips temporales/obsoletos, añade pistas y cambia páginas/estado. La restauración existe, pero necesita pruebas reales de fallos parciales.
7. **Build Adobe con efecto externo**: intenta crear un symlink en `%APPDATA%\Adobe\CEP\extensions`; si existe como directorio, `readlink` devuelve `EINVAL`, aunque el build continúa.
8. **Instalador invasivo**: habilita PlayerDebugMode en múltiples claves CSXS y copia integraciones; el build Resolve-only futuro debe retirar este comportamiento de Adobe explícitamente.
9. **Privacidad**: traducción remota opcional y descarga de modelos contradicen una lectura estricta de “sin tráfico no local”; la UX debe distinguir inferencia local de servicios/descargas.
10. **Compatibilidad de herramientas**: CMake 3.29 selecciona correctamente VS 2022, pero no VS 2026; fijar versiones y una comprobación previa evitará diagnósticos engañosos.

## Componentes reutilizables para el próximo incremento

- `transcription-engine`, manifiesto único `models.json`, formateo y tipos de transcript.
- Preprocesamiento FFmpeg, caché de modelos, progreso/cancelación y logging.
- `resolve_bridge.rs`, `resolve-api.ts`, servidor Lua y utilidades de frames/timecode.
- Lectura de timeline, detección de conflictos, restauración de estado, Fusion macro y fallback de fuentes.

La simplificación Resolve-only debe conservar estas piezas detrás de límites explícitos y eliminar integraciones solo después de una matriz de dependencias a nivel de comandos, imports, recursos y build.

## Próximo incremento recomendado

Primero hacer reproducible Windows x64: aprovisionar/verificar FFmpeg, fijar CMake + VS 2022 + LLVM + Vulkan, independizar el build Adobe del build Resolve y resolver Whisper/Vulkan. Después ejecutar el smoke test real en un proyecto desechable y, con esa evidencia, comenzar el recorte Resolve-only.
