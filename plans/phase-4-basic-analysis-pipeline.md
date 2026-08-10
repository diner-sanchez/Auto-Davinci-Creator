# Fase 4 — pipeline de análisis básico

- Fecha del plan: 2026-08-07
- Rama de partida: `refactor/phase-2-resolve-only`
- Base: `7f76e37` (`feat: add Media Pool and timeline explorer`)
- Estado: implementado; smoke test real de Resolve pendiente de autorización

## 1. Resultado esperado

Convertir una selección válida del explorador de Media Pool en trabajos locales,
persistentes y reanudables que produzcan, por cada medio elegible:

- identidad y huella estable del archivo;
- audio normalizado y metadatos de preprocesamiento;
- transcripción vinculada al medio original;
- límites básicos de planos;
- señales básicas de audio;
- segmentos semánticos deterministas;
- estado, progreso, errores y resultados persistidos por etapa.

Esta fase no seleccionará highlights, no aplicará arquetipos y no escribirá en
timelines. Su salida será el contrato de entrada de la siguiente fase.

## 2. Decisiones de alcance

1. El análisis será local y no añadirá llamadas HTTP desde React al servidor
   Lua. React invocará comandos Tauri y Rust coordinará los crates locales.
2. Los cuatro handlers Resolve incorporados en la fase anterior serán
   suficientes para descubrir y validar la selección. No se ampliará el
   contrato Lua salvo que una prueba real demuestre una carencia concreta.
3. Se reutilizarán `transcription-engine`, la normalización FFmpeg, los eventos
   de progreso y la cancelación existentes mediante adaptadores; no se
   duplicará el motor de transcripción.
4. La primera versión ejecutará un trabajo activo a la vez. El contrato podrá
   representar varios trabajos, pero no se añadirá concurrencia sin mediciones.
5. Detección de planos, análisis de audio y segmentación comenzarán con métodos
   deterministas y probables en CPU. Los modelos visuales y multimodales
   pertenecen a la Fase 8.
6. La caché tendrá versión de esquema y escrituras atómicas. Un resultado sólo
   se reutilizará cuando coincidan huella, configuración y versión del
   analizador.

## 3. Contratos principales

Crear un crate local independiente del runtime de Tauri, provisionalmente
`src-tauri/crates/analysis-engine`, con tipos serializables equivalentes a:

- `MediaAssetSnapshot`: ID de Resolve, ruta, carpeta, propiedades y estado
  online;
- `AssetFingerprint`: ruta canónica, tamaño, modificación, duración y hash
  parcial versionado;
- `AnalysisConfig`: opciones de preprocesamiento, ASR, planos, audio y
  segmentación;
- `AnalysisJob` y `AssetAnalysis`: identidad, estado actual, intentos,
  timestamps y progreso;
- `AnalysisStage`: estados canónicos desde `DISCOVERED` hasta `CANCELLED`;
- `StageRecord<T>`: versión, entrada, salida, duración, advertencias y error;
- `TranscriptResult`, `ShotBoundary`, `AudioFeatures` y `SemanticSegment`;
- `AnalysisEvent`: transición, progreso, advertencia, fallo y finalización.

El crate no conocerá `AppHandle`, comandos Tauri, Resolve, rutas de UI ni
traducciones. Recibirá entradas resueltas y callbacks o tokens abstractos de
progreso y cancelación.

## 4. Plan de implementación

### Paso 1 — cerrar el contrato arquitectónico

- Actualizar el contexto de `docs/adr/0002-analysis-engine-boundary.md` para
  eliminar referencias a CLI y Adobe ya retiradas, y aceptar o sustituir la
  decisión antes de mover código.
- Registrar que el smoke test real del explorador continúa pendiente y requiere
  autorización, launcher externo y un proyecto desechable.

**Salida:** documentación coherente con HEAD y decisión vigente sobre el límite
del motor.

### Paso 2 — caracterización y contrato puro

- Añadir pruebas de caracterización sobre las opciones, resultados, progreso y
  cancelación actuales de `transcription-engine`.
- Crear el crate `analysis-engine` y sus tipos serializables.
- Implementar y probar transiciones legales de la máquina de estados.
- Definir errores recuperables, definitivos y de cancelación.
- Definir el adaptador de transcripción sin cambiar todavía el flujo visible.

**Salida:** contrato compilable y probado, sin UI ni cambios Lua.

### Paso 3 — huellas, manifiestos y reanudación

- Convertir los elementos validados del explorador en `MediaAssetSnapshot`.
- Rechazar medios offline, sin ruta local o de tipo no compatible con razones
  tipadas.
- Implementar huellas con ruta, tamaño, modificación, duración y hash parcial.
- Persistir un manifiesto por trabajo y resultados por etapa en el directorio
  de datos/caché de la aplicación.
- Implementar invalidación por versión, configuración o cambio de archivo.
- Añadir recuperación tras cierre, reintento desde la última etapa válida y
  limpieza explícita de resultados obsoletos.

**Salida:** trabajos idempotentes y reanudables sin ejecutar aún todo el
pipeline.

### Paso 4 — orquestador Tauri

- Exponer comandos Rust para crear, consultar, listar, cancelar, reintentar y
  descartar trabajos de análisis.
- Emitir eventos tipados con `jobId`, `assetId`, etapa, porcentaje y mensaje
  estable; la traducción del mensaje corresponderá al frontend.
- Serializar la ejecución inicialmente a un trabajo activo.
- Garantizar que cancelar no elimine resultados válidos de etapas terminadas.
- Añadir logs correlacionados por trabajo y activo.

**Salida:** ciclo de vida completo controlable por IPC, sin comunicación directa
React-Lua.

### Paso 5 — preprocesamiento y transcripción

