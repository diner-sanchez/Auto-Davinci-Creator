# DESARROLLO DE UN SISTEMA LOCAL DE EDICIÓN AUTOMÁTICA CON IA PARA DAVINCI RESOLVE

Actúa como **arquitecto principal de software, desarrollador full-stack, ingeniero de inteligencia artificial y especialista en automatización de DaVinci Resolve**.

Tu tarea es crear una aplicación local para Windows x64 tomando como base el repositorio:

`https://github.com/tmoroney/auto-subs`

El objetivo no es crear una aplicación completamente nueva desde cero, sino **bifurcar, simplificar y ampliar AutoSubs**, aprovechando su arquitectura existente, su motor de transcripción local y su integración mediante scripts con DaVinci Resolve.

Debes trabajar directamente sobre una copia local o fork del repositorio y desarrollar el proyecto de manera incremental, modular, documentada y verificable.

---

# 1. VISIÓN GENERAL DEL PRODUCTO

Quiero convertir AutoSubs en una herramienta especializada para automatizar parte del flujo de edición de videos dentro de DaVinci Resolve.

El sistema debe analizar automáticamente los videos ubicados en una carpeta específica de la Media Pool, identificar las mejores partes o highlights, recortar virtualmente esos fragmentos y organizarlos en una secuencia coherente dentro de un timeline específico.

La selección y el ordenamiento de clips deben realizarse mediante inteligencia artificial local, tomando como referencia **arquetipos o estructuras narrativas predefinidas para la creación de videos políticos**.

La aplicación debe ayudar al editor a pasar de una carpeta con muchos videos sin revisar a un primer montaje organizado y editable dentro de DaVinci Resolve.

El resultado debe ser un **primer corte asistido por IA**, no un video final publicado automáticamente. El usuario siempre debe poder revisar, modificar, aprobar o rechazar las decisiones editoriales.

---

# 2. RESTRICCIONES OBLIGATORIAS

Estas condiciones no son opcionales:

1. Utilizar AutoSubs como base del desarrollo.
2. Trabajar primero con el repositorio clonado localmente.
3. Conservar únicamente el modo de integración con DaVinci Resolve.
4. Eliminar u ocultar del producto final:
   - Modo standalone.
   - Integración con Adobe Premiere Pro.
   - Integración con After Effects.
   - Cualquier selector de plataforma que ya no sea necesario.
5. Conservar los componentes compartidos de AutoSubs que sean útiles para:
   - Transcripción.
   - Subtítulos.
   - Procesamiento de audio.
   - Descarga y gestión de modelos.
   - Comunicación con DaVinci Resolve.
6. Compatibilidad exclusiva con **Windows x64**.
7. Procesamiento prioritariamente local.
8. Utilizar modelos abiertos o con pesos descargables y licencias compatibles.
9. No depender obligatoriamente de APIs comerciales ni servicios en la nube.
10. La integración con Resolve debe realizarse mediante su sistema de scripting.
11. Mantener el script Lua existente como capa principal de comunicación con Resolve, salvo que una investigación técnica demuestre que otra solución es más estable.
12. No utilizar automatización por movimiento del mouse, reconocimiento de pantalla o pulsaciones simuladas como mecanismo principal.
13. Utilizar las APIs de scripting de Resolve siempre que sea posible.
14. No modificar destructivamente el material original.
15. La generación automática debe realizarse preferentemente en:
   - Un timeline nuevo.
   - Una copia del timeline seleccionado.
   - Una versión de trabajo claramente identificada.
16. El proyecto debe poder recibir nuevas funciones sin tener que reescribir el núcleo.
17. Todas las acciones importantes deben ser trazables, reversibles y registradas.

---

# 3. ESTRATEGIA DE FORK Y MANTENIMIENTO

No borres inmediatamente toda la funcionalidad que no será utilizada.

Primero realiza una auditoría de dependencias y determina qué componentes son compartidos entre los distintos modos.

Configura una estrategia de Git que permita seguir recibiendo mejoras de AutoSubs:

- `upstream/main`: repositorio original de AutoSubs.
- `origin/main`: versión estable del producto personalizado.
- `develop`: integración de nuevas funciones.
- Ramas independientes para cada módulo o característica.

Mantén separadas las modificaciones relacionadas con:

- Simplificación a DaVinci Resolve.
- Motor de análisis de video.
- Selección de highlights.
- Sistema de arquetipos.
- Generación de timelines.
- Interfaz de revisión.
- Instalador para Windows.

