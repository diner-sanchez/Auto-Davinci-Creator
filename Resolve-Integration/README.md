# Integración de AutoSubs con DaVinci Resolve

Esta referencia describe la única integración soportada: DaVinci Resolve en Windows x64. La lógica editorial y de análisis no llama a Resolve directamente.

## Arquitectura

```text
React
  -> Tauri IPC
  -> Rust
       -> crates locales de análisis
       -> resolve_bridge.rs
            -> HTTP POST 127.0.0.1:56002
            -> autosubs_core.lua dentro de Resolve
            -> API de Resolve/Fusion
```

- React invoca comandos Tauri y nunca abre conexiones al servidor Lua.
- `resolve_bridge.rs` adapta peticiones y errores entre IPC y HTTP loopback.
- `autosubs_core.lua` es el servidor que se ejecuta dentro de Resolve.
- `autosubs-macro.setting` es la plantilla Fusion para captions animados.
- Los arquetipos y planes de Fase 6 son datos locales. La Fase 7 solo escribe después de un preflight Rust confirmado.

El puente Rust evita el bloqueo que produce el stream de respuesta de `@tauri-apps/plugin-http` frente a las respuestas `Connection: close` de Resolve.

## Flujo y contrato de errores

```text
invoke('resolve_bridge', { payload, timeoutSecs })
  -> resolve_bridge.rs
  -> POST http://127.0.0.1:56002/
  -> autosubs_core.lua
  -> respuesta JSON
```

En caso de fallo, Lua devuelve una forma equivalente a:

```json
{ "error": "Mensaje breve", "detail": "Detalle técnico", "func": "Función" }
```

`throwIfError` en `src/api/resolve-api.ts` la convierte en `ResolveApiError`. Las funciones expuestas deben conservar sincronizados el wrapper TypeScript, el comando Rust cuando corresponda y el dispatcher de `autosubs_core.lua`.

La publicación editorial usa una forma más estricta:

```json
{ "error": true, "code": "timeline_append_failed", "detail": "...", "rolledBack": true }
```

`CreateSequenceTimeline` resuelve todos los IDs antes de mutar, crea o duplica una timeline, inserta cada rango, comprueba con `GetSourceStartFrame`/`GetSourceEndFrame`, verifica el marcador y elimina la timeline completa si cualquier paso falla. Una copia nunca altera el timeline de origen; el modo duplicado escribe a partir de su final para evitar colisiones.

## Desarrollo

Desde `AutoSubs-App`:

```powershell
npm ci
npm run dev:win
```

El comando `npm run setup-resolve` genera `AutoSubs (Dev).lua` en el perfil de Resolve del usuario. Escribe fuera del repositorio: ejecútelo únicamente con autorización explícita y usando un proyecto desechable. Para recoger cambios Lua, vuelva a lanzar **Workspace -> Scripts -> AutoSubs (Dev)**.

Archivos principales:

| Archivo | Responsabilidad |
|---|---|
| `src-tauri/src/resolve_bridge.rs` | Cliente HTTP y límite Tauri |
| `src-tauri/resources/modules/autosubs_core.lua` | Servidor y operaciones Resolve |
| `src/api/resolve-api.ts` | API tipada del frontend |
| `src-tauri/resources/modules/font_fallback.lua` | Fallback tipográfico |
| `src-tauri/resources/modules/libavutil.lua` | Utilidades de audio |
| `src-tauri/resources/autosubs-macro.setting` | Plantilla Fusion |
| `scripts/resolve-phase-7-smoke.lua` | Smoke real y autolimpiable de escritura |

## Diagnóstico

- Servidor sin respuesta: confirme que Resolve está abierto, que se lanzó el script de desarrollo y que el puerto 56002 está libre.
- Macro ausente: compruebe el recurso empaquetado y la importación del bin de captions.
- Animación incorrecta: revise `KeyStretcherMod`, la duración y las conexiones del Flow.
- Lua: `print()` aparece en la consola de Resolve.
- HTTP: los logs relevantes están en el backend Rust, no en React.

## Lua y API de Resolve

Los launchers de producción y desarrollo solo configuran rutas y llaman a `AutoSubs:Init()`. No coloque lógica de producto en ellos. El instalador NSIS genera el launcher de producción con la ruta seleccionada; `setup-resolve` hace lo mismo para el launcher de desarrollo.

Conserve el contrato existente de `autosubs_core.lua`. Antes de ampliar una operación, contraste la documentación de Resolve instalada y los patrones que ya funcionan en el módulo. No añada una API recordada de otra versión ni una llamada directa desde React.

## Macro Fusion

`autosubs-macro.setting` implementa captions animados con Text+, `StyledTextFollower`, `KeyStretcherMod`, `BezierSpline` y `XYPath`. Su `CustomData` contiene:

- `Animations`: pares `ApplyX`/`ResetX`;
- `AnimationRegistry`: descriptores ordenados;
- `SetAnimations`: reseteo y composición de capas;
- `InputKeys`: controles persistidos en presets.

Para añadir una animación, incorpore las funciones, el descriptor, la clave persistida y el `UserControl` correspondiente. La arquitectura detallada está en `docs/animation-system.md`.

Cuando cambie la macro, el mantenedor debe regenerar `caption-bin.drb` desde Resolve antes de una release. El clip se llama exactamente **AutoSubs Caption**, nombre consumido por `autosubs_core.lua`; el bin binario no se incluye en una contribución ordinaria.

## Rutas Windows

- Aplicación: `%LOCALAPPDATA%\AutoSubs\AutoSubs.exe`
- Recursos: `%LOCALAPPDATA%\AutoSubs\resources`
- Scripts de Resolve: `%APPDATA%\Blackmagic Design\DaVinci Resolve\Support\Fusion\Scripts\Utility\`

Blackmagic mantiene la referencia general bajo la instalación local de Resolve. Para comportamiento efectivo de esta aplicación, `autosubs_core.lua` y sus pruebas de contrato son la fuente de verdad.
