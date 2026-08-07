# ADR-0003: puntuación explicable de highlights

- Estado: aceptada
- Fecha: 2026-08-07

## Contexto

La Fase 4 produce segmentos semánticos, transcripción y señales de audio persistentes. La selección básica debe poder ejecutarse localmente, cambiar de pesos sin repetir ese análisis y explicar por qué se propuso o penalizó cada fragmento. Los arquetipos, el análisis visual avanzado y la escritura en timelines pertenecen a fases posteriores.

## Decisión

Se crea `highlight-engine`, un crate Rust determinista que depende de los contratos de `analysis-engine` y no depende de Tauri, React ni Lua. Puntúa cada segmento con componentes normalizados de texto, audio y calidad técnica, resta penalizaciones configurables, elimina duplicados semánticos o temporales y devuelve códigos estables de motivos y penalizaciones.

Los candidatos se guardan dentro del trabajo de análisis y como artefacto cacheado por activo. Su identificador deriva de la huella del activo, rango y texto; por ello una nueva ponderación conserva las decisiones manuales para el mismo fragmento. La UI localiza los códigos y permite aprobar, rechazar o devolver un candidato a pendiente.

La etapa `HIGHLIGHT_SCORING` se ejecuta después de `SEMANTIC_SEGMENTATION`. Cambiar pesos invoca únicamente esta etapa. No se añade ningún handler Lua ni se escribe en Resolve.

## Consecuencias

- La selección es reproducible, auditable y funciona sin un servicio comercial.
- Los pesos pueden cambiarse sin transcribir ni analizar de nuevo los medios.
- La heurística básica no afirma disponer de puntuación visual ni compatibilidad con arquetipos.
- Modelos locales futuros pueden implementar otro proveedor manteniendo el mismo contrato serializable.