Utiliza commits pequeños y semánticos.

Documenta las decisiones arquitectónicas importantes mediante archivos ADR, por ejemplo:

- `docs/adr/001-resolve-only-build.md`
- `docs/adr/002-ai-worker-architecture.md`
- `docs/adr/003-highlight-scoring.md`
- `docs/adr/004-archetype-format.md`

No mezcles una actualización completa del repositorio original con cambios funcionales propios en el mismo commit.

---

# 4. ARQUITECTURA RECOMENDADA

Conserva, en la medida de lo posible, la arquitectura general de AutoSubs:

## 4.1 Interfaz

- React.
- TypeScript.
- Vite.
- Tauri 2.

La interfaz debe encargarse de:

- Seleccionar la carpeta de la Media Pool.
- Seleccionar el timeline de destino.
- Configurar el análisis.
- Elegir el arquetipo narrativo.
- Visualizar el progreso.
- Revisar los highlights.
- Reordenar los fragmentos.
- Aprobar el montaje.
- Enviar el plan de edición a Resolve.

## 4.2 Backend principal

Mantén Rust para:

- Orquestación general.
- Comunicación con la interfaz.
- Gestión de procesos.
- Caché.
- Persistencia.
- Registro de errores.
- Descarga y verificación de modelos.
- Comunicación con el script de Resolve.
- Lanzamiento de workers locales.
- Control de cancelación y reanudación.

## 4.3 Integración con Resolve

Conserva la estructura existente basada en:

- Script Lua dentro de DaVinci Resolve.
- Servidor local de comunicación.
- Puente entre Lua, Rust y la interfaz.
- Comunicación exclusiva mediante `localhost`.

Amplía el protocolo existente incorporando funciones como:

- `GetProjects`
- `GetMediaPoolFolders`
- `GetFolderContents`
- `GetTimelines`
- `GetTimelineTracks`
- `GetMediaItemMetadata`
- `AnalyzeSelectedFolder`
- `CreateEditingTimeline`
- `DuplicateTargetTimeline`
- `AppendHighlightSegments`
- `AddHighlightMarkers`
- `ValidateEditPlan`
- `RollbackLastEdit`

Cada función expuesta debe existir en las dos capas correspondientes:

- Wrapper TypeScript.
- Handler Lua dentro de Resolve.

## 4.4 Motor de inteligencia artificial

Crea una interfaz independiente para los motores de análisis.

El motor de IA no debe estar fuertemente acoplado a la interfaz ni al script Lua.

Define adaptadores como:

- `TranscriptionProvider`
- `TextReasoningProvider`
- `VisualAnalysisProvider`
- `AudioAnalysisProvider`
- `SceneDetectionProvider`
- `HighlightScoringProvider`
- `SequencePlanningProvider`

Cuando un modelo no pueda ejecutarse eficientemente desde Rust, se permite utilizar un worker local en Python, siempre que:

- Se ejecute exclusivamente en el equipo del usuario.
- Sea iniciado y supervisado por el backend.
- Se comunique mediante JSON estructurado.
- Tenga un entorno reproducible.
- No contamine el entorno global de Python.
- Pueda empaquetarse correctamente para Windows x64.
- Sus fallos no bloqueen permanentemente la aplicación.

---

# 5. FLUJO PRINCIPAL DEL USUARIO

El flujo esperado debe ser el siguiente:

1. El usuario abre DaVinci Resolve.
2. Abre un proyecto.
3. Ejecuta la herramienta desde:

   `Workspace → Scripts → Nombre de la aplicación`

4. La aplicación detecta automáticamente:
   - Proyecto actual.
   - Carpeta actual de la Media Pool.
   - Timelines disponibles.
   - Frame rate.
   - Timecode inicial.
   - Resolución.
   - Pistas existentes.
5. El usuario selecciona una carpeta concreta de la Media Pool.
6. El usuario decide si se incluirán subcarpetas.
7. El usuario selecciona un timeline de destino o solicita crear uno nuevo.
8. El usuario elige:
   - Tipo de video.
   - Arquetipo narrativo.
   - Duración aproximada.
   - Formato horizontal, vertical o cuadrado.
   - Nivel de automatización.
   - Cantidad máxima de highlights.
