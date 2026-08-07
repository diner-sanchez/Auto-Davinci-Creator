# Fase 5 — selección básica de highlights

## Alcance

Convertir los segmentos semánticos de Fase 4 en candidatos explicables y revisables. Esta fase no define arquetipos, no construye secuencias y no modifica Resolve.

## Contrato implementado

- Crate independiente `highlight-engine`.
- Etapa persistente `HIGHLIGHT_SCORING` entre segmentación y revisión.
- Pesos configurables de texto, audio, calidad y penalizaciones.
- Identificadores deterministas y decisiones `pending`, `approved` o `rejected`.
- Deduplicación por similitud textual y solape temporal.
- Reordenamiento por pesos sin repetir Fase 4.
- Códigos de explicación localizados en ocho idiomas.

## Aceptación

- [x] Generar candidatos desde segmentos existentes.
- [x] Puntuar texto, audio y calidad técnica por separado.
- [x] Mostrar puntuación total, explicación, penalizaciones, origen y rango.
- [x] Eliminar candidatos duplicados conservando el mejor.
- [x] Aprobar, rechazar y restablecer una decisión persistente.
- [x] Cambiar pesos y recalcular sin repetir transcripción.
- [x] Mantener frontend → Tauri IPC → Rust y no ampliar Lua.
- [x] Mantener las ocho locales con la misma forma.

## Fuera de alcance

- Señales visuales avanzadas (Fase 8).
- Compatibilidad con arquetipos y roles narrativos (Fase 6).
- Orden de secuencia y duración objetivo (Fase 6).
- Reproducción o salto al timecode mediante nuevos handlers Resolve.
- Escritura o alteración de timelines (Fase 7).
