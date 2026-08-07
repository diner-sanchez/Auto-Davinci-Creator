# Evidencia de pruebas — Fase 5

Fecha: 2026-08-07

- `cargo test -p analysis-engine -p highlight-engine`: 13 aprobadas.
- Suite Cargo del workspace en el entorno Windows soportado: 86 aprobadas, 1 ignorada y 2 tests históricos filtrados; después de la deduplicación global, los paquetes afectados se recompilaron con 14 pruebas aprobadas y los mismos 2 tests históricos filtrados.
- `npm run test:analysis`: 10 comandos, un evento y 8 locales validados.
- `npm run test:media-explorer`: 4 endpoints y 8 locales validados.
- `npm run build:web`: compilación TypeScript y Vite correcta; conserva advertencias históricas de CSS y tamaño de chunk.
- `npm run build:win`: correcto. Instalador `C:\ct\release\bundle\nsis\AutoSubs_3.8.0_x64-setup.exe`, SHA-256 `c4dccdceeb8bc24061d7ce5d2bc56da7d193621f52e9e5e75c4826c48716f6ce`.

Los dos tests históricos que requieren `src-tauri/tests/data/test-audio.wav` y `jfk.wav` continúan documentados como bloqueados; no se deshabilitan ni se sustituyen con grabaciones inventadas.

No se ejecutó un smoke test real de Resolve porque requiere autorización explícita y un proyecto desechable. Esta fase no modifica Resolve.

## Extensión de continuidad de revisión

El historial persistente, la restauración del workspace y la revisión masiva se comprobaron nuevamente el 2026-08-07:

- `cargo test -p analysis-engine -p highlight-engine`: 15 aprobadas, incluidas migración de trabajos anteriores, verificación de escritura y aislamiento de JSON corruptos.
- `npm run test:analysis`: 10 comandos, un evento y 8 locales validados.
- `npm run test:media-explorer`: 4 endpoints y 8 locales validados.
- `npm run build:web`: correcto; conserva las advertencias históricas de CSS y tamaño de chunk.
- `cargo test --release --no-default-features analysis_jobs::tests`: 5 aprobadas, incluida la limpieza exclusiva de borradores terminales no guardados.
- `cargo check --no-default-features`: correcto con un target CPU limpio.
- `npm run build:win`: correcto después de regenerar la caché temporal de `whisper-rs-sys`. Instalador `C:\ct\release\bundle\nsis\AutoSubs_3.8.0_x64-setup.exe`, 69 410 686 bytes, SHA-256 `d9c239e60145a76e86f3b57f6556e9b3d23fc9eb8e2f12d40ec01dcf7f66cdb6`.