9. La aplicación analiza todos los videos elegibles.
10. Genera candidatos a highlight.
11. Puntúa y clasifica los fragmentos.
12. Construye una propuesta de secuencia.
13. Muestra una pantalla de revisión.
14. El usuario puede:
   - Reproducir un fragmento.
   - Saltar al timecode original.
   - Rechazarlo.
   - Bloquearlo.
   - Recortarlo.
   - Reordenarlo.
   - Cambiar su función narrativa.
   - Solicitar una alternativa.
15. El usuario confirma la propuesta.
16. La aplicación crea o actualiza el timeline seleccionado.
17. Los fragmentos aparecen en Resolve con sus puntos de entrada y salida correctos.
18. Se añaden marcadores y metadatos para conservar la trazabilidad.
19. Opcionalmente se generan subtítulos usando las funciones heredadas de AutoSubs.

---

# 6. INGESTA DESDE LA MEDIA POOL

La herramienta debe permitir navegar por la estructura jerárquica de la Media Pool.

Cada elemento debe identificarse mediante un ID estable durante la sesión.

Por cada archivo recopila:

- Nombre.
- Ruta original.
- Media Pool ID.
- Duración.
- Frame rate.
- Resolución.
- Códec.
- Canales de audio.
- Fecha de creación, cuando esté disponible.
- Timecode inicial.
- Marcadores existentes.
- Color del clip.
- Metadatos personalizados.
- Estado online u offline.
- Carpeta de origen.

Debe poder filtrar:

- Video.
- Audio.
- Imágenes.
- Timelines.
- Compound clips.
- Clips offline.
- Archivos demasiado cortos.
- Archivos ya analizados.

La aplicación debe crear una huella del archivo utilizando:

- Ruta.
- Tamaño.
- Fecha de modificación.
- Duración.
- Hash parcial o completo cuando sea necesario.

Si un archivo no cambió, no debe analizarse nuevamente, salvo que el usuario lo solicite.

---

# 7. PIPELINE DE ANÁLISIS

Implementa el análisis como una máquina de estados reanudable:

1. `DISCOVERED`
2. `QUEUED`
3. `PREPROCESSING`
4. `TRANSCRIBING`
5. `SHOT_DETECTION`
6. `AUDIO_ANALYSIS`
7. `VISUAL_ANALYSIS`
8. `SEMANTIC_SEGMENTATION`
9. `HIGHLIGHT_SCORING`
10. `SEQUENCE_PLANNING`
11. `READY_FOR_REVIEW`
12. `COMMITTING_TO_RESOLVE`
13. `COMPLETED`
14. `FAILED`
15. `CANCELLED`

Cada etapa debe:

- Ser idempotente.
- Guardar su resultado.
- Admitir cancelación.
- Admitir reintentos.
- Informar el progreso.
- Registrar errores.
- No obligar a repetir todo el proceso después de un fallo.

---

# 8. TRANSCRIPCIÓN Y SEGMENTACIÓN SEMÁNTICA

Reutiliza inicialmente el motor de transcripción local de AutoSubs.

La transcripción debe conservar:

- Texto.
- Palabras.
- Tiempo inicial y final.
- Confianza.
- Pausas.
- Identificación de hablantes cuando esté disponible.
- Idioma.
- Puntuación.
- Relación con el archivo original.

A partir de la transcripción, genera segmentos semánticos usando:

- Finales de oración.
- Pausas naturales.
- Cambios de hablante.
- Cambios temáticos.
- Variaciones importantes de energía.
- Límites de planos.
- Duración mínima y máxima.

Evita segmentos que:

- Comiencen a mitad de una palabra.
- Terminen antes de completar una idea.
- Corten nombres o cifras.
- Empiecen con referencias sin contexto.
- Contengan largos silencios.
- Dupliquen exactamente otra declaración.

Añade márgenes configurables antes y después de cada fragmento para facilitar posteriores ajustes manuales.

---

# 9. DETECCIÓN DE HIGHLIGHTS

No limites la detección de highlights a buscar palabras clave.

Combina señales textuales, sonoras, visuales, narrativas y técnicas.

## 9.1 Señales textuales

Analiza:

- Claridad del mensaje.
- Fuerza de la declaración.
- Presencia de una idea completa.
- Propuestas.
- Compromisos.
- Problemas planteados.
- Soluciones.
- Beneficios para la población.
- Invitaciones.
- Llamadas a la acción.
- Frases memorables.
- Datos concretos.
- Nombres de lugares.
- Reacciones a un tema.
- Coherencia sin contexto adicional.
- Potencial para funcionar como apertura o cierre.

## 9.2 Señales de audio