- Reutilizar la normalización y extracción de audio existentes.
- Adaptar `transcription-engine` al contrato puro conservando texto, palabras,
  tiempos, idioma, hablante y confianza cuando el motor la proporcione.
- Relacionar cada segmento y palabra con el ID y el rango temporal del medio.
- Persistir resultados parciales y comprobar cancelación entre operaciones
  costosas.
- Evitar descargas implícitas: conservar el flujo existente de selección y
  preparación informada de modelos.

**Salida:** medios seleccionados transcritos y recuperables desde caché.

### Paso 6 — planos y señales básicas de audio

- Implementar una detección de cortes determinista basada en FFmpeg o en una
  biblioteca local ya compatible con el build Windows; documentar umbral y
  precisión temporal.
- Calcular como mínimo energía/RMS por ventana, picos, silencios y cambios
  relevantes de energía sobre el audio normalizado.
- Normalizar todos los tiempos a segundos y conservar la información necesaria
  para convertir después a frames con el frame rate del medio/timeline.
- Persistir ambos resultados independientemente para permitir reintentos.

**Salida:** límites de plano y señales de audio disponibles sin GPU.

### Paso 7 — segmentación semántica determinista

- Combinar puntuación, pausas, cambios de hablante, límites de plano y cambios
  de energía.
- Aplicar duración mínima/máxima y márgenes configurables.
- Evitar solapes, palabras partidas y segmentos sin contenido útil.
- Conservar evidencia de cada frontera para que las decisiones sean trazables.
- No incorporar todavía puntuación editorial ni razonamiento generativo.

**Salida:** `SemanticSegment[]` estable, explicable y apto para generar
candidatos de highlights en la fase siguiente.

### Paso 8 — interfaz de trabajos

- Añadir al explorador la acción de analizar una selección válida.
- Mostrar cola, etapa actual, progreso por activo, advertencias y errores.
- Permitir cancelar, reintentar, reanudar y forzar reanálisis.
- Mostrar un resumen de transcripción, planos, audio y segmentos, sin presentar
  todavía esos segmentos como highlights.
- Añadir toda cadena visible a las ocho locales y mantener paridad automática.

**Salida:** flujo completo operable desde la aplicación.

## 5. Estrategia de pruebas

### Unitarias

- transiciones legales e ilegales de estado;
- estabilidad e invalidación de huellas;
- serialización y migración de manifiestos;
- reanudación, cancelación e idempotencia;
- cálculo de señales sobre datos sintéticos generados en memoria;
- segmentación con puntuación, pausas, hablantes, planos y límites de duración.

### Integración local

- selección del explorador a snapshot de análisis;
- adaptador real de `transcription-engine` con fixtures cuya procedencia y
  licencia estén documentadas;
- FFmpeg sobre un medio de prueba pequeño y redistribuible;
- cierre simulado entre etapas y reanudación sin repetir resultados válidos;
- contrato IPC y paridad de las ocho traducciones.

### Verificación de entrega

Ejecutar desde `AutoSubs-App`:

```powershell
npm run test:media-explorer
npm run build:web
# Cargo dentro del entorno de scripts/windows-build-common.ps1
cargo test --workspace --no-default-features --features windows
npm run build:win
```

También se comprobarán formato Rust, `git diff --check`, recursos explícitos de
Tauri y ausencia de acceso frontend directo a `127.0.0.1:56002`.

### Smoke test real de Resolve

Será una puerta separada y explícitamente autorizada. Debe usar un proyecto
desechable y comprobar como mínimo:

1. lectura de la carpeta y timeline seleccionados;
2. resolución de rutas reales y exclusión de medios offline;
3. análisis de un clip corto;
4. cancelación y reanudación;
5. segundo análisis servido desde caché;
6. ausencia de cambios en Media Pool y timelines.

## 6. Criterios de aceptación

- Una selección válida crea trabajos persistentes para todos los medios
  elegibles.
- Cada etapa es idempotente, cancelable entre operaciones y reintentable.
- Reiniciar la aplicación no obliga a repetir etapas ya terminadas.
- Cambiar el archivo, la configuración o la versión invalida sólo los resultados
  afectados.
- La salida conserva relación inequívoca con el medio y sus tiempos originales.
- El frontend recibe estado y progreso únicamente mediante Tauri IPC.
- No se añaden escrituras ni operaciones destructivas en Resolve.
- El pipeline básico funciona en CPU y no requiere servicios comerciales.
- Código, pruebas, documentación, comandos, resultados y límites quedan
  registrados en la evidencia de la fase.

## 7. Fuera de alcance

- ranking, deduplicación editorial y revisión de highlights;
- LLM local, modelos visuales o análisis multimodal;
- arquetipos políticos y planificación narrativa;
- creación, duplicación o modificación de timelines;
- marcadores y rollback en Resolve;
- galería comunitaria de presets y forced aligner como iniciativas separadas;
- resolución general de warnings históricos o actualización masiva de
  dependencias.

## 8. Orden de commits recomendado

1. `docs: define phase 4 analysis pipeline`
2. `test: characterize analysis engine boundary`
3. `feat: add serializable analysis contracts`
4. `feat: persist resumable analysis jobs`
5. `feat: orchestrate analysis jobs through Tauri`
6. `feat: adapt preprocessing and transcription pipeline`
7. `feat: add basic shot and audio analysis`
8. `feat: add deterministic semantic segmentation`
9. `feat: add analysis job review UI`
10. `docs: record phase 4 verification evidence`

Crear una rama nueva desde `7f76e37` cuando comience la implementación, por
ejemplo `feature/phase-4-analysis-pipeline`. No hacer push, PR ni instalaciones
fuera del workspace sin solicitud explícita.
