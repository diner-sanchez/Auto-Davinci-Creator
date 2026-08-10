# ADR-0002: separar el motor de análisis de las integraciones de host

- Estado: aceptado
- Fecha: 2026-08-07

## Contexto

La aplicación es exclusivamente Windows x64 + DaVinci Resolve. React descubre
medios mediante el puente Tauri existente; Rust es el único cliente del servidor
Lua en `127.0.0.1:56002`. Transcripción y diarización ya viven en crates locales,
pero faltaba un límite puro para coordinar trabajos persistentes, caché y las
etapas de análisis sin acoplarlas al runtime de Tauri ni al contrato de Resolve.

## Decisión

Se crea `analysis-engine` como crate independiente con entradas serializables,
progreso/cancelación, huellas, persistencia y resultados tipados. El motor no
conoce Tauri, React, Resolve, Lua ni rutas de UI. El adaptador Tauri vuelve a
validar archivos locales, resuelve directorios de datos/caché, ejecuta el FFmpeg
empaquetado, reutiliza `transcription-engine` y emite códigos estables que la UI
traduce.

El contrato distinguirá explícitamente:

- análisis completamente local;
- descarga de modelos mediante el flujo informado ya existente;
- análisis local persistente, reanudable e invalidado por huella y versión;
- selección editorial y planes de edición como fases posteriores separadas;
- cualquier escritura futura en Resolve como operación explícita, validada y no
  destructiva, fuera de este motor.

## Consecuencias

Permite probar contratos, huellas, audio, segmentación y persistencia sin abrir
Resolve. Tauri conserva la responsabilidad de sidecars y eventos. Esta decisión
no amplía los handlers Lua y la Fase 4 no modifica Media Pool ni timelines.