Analiza:

- Claridad de la voz.
- Relación señal-ruido.
- Intensidad.
- Cambios de entonación.
- Énfasis.
- Aplausos.
- Reacciones del público.
- Vítores.
- Silencios.
- Saturación.
- Música dominante.
- Ruido de viento.
- Interrupciones.

## 9.3 Señales visuales

Analiza:

- Presencia de la persona principal.
- Rostro visible.
- Tamaño y posición del rostro.
- Plano general, medio o primer plano.
- Público visible.
- Reacciones.
- Movimiento.
- Estabilidad.
- Enfoque.
- Exposición.
- Obstrucciones.
- Cambios de escena.
- Texto visible.
- Banderas, pancartas o elementos del evento.
- Calidad técnica del plano.

## 9.4 Señales narrativas

Determina si el segmento puede cumplir una función como:

- Hook.
- Contexto.
- Presentación.
- Problema.
- Propuesta.
- Evidencia.
- Momento emocional.
- Reacción del público.
- Transición.
- Invitación.
- Llamada a la acción.
- Cierre.

## 9.5 Penalizaciones

Penaliza:

- Repeticiones.
- Fragmentos incompletos.
- Falta de contexto.
- Desenfoque grave.
- Audio incomprensible.
- Silencios prolongados.
- Movimientos bruscos.
- Interrupciones.
- Contradicciones provocadas por el recorte.
- Duraciones poco útiles.
- Fragmentos casi idénticos.
- Inicio o final abruptos.
- Riesgo de alterar el significado original.

---

# 10. FÓRMULA DE PUNTUACIÓN

Implementa una puntuación explicable, no una caja negra absoluta.

Como referencia:

`score_final = texto + audio + visual + narrativa + compatibilidad_arquetipo + calidad_técnica - penalizaciones`

Los pesos deben ser configurables.

Cada candidato debe mostrar:

- Puntuación total.
- Puntuación textual.
- Puntuación de audio.
- Puntuación visual.
- Compatibilidad con el arquetipo.
- Nivel de confianza.
- Motivos por los que fue seleccionado.
- Penalizaciones detectadas.
- Archivo de origen.
- Timecode inicial y final.
- Transcripción.
- Duración.

La aplicación debe permitir cambiar los pesos y volver a ordenar los resultados sin repetir toda la transcripción.

---

# 11. ARQUETIPOS PARA VIDEOS POLÍTICOS

Los arquetipos no deben estar codificados directamente dentro del algoritmo.

Implementa un sistema configurable mediante JSON o YAML.

Cada arquetipo debe definir:

- ID.
- Nombre.
- Descripción.
- Duración objetivo.
- Relación de aspecto.
- Roles narrativos.
- Orden sugerido.
- Slots obligatorios.
- Slots opcionales.
- Duración mínima y máxima por slot.
- Etiquetas semánticas.
- Pesos de puntuación.
- Reglas de transición.
- Número máximo de cortes.
- Preferencias visuales.
- Pistas de destino.
- Preset de subtítulos.
- Reglas de cierre.
- Tolerancia de duración.

Crea inicialmente estos arquetipos:

## 11.1 Invitación o convocatoria

Estructura sugerida:

1. Hook.
2. Identificación del evento.
3. Invitación del candidato o representante.
4. Información relevante.
5. Llamada a participar.
6. Cierre.

## 11.2 Lanzamiento regional o mitin

Estructura sugerida:

1. Plano de ubicación o público.
2. Llegada o presentación.
3. Momento de participación ciudadana.
4. Declaración principal.
5. Propuesta o mensaje central.
6. Reacción del público.
7. Cierre o convocatoria.

## 11.3 Caravana o recorrido político

Estructura sugerida:

1. Preparativos.
2. Inicio del recorrido.
3. Desplazamiento.
4. Participación de simpatizantes.
5. Declaración principal.
6. Destino o actividad central.
7. Invitación o cierre.

## 11.4 Video de propuesta

Estructura sugerida:

1. Problema.
2. Consecuencia.
3. Propuesta.
4. Beneficio esperado.
5. Compromiso.
6. Llamada a la acción.

## 11.5 Testimonio o respaldo

Estructura sugerida:

1. Identificación de la persona.
2. Situación o experiencia.
3. Razón del apoyo.
4. Declaración principal.
5. Cierre.

## 11.6 Logro o gestión

Estructura sugerida:

