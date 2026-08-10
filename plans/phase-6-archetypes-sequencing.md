 # Fase 6: arquetipos, secuenciación y evaluación de VibeVoice-ASR

  ## Resumen

  - Continuar con la Fase 6 sobre la beta 3.8.1, preservando las correcciones pendientes del árbol
  actual.
  - Implementar los ocho arquetipos políticos y un planificador local, determinista, explicable y
  limitado inicialmente a contenido hablado en español.
  - No integrar el TTS ni la clonación de voz de VibeVoice: quedan fuera del objetivo editorial.
  - Evaluar VibeVoice-ASR como futuro proveedor opcional. El modelo ofrece transcripción larga con
  hablante, tiempos, texto y contexto/hotwords, pero la versión principal tiene 9B parámetros; se
  probará el runtime oficial BitNet C++ de aproximadamente 1,58 GB, más adecuado para este equipo.
  [VibeVoice-ASR](https://huggingface.co/microsoft/VibeVoice-ASR), [VibeASR.cpp](https://github.com/
  microsoft/VibeASR.cpp)
  - VibeVoice no se añadirá al instalador ni a `models.json` hasta superar el benchmark.

  ## Cambios de implementación

  ### Arquetipos y persistencia

  - Crear un crate local `archetype-engine`, independiente de React, Tauri, Lua y Resolve.
  - Definir un esquema JSON versionado para `ArchetypeDefinition`, slots, roles narrativos,
  duraciones, pesos, señales requeridas, transiciones y límites de cortes.
  - Incorporar ocho definiciones integradas:

  | Arquetipo | Duración inicial | Formato inicial |
  |---|---:|---|
  | Invitación o convocatoria | 45 s | 16:9 |
  | Lanzamiento regional o mitin | 90 s | 16:9 |
  | Caravana o recorrido | 60 s | 16:9 |
  | Video de propuesta | 60 s | 16:9 |
  | Testimonio o respaldo | 60 s | 16:9 |
  | Logro o gestión | 60 s | 16:9 |
  | Posición o respuesta | 60 s | 16:9 |
  | Reel corto | 30 s | 9:16 |

  - Aplicar tolerancia predeterminada del 20 % y permitir 16:9, 9:16 y 1:1 en todos los arquetipos.
  - Mantener los integrados como solo lectura; para modificarlos, el usuario debe duplicarlos.
  - Guardar arquetipos del usuario en `analysis/v1/archetypes`, con importación, exportación,
  actualización y eliminación validadas.
  - Ampliar `AnalysisJob` con selección de arquetipo y `SequencePlan` opcionales usando valores
  predeterminados para abrir trabajos antiguos sin migración destructiva.

  ### Clasificación y planificador

  - Clasificar candidatos mediante reglas españolas explicables para problema, propuesta, evidencia,
  compromiso, beneficio, invitación, llamada a la acción, contexto, posición, impacto, hook y cierre.
  - Rechazar la generación automática cuando el idioma detectado no sea español, mostrando
  `sequence_language_unsupported`.
  - Excluir candidatos rechazados; priorizar los aprobados y usar pendientes para completar slots.
  - Preservar elementos bloqueados por el editor durante una regeneración.
  - Usar una búsqueda determinista acotada para asignar candidatos a slots, ponderando score
  existente, compatibilidad narrativa, duración, diversidad de archivos y ausencia de repetición. Los
  empates se resuelven por ID estable.
  - No inventar señales visuales: ubicación, público, llegada, desplazamiento y reacciones quedan
  como slots opcionales con advertencia `visual_signal_pending` hasta la Fase 8.
  - Producir planes incompletos con advertencias cuando falte material para un slot obligatorio;
  nunca rellenarlo con un fragmento incompatible.
  - Persistir cada elemento con candidato, activo, rango, rol, score, motivos, orden, estado manual y
  bloqueo.
  - No cambiar Lua ni escribir en timelines; la aplicación a Resolve sigue reservada para la Fase 7.

  ### UI e IPC

  - Añadir comandos para listar, guardar, duplicar, importar, exportar y eliminar arquetipos; generar
  y actualizar planes de secuencia.
  - Extender la revisión con selector de arquetipo, duración, formato, editor JSON asistido,
  generación de secuencia, reordenamiento, bloqueo, cambio de rol, eliminación y sustitución por la
  mejor alternativa no utilizada.
  - Validar nuevamente en Rust cualquier plan enviado por React.
  - Mantener todas las cadenas visibles sincronizadas en las ocho locales, aunque la clasificación
  narrativa sea solo española.

  ## Evaluación de VibeVoice

  - Documentar que el fork comunitario mezcla TTS y un ASR reciente, usa Python/PyTorch y
  dependencias pesadas fijadas, por lo que no debe copiarse directamente al producto. [Repositorio
  comunitario](https://github.com/vibevoice-community/VibeVoice), [dependencias](https://
  raw.githubusercontent.com/vibevoice-community/VibeVoice/main/pyproject.toml)
  - Construir el runtime oficial `VibeASR.cpp` en un área de evaluación no empaquetada y descargar
  pesos BitNet con versión y SHA-256 registrados.
  - Crear un corpus reproducible de unos diez minutos usando una muestra pequeña de Common Voice
  español CC0, alternando tres hablantes sin intentar identificarlos. [Mozilla Common Voice](https://
  commonvoice.mozilla.org/en/datasets)
  - Comparar contra Whisper Base más la diarización actual:
    - WER normalizado.
    - Error de atribución de hablante.
    - Error medio de timestamps.
    - RTF, RAM máxima, tamaño en disco y tiempo de carga.
    - Robustez del JSON `Who/When/What`.
    - Efecto de contexto/hotwords en nombres políticos y geográficos.
  - Considerarlo apto para una integración posterior solo si:
    - procesa todo el corpus sin cierres ni salidas inválidas;
    - mejora al menos un 10 % relativo el WER frente a Whisper Base;
    - no empeora la atribución de hablantes en más de 5 puntos;
  - Si supera los límites, preparar una ADR para un proveedor opcional; si falla, registrar el
  rechazo. En ambos casos se eliminan los artefactos temporales salvo pesos que el usuario decida
  conservar.

  ## Documentación y archivos obsoletos

  - Actualizar `README.md` para reflejar exploración de Media Pool, pipeline reanudable, highlights y
  próxima secuenciación, no solo subtítulos.
  - Actualizar `CONTRIBUTING.md` con las suites actuales y el contrato del instalador.
  - Retirar de la planificación activa los documentos heredados de forced aligner y galería que
  todavía prescriben Linux/macOS o superficies ajenas al roadmap, archivándolos sin borrar su
  historial.

  ## Pruebas y aceptación

  - Tests unitarios del esquema, validación, importación, IDs, migración de trabajos antiguos y ocho
  arquetipos integrados.
  - Tests del planificador para slots obligatorios, duración, exclusión de rechazados, prioridad de
  aprobados, bloqueos, regeneración, deduplicación, alternancia de fuentes y resultados
  deterministas.
  - Tests IPC/frontend para editor, importación/exportación, reordenamiento y persistencia.
  - Contrato de paridad para las ocho locales y auditoría que impida instrucciones macOS/Linux en
  documentación operativa.
  - Ejecutar `test:analysis`, `test:media-explorer`, `test:windows-installer`, pruebas Rust, `git
  diff --check` y `npm run build:win`.
  - Registrar comandos, versiones, hashes, métricas, limitaciones y evidencia de la Fase 6 y del
  benchmark.

  ## Supuestos fijados

  - La semántica narrativa inicial funciona únicamente en español; las ocho locales corresponden a la
  interfaz.
  - No se instala Ollama ni ningún LLM para esta fase.