# Evidencia de pruebas — Fase 4

- Fecha: 2026-08-07
- Plataforma: Windows x64

## Resultados

- `npm run test:media-explorer`: correcto; 4 endpoints y 8 locales.
- `npm run test:analysis`: correcto; 6 comandos Tauri, 1 evento y 8 locales.
- `npm run build:web`: correcto; 2687 módulos.
- `cargo test -p analysis-engine`: 9 correctos. Incluye máquina de estados,
  cancelación/reintento, huellas, persistencia atómica, audio sintético,
  segmentación, parser FFmpeg e integración con vídeo sintético generado por el
  FFmpeg empaquetado.
- Suite Cargo en el entorno Windows soportado, filtrando sólo los dos tests
  históricos bloqueados: 83 correctos, 1 ignorado y 2 filtrados.
- Suite Cargo sin filtros: los únicos fallos son
  `transcribe_audio_smoke` y `transcribe_audio_with_vad`, por ausencia de
  `src-tauri/tests/data/test-audio.wav` y `src-tauri/tests/data/jfk.wav`.
- `npm run build:win`: correcto. Instalador unsigned:
  `C:\ct\release\bundle\nsis\AutoSubs_3.8.0_x64-setup.exe`.
  SHA-256: `05df8eaa0d7260381b81d7b35c2b9c00251c61d30ea964a3bb76f07c7efa6902`.

## Warnings conocidos

Persisten los warnings históricos de lifetimes elididos, dos structs JSON no
construidos, CSS generado, tamaño del bundle y `__TAURI_BUNDLE_TYPE`. No se
ocultaron ni se ampliaron en esta fase.

## Prueba no ejecutada

No se ejecutó el smoke test dentro de Resolve porque requiere autorización
explícita, launcher fuera del workspace y un proyecto desechable. La verificación
estática confirma que no se modificó el contrato Lua ni se añadieron escrituras
en Resolve.