1. Situación inicial.
2. Acción realizada.
3. Evidencia.
4. Resultado.
5. Impacto.
6. Próximo objetivo.

## 11.7 Posición o respuesta pública

Estructura sugerida:

1. Contexto mínimo.
2. Posición clara.
3. Argumento.
4. Evidencia o explicación.
5. Conclusión.

## 11.8 Reel corto de highlights

Estructura sugerida:

1. Hook durante los primeros segundos.
2. Dos a cuatro declaraciones breves.
3. Una reacción o plano de apoyo.
4. Cierre corto.

El usuario debe poder duplicar, editar, importar y exportar arquetipos sin recompilar la aplicación.

---

# 12. PLANIFICADOR DE SECUENCIAS

La selección de clips y su ordenamiento deben ser procesos separados.

Primero genera candidatos y después construye una secuencia global.

El planificador debe:

- Cumplir la duración objetivo.
- Evitar repeticiones semánticas.
- Respetar los slots del arquetipo.
- Priorizar ideas completas.
- Alternar planos cuando sea conveniente.
- Evitar demasiados fragmentos consecutivos del mismo archivo.
- Evitar saltos visuales innecesarios.
- Mantener continuidad de audio cuando corresponda.
- Favorecer un inicio fuerte.
- Mantener progresión narrativa.
- Seleccionar un cierre claro.
- Conservar la integridad de las declaraciones.
- No inventar material que no exista.

Todo elemento del plan debe hacer referencia a:

- Media Pool Item.
- Archivo de origen.
- Frame inicial.
- Frame final.
- Timecode inicial.
- Timecode final.
- Rol narrativo.
- Puntuación.
- Motivo de selección.

La IA nunca debe responder únicamente con texto libre. Debe devolver un JSON validado contra un esquema estricto.

Antes de enviar el plan a Resolve, realiza una validación determinista para comprobar:

- Que todos los archivos existen.
- Que todos los rangos están dentro de la duración original.
- Que los frames sean válidos.
- Que no existan duraciones negativas.
- Que no haya solapamientos no deseados.
- Que el timeline exista.
- Que las pistas estén disponibles.
- Que el frame rate sea compatible.
- Que la duración total sea razonable.

---

# 13. GENERACIÓN DEL TIMELINE

Utiliza las funciones disponibles de la API de Resolve para insertar fragmentos mediante información equivalente a:

- `mediaPoolItem`
- `startFrame`
- `endFrame`
- `recordFrame`
- `trackIndex`
- `mediaType`

El sistema debe poder:

- Crear un timeline nuevo.
- Duplicar el timeline seleccionado.
- Insertar clips en posiciones específicas.
- Elegir pistas de video y audio.
- Crear pistas cuando sea necesario.
- Añadir marcadores.
- Nombrar automáticamente el timeline.
- Evitar modificar el timeline original sin confirmación.
- Detectar pistas bloqueadas.
- Detectar colisiones.
- Detener la operación si la escritura es insegura.

Convención sugerida para el nombre:

`IA_[ARQUETIPO]_[FECHA]_[VERSIÓN]`

Ejemplo:

`IA_LANZAMIENTO_REGIONAL_2026-08-06_V01`

El sistema debe registrar todas las operaciones realizadas para permitir una reversión lógica o reconstrucción del timeline.

---

# 14. ORGANIZACIÓN DE PISTAS

Define un mapa configurable de pistas.

Configuración inicial sugerida:

- V1: video principal.
- V2: planos de apoyo o reacciones.
- V3: títulos o elementos gráficos.
- A1: voz principal.
- A2: sonido ambiente.
- A3: música, solamente cuando ya exista y el usuario la seleccione.
- S1 o pista designada: subtítulos.

No añadas música generada automáticamente ni archivos externos sin autorización del usuario.

---

# 15. INTERFAZ DE REVISIÓN

La pantalla de revisión debe incluir:

- Lista de highlights.
- Miniatura.
- Forma de onda o indicador de audio.
- Archivo de origen.
- Timecode.
- Transcripción.
- Puntuación.
- Rol narrativo.
- Motivo de selección.
- Advertencias.
- Botón para reproducir.
- Botón para saltar al punto dentro de Resolve.
- Controles de entrada y salida.
- Bloquear.
- Rechazar.
- Duplicar.
- Sustituir.
- Reordenar mediante arrastrar y soltar.
- Cambiar el rol narrativo.
- Solicitar otra propuesta.
- Comparar alternativas.

Diferencia visualmente:

- Selección automática.
- Selección modificada por el usuario.
- Selección bloqueada.
- Selección descartada.
- Fragmento con advertencias.

La aprobación final debe ser explícita.

---

# 16. MODELOS ABIERTOS

Diseña el sistema para poder cambiar de modelos sin modificar el resto de la aplicación.

Evalúa como candidatos, sin acoplar permanentemente el producto a uno solo:

## Transcripción

- Modelos Whisper ya integrados en AutoSubs.
- Alternativas locales compatibles con ONNX o motores equivalentes.

## Razonamiento textual

- Modelos pequeños o medianos ejecutables localmente en formato GGUF.
- Familias abiertas como Qwen u otras equivalentes.
- Inferencia mediante llama.cpp, mistral.rs o una solución local comparable.

## Comprensión visual y de video

- Modelos multimodales abiertos capaces de analizar imágenes o secuencias muestreadas.
- Un modelo como Qwen-VL o una alternativa compatible puede utilizarse en el modo avanzado.
- El análisis debe realizarse sobre keyframes o ventanas representativas, no necesariamente sobre cada frame.

## Detección de planos

- PySceneDetect.
- OpenCV.
- FFmpeg.
- Algoritmos propios cuando sean necesarios.

## Audio

- VAD local.
- Detección de energía.
- Clasificación de eventos como aplausos, público o música.
- Modelos abiertos de clasificación de audio cuando aporten valor.

Implementa perfiles de funcionamiento:

### Perfil básico

- Compatible con CPU.
- Transcripción.
- Detección de planos.
- Reglas de audio.
- Análisis textual mediante modelo cuantizado.
- Sin modelo visual pesado.

### Perfil equilibrado

- GPU opcional.
- Mayor precisión textual.
- Análisis de keyframes.
- Detección mejorada de eventos.

### Perfil avanzado

- GPU compatible.
- Modelo multimodal.
- Análisis visual y semántico más profundo.
- Mayor consumo de memoria.

Detecta automáticamente:

- CPU.
- RAM.
- GPU.
- VRAM.
- Compatibilidad CUDA, Vulkan, DirectML u otro backend disponible.

Nunca descargues un modelo sin mostrar previamente:

- Nombre.
- Tamaño.
- Licencia.
- Requisitos.
- Espacio necesario.
- Uso aproximado de memoria.

Verifica los archivos descargados mediante checksums.

---

# 17. PERSISTENCIA Y CACHÉ

Utiliza SQLite para almacenar:

- Proyectos analizados.
- Archivos.
- Huellas.
- Transcripciones.
- Planos.
- Segmentos.
- Scores.
- Arquetipos.
- Planes de edición.
- Historial de operaciones.
- Versiones del esquema.
- Errores.
- Configuración.

Implementa migraciones de base de datos.

Permite exportar e importar:

- Análisis.
- Arquetipos.
- Planes de edición.
- Configuraciones.
- Manifiestos JSON.

El caché debe poder limpiarse desde la interfaz.

---

# 18. INTEGRIDAD EDITORIAL

El sistema no debe alterar el sentido de una declaración.

Aplica estas reglas:

- No unir palabras separadas para crear una frase inexistente.
- No reorganizar partes de una misma declaración de manera engañosa.
- No cortar negaciones.
- No eliminar condiciones esenciales.
- No presentar una respuesta como si fuera una declaración espontánea cuando depende de una pregunta.
- No inventar cifras, nombres, lugares ni propuestas.
- No generar voces o rostros sintéticos.
- No reemplazar palabras del hablante.
- No atribuir una declaración al hablante equivocado.
- Mantener siempre la relación con el archivo y timecode originales.
- Mostrar advertencias cuando un fragmento pueda perder contexto.

Genera un manifiesto de procedencia que permita conocer de dónde salió cada segmento.

---

# 19. ESTABILIDAD Y SEGURIDAD

La aplicación debe:

- Funcionar sin conexión después de descargar los modelos.
- No enviar archivos, audio, video o transcripciones a servidores externos.
- No activar telemetría sin consentimiento.
- Escuchar solamente en localhost.
- Validar todos los mensajes enviados al servidor Lua.
- Aplicar timeouts.
- Manejar errores de Resolve sin congelar la interfaz.
- Evitar escrituras parciales.
- Permitir cancelar análisis.
- Recuperarse después de un cierre inesperado.
- Guardar logs rotativos.
- Ocultar información sensible de los logs.
- Manejar rutas de Windows con espacios, tildes y caracteres especiales.
- Manejar archivos corruptos u offline.
- Evitar condiciones de carrera al insertar múltiples clips.

