# Evidencia de compilación y pruebas de fase 0

Fecha: 2026-08-06. Código funcional sin modificaciones. Las duraciones son tiempos de pared observados por el ejecutor.

| Comando | Directorio | Duración | Resultado | Evidencia / artefacto |
|---|---|---:|---|---|
| `npm ci` | `AutoSubs-App` | 19.6 s | Éxito | 534 paquetes; 9 vulnerabilidades (1 baja, 3 moderadas, 5 altas) |
| `npm run build:web` | `AutoSubs-App` | 21.3 s | Éxito | `dist/`; JS principal 1,503.20 kB (414.92 kB gzip) |
| `cargo test --workspace --no-default-features --features windows` | `AutoSubs-App/src-tauri` | 111.6 s | Fallo | Primer intento: faltaba `libclang.dll` |
| mismo Cargo + LLVM | igual | 30.0 s | Fallo | `stdint.h` no encontrado; faltaba entorno MSVC C++ |
| mismo Cargo + VS Community | igual | 14.0 s | Fallo | La instancia Community no tenía VCTools |
| mismo Cargo + VS 2026 | igual | 12.9 s | Fallo | CMake 3.29 no conoce generador VS 18; faltaba Vulkan SDK |
| mismo Cargo + VS 2022 + LLVM + Vulkan | igual | 24.3 s | Fallo | Falta sidecar FFmpeg; `cmake --build` de Whisper/Vulkan falla |
| `npm run build:win` | `AutoSubs-App` | 3.2 s | Fallo | Rust no estaba aún en `PATH` de la sesión |
| `npm run build:win` + entorno nativo | igual | 5.3 s | Fallo | Dependencias de `Adobe-Extension` no instaladas (`rimraf`) |
| `npm ci` | `Adobe-Extension` | 11.0 s | Éxito | 557 paquetes; 34 vulnerabilidades (2 bajas, 10 altas, 22 críticas) |
| `npm run build:win` + entorno completo | `AutoSubs-App` | 165.7 s | Fallo | Adobe y web se construyen; warning de symlink CEP; Whisper/Vulkan falla en CMake; no hay NSIS |
| `npm run setup-resolve` | `AutoSubs-App` | 1.4 s | Éxito | Generó `AutoSubs (Dev).lua` y actualizador de plantilla en `%APPDATA%` |
| `Test-NetConnection 127.0.0.1 -Port 56002` | workspace | 11.1 s | Puente inactivo | Resolve no estaba ejecutándose; `TcpTestSucceeded=False` |

## Warnings de `build:web`

- Clase Tailwind ambigua `ease-[cubic-bezier(...)]`.
- CSS minificado contiene `-: .TZ;` y es señalado como sintaxis inválida.
- `resolve-api.ts` se importa estática y dinámicamente, por lo que no se separa en otro chunk.
- Bundle superior a 500 kB.

## Estado del smoke test de Resolve

Launcher: generado y verificado en la carpeta Utility del perfil.

Smoke test interactivo: **pendiente de prueba real**. No había una instancia de Resolve abierta ni un proyecto confirmado como desechable, por lo que no se abrió la GUI ni se descargó ningún modelo.

Guion de aceptación para ejecución humana:

1. Crear un proyecto y timeline desechables sin medios de producción; guardar una copia inicial.
2. Abrir `Workspace -> Scripts -> AutoSubs (Dev)` y confirmar que solo escucha `127.0.0.1:56002`.
3. Leer proyecto/timeline y registrar IDs, FPS, pistas, locks, página, carpeta, timeline y playhead iniciales.
4. Exportar audio y confirmar progreso/cancelación sin jobs residuales.
5. Antes de descargar, mostrar Whisper `tiny` (80 MB) y validar la licencia del repositorio `ggerganov/whisper.cpp`; no habilitar MMS.
6. Transcribir localmente un clip corto y comprobar ausencia de llamadas de traducción/actualizador durante la prueba.
7. Insertar subtítulos heredados en una pista vacía; verificar frames, fuentes y conflictos.
8. Forzar un fallo controlado y comprobar restauración de locks, página, carpeta, timeline y playhead.
9. Comparar el proyecto con la copia inicial y confirmar que no se tocó material externo ni de producción.

No se considera superada la fase interactiva hasta adjuntar capturas/logs, IDs de proyecto/timeline y un inventario de cambios antes/después.

## Seguimiento

Los bloqueos de toolchain, longitud de rutas, FFmpeg y NSIS fueron resueltos en la [línea base reproducible de Windows](../phase-1/windows-build-baseline.md). El smoke test interactivo de Resolve continúa pendiente y no forma parte del incremento de build.
