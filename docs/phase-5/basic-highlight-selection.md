# Selección básica de highlights

La Fase 5 añade un scorer local, determinista y explicable sobre los artefactos de Fase 4. Cada segmento elegible obtiene valores entre 0 y 1 para texto, audio, calidad y confianza. El total combina los pesos configurables y resta las penalizaciones detectadas.

Las señales textuales básicas cubren integridad de la idea, longitud útil, confianza de palabras, datos concretos y llamadas a la acción. Las señales de audio usan audibilidad, energía, dinámica, silencio y clipping. La calidad combina confianza, duración y ausencia de saturación. Todo resultado incluye códigos estables; únicamente React los convierte en texto visible.

La deduplicación conserva el candidato de mayor puntuación cuando dos transcripciones superan el umbral Jaccard o cuando rangos del mismo activo se solapan en al menos un 80 %. El ID estable permite conservar la decisión del editor al cambiar los pesos.

## IPC

- `rescore_analysis_job(jobId, config) -> AnalysisJob`
- `review_highlight_candidate(jobId, candidateId, status) -> AnalysisJob`
- `review_all_highlight_candidates(jobId, status) -> AnalysisJob`
- `save_analysis_job(jobId) -> AnalysisJob`

Los seis comandos de trabajos de Fase 4 permanecen sin cambios. Todos los avances siguen usando el único evento `analysis-job-event`. La revisión masiva actualiza todos los candidatos del trabajo y persiste los artefactos de cada activo igual que la revisión individual.

## Continuidad de la revisión

El explorador muestra los trabajos ordenados por fecha y distingue estados `En proceso`, `Borrador` y `Guardado`. Restaura con prioridad el trabajo activo, la última selección válida o el análisis guardado más reciente. Mientras un análisis está en curso no permite cambiar de entrada del historial. El workspace abierto y el trabajo seleccionado se guardan en las preferencias locales.

Cada trabajo se escribe primero como borrador para poder reanudar interrupciones. Al quedar listo, `Guardar análisis` realiza una escritura atómica, vuelve a leer el JSON y solo confirma éxito si coincide con el estado esperado. Los borradores terminales no guardados se eliminan al siguiente inicio; los trabajos activos se conservan y reanudan. Los JSON creados antes de esta distinción se migran como guardados para evitar pérdida de datos.

Las acciones `Aprobar todo`, `Rechazar todo` y `Restablecer todo` piden confirmación únicamente cuando sobrescribirían decisiones manuales incompatibles.

Eliminar un análisis, guardado o borrador, siempre requiere confirmación. La eliminación retira el trabajo del historial, pero conserva los artefactos de caché reutilizables por futuros análisis.

## Persistencia

Los trabajos se almacenan en AppData bajo `analysis/v1/jobs`; una reinstalación normal los conserva. El desinstalador solo los elimina cuando el usuario marca explícitamente la opción de borrar datos de la aplicación. Los candidatos forman parte del JSON versionado del trabajo y se copian a `analysis/v1/assets/<fingerprint>/highlights.json` con la escritura atómica de `AnalysisStore`. Aprobar o rechazar actualiza ambos lugares. Recalcular solo lee los artefactos ya terminados y no ejecuta FFmpeg ni transcripción.

## Límite de integración Resolve

La fase no añade endpoints a `autosubs_core.lua`, no llama a `127.0.0.1:56002` desde React y no escribe en Media Pool, timelines o marcadores. La selección de carpeta y timeline continúa usando el puente Resolve existente.