---

# 20. COMPATIBILIDAD DE VIDEO Y TIMECODE

Implementa y prueba correctamente:

- 23.976 fps.
- 24 fps.
- 25 fps.
- 29.97 fps.
- 30 fps.
- 50 fps.
- 59.94 fps.
- 60 fps.
- Drop-frame y non-drop-frame cuando corresponda.
- Timeline con frame inicial distinto de cero.
- Videos de frame rate variable.
- Archivos con timecode embebido.
- Audio sin video.
- Clips multicámara, al menos para detectarlos y advertir sobre limitaciones.
- Diferentes resoluciones y relaciones de aspecto.

Centraliza todas las conversiones entre:

- Segundos.
- Milisegundos.
- Frames.
- Timecode.
- Frames de origen.
- Frames del timeline.

No dupliques estas conversiones en distintos módulos.

---

# 21. PRUEBAS

Incluye:

## Pruebas unitarias

- Conversión de timecode.
- Límites de segmentos.
- Validación de JSON.
- Cálculo de scores.
- Reglas de arquetipos.
- Eliminación de duplicados.
- Duración total.
- Caché.
- Migraciones.
- Rutas de Windows.

## Pruebas de integración

- Backend con script Lua simulado.
- Script Lua con respuestas simuladas.
- Enumeración de Media Pool.
- Creación de timeline.
- Inserción de rangos.
- Selección de pistas.
- Manejo de pistas bloqueadas.
- Cancelación.
- Reanudación.
- Errores de conexión.

## Pruebas reales

Crea una colección pequeña de videos de prueba que permita verificar:

- Discurso.
- Entrevista.
- Evento con público.
- Ruido.
- Aplausos.
- Fragmentos repetidos.
- Video vertical.
- Video horizontal.
- Audio deficiente.
- Ruta con caracteres especiales.

Incluye una matriz de compatibilidad con las versiones de DaVinci Resolve probadas.

---

# 22. INSTALACIÓN EN WINDOWS

Genera un instalador para Windows x64 que:

- Instale la aplicación.
- Instale o genere el launcher Lua.
- Coloque el script en la carpeta correcta de DaVinci Resolve.
- Configure las rutas locales.
- Instale los recursos requeridos.
- Detecte instalaciones existentes.
- Permita actualizar sin eliminar los modelos.
- Permita desinstalar limpiamente.
- No borre la base de datos ni los modelos sin una confirmación específica.

Incluye comprobaciones de:

- DaVinci Resolve instalado.
- Versión compatible.
- Espacio disponible.
- Permisos.
- Dependencias.
- Puertos locales.

---

# 23. FASES DE IMPLEMENTACIÓN

Desarrolla el proyecto en estas fases:

## Fase 0: auditoría técnica

- Clonar el repositorio.
- Compilarlo sin cambios.
- Ejecutar AutoSubs desde Resolve.
- Revisar licencia y dependencias.
- Mapear frontend, Rust, Lua y recursos.
- Identificar código compartido.
- Identificar limitaciones de la API de Resolve.
- Crear documento de arquitectura.
- Registrar una línea base funcional.

## Fase 1: baseline reproducible de Windows x64

- Crear el perfil de build Windows x64.
- Fijar y validar los requisitos de toolchain.
- Preparar FFmpeg con versión y checksum controlados.
- Compilar frontend, crates Rust e instalador NSIS sin cambios funcionales.
- Registrar comandos, artefactos, warnings y evidencia reproducible.

## Fase 2: edición exclusiva para Resolve

- Retirar de la interfaz los modos standalone y Adobe.
- Conservar únicamente DaVinci Resolve.
- Eliminar dependencias exclusivas de otros modos cuando sea seguro.
- Verificar transcripción y subtítulos.
- Limitar el instalador y los recursos empaquetados a Windows y Resolve.

## Fase 3: explorador de Media Pool y timelines

- Mostrar carpetas.
- Mostrar archivos.
- Mostrar timelines.
- Seleccionar carpeta de origen.
- Seleccionar timeline de destino.
- Leer metadatos.
- Añadir validaciones.

## Fase 4: pipeline de análisis básico

- Preprocesamiento.
- Transcripción.
- Detección de planos.
- Segmentación semántica.
- Análisis de audio.
- Caché.
- Estado de trabajos.

