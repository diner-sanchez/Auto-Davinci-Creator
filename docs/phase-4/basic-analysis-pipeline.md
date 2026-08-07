# Fase 4 — pipeline de análisis básico

- Fecha: 2026-08-07
- Rama: `feature/phase-4-analysis-pipeline`
- Base documental: `1501c6f` (`docs: unify roadmap and define phase 4`)

## Resultado

La selección del explorador se convierte en trabajos locales, persistentes y
reanudables. El crate puro `analysis-engine` define activos, huellas, estados,
resultados, errores y artefactos sin depender de Tauri, React, Resolve o Lua.

El adaptador Tauri:

- vuelve a validar rutas y metadatos locales;
- serializa un único trabajo activo y procesa sus medios secuencialmente;
- normaliza con el FFmpeg empaquetado y reutiliza `transcription-engine`;
- detecta planos, calcula RMS/picos/silencios y crea segmentos semánticos;
- persiste manifiestos en `app_data_dir/analysis/v1/jobs` y artefactos en
  `app_cache_dir/analysis/v1/assets`;
- reanuda trabajos interrumpidos y conserva etapas válidas por huella, versión,
  configuración y dependencias;
- emite únicamente el evento tipado `analysis-job-event`.

La interfaz permite analizar una carpeta, observar estado/progreso y resumen,
cancelar, reanudar, reintentar, eliminar y forzar un reanálisis. Las cadenas
visibles existen en las ocho locales.

## Límites preservados

No se añadieron handlers Lua, conexiones React a localhost ni escrituras en
Media Pool o timelines. Tampoco se añadieron highlights, arquetipos o análisis
multimodal. El smoke test real de Resolve sigue requiriendo autorización y un
proyecto desechable.