## Fase 5: selección básica de highlights

- Generar candidatos.
- Puntuar texto, audio y calidad.
- Eliminar duplicados.
- Mostrar resultados.
- Permitir revisión manual.
- Guardar explícitamente los análisis que deben permanecer en el historial.
- Limpiar en el siguiente inicio los borradores terminales no guardados.

## Fase 6: sistema de arquetipos

- Definir esquema JSON o YAML.
- Implementar los arquetipos iniciales.
- Crear editor de arquetipos.
- Generar secuencias.
- Validar duraciones y roles.

## Fase 7: escritura en timeline

- Crear o duplicar timeline.
- Insertar clips con rangos exactos.
- Administrar pistas.
- Añadir marcadores.
- Registrar operaciones.
- Validar el resultado.

## Fase 8: análisis multimodal avanzado

- Analizar keyframes.
- Detectar rostros, encuadres y público.
- Integrar modelo multimodal opcional.
- Mejorar el score.
- Mantener funcionamiento básico sin GPU.

## Fase 9: endurecimiento

- Pruebas completas.
- Recuperación ante fallos.
- Optimización.
- Instalador definitivo.
- Documentación de usuario.
- Documentación de desarrollo.
- Proceso de actualización desde upstream.

No intentes implementar todas las fases en un único cambio.

Cada fase debe terminar con:

- Código funcional.
- Pruebas.
- Documentación.
- Lista de archivos modificados.
- Comandos de compilación.
- Resultado de las pruebas.
- Limitaciones conocidas.
- Commit identificable.

---

# 24. CRITERIOS DE ACEPTACIÓN DEL MVP

El MVP se considerará funcional cuando:

1. La aplicación pueda abrirse desde DaVinci Resolve en Windows x64.
2. Solo exista el modo DaVinci Resolve.
3. Se pueda seleccionar una carpeta concreta de la Media Pool.
4. Se pueda seleccionar un timeline específico.
5. Los videos puedan transcribirse localmente.
6. Se generen candidatos a highlights.
7. Los candidatos tengan puntuación y explicación.
8. El usuario pueda aprobar o rechazar fragmentos.
9. Se pueda elegir al menos un arquetipo.
10. Se genere una secuencia coherente.
11. Se cree un timeline nuevo no destructivo.
12. Los clips sean insertados con puntos de entrada y salida correctos.
13. Cada clip conserve su referencia al archivo original.
14. Se añadan marcadores con información del análisis.
15. El proyecto pueda cerrarse y continuar posteriormente.
16. No se requiera una API comercial.
17. El proceso funcione localmente después de instalar los modelos.
18. Los subtítulos heredados de AutoSubs continúen funcionando.
19. Existan pruebas para timecode, rangos y generación del timeline.
20. Exista un instalador reproducible para Windows x64.

---

# 25. FORMA DE TRABAJO DEL AGENTE

No entregues solamente recomendaciones generales.

Debes:

1. Inspeccionar el repositorio real.
2. Explicar brevemente la arquitectura encontrada.
3. Compararla con esta especificación.
4. Identificar riesgos y limitaciones.
5. Proponer la estructura exacta de módulos.
6. Crear el plan por fases.
7. Comenzar la implementación desde la Fase 0.
8. Trabajar incrementalmente.
9. Ejecutar compilaciones y pruebas después de cada cambio.
10. No afirmar que una función funciona sin haberla probado.
11. No inventar métodos de la API de Resolve.
12. Consultar primero la documentación instalada con DaVinci Resolve.
13. Mantener una lista de funciones soportadas y no soportadas.
14. Utilizar alternativas seguras cuando la API tenga limitaciones.
15. Documentar cualquier solución provisional.
16. Evitar reescrituras innecesarias del código existente.

Después de cada iteración responde con esta estructura:

## Estado actual

Resumen de lo completado.

## Hallazgos

Arquitectura, limitaciones o problemas detectados.

## Archivos modificados

Lista exacta de archivos creados o modificados.

## Implementación

Descripción técnica de los cambios.

## Pruebas ejecutadas

Comandos y resultados reales.

## Riesgos o limitaciones

Problemas todavía abiertos.

## Próximo incremento

Siguiente unidad de trabajo concreta.

Comienza ahora realizando la auditoría de la versión actual del repositorio y preparando la Fase 0. No realices todavía una reescritura masiva. Prioriza una base estable, comprobable y fácil de actualizar.
