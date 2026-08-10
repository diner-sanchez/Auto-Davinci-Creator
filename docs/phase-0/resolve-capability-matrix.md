# Matriz de capacidades de DaVinci Resolve 21.0.4

Fuente primaria: documentación local instalada `Developer/Scripting/README.txt` de Resolve 21.0.4.5. El uso observado se contrastó con `autosubs_core.lua`. “Soportado” significa que existe un método documentado; no garantiza que el flujo de producto esté probado.

| Capacidad | Clasificación | API documentada / evidencia | Límite o prueba pendiente |
|---|---|---|---|
| Obtener Media Pool y raíz | Soportada | `Project:GetMediaPool()`, `MediaPool:GetRootFolder()` | Ya usada por Lua |
| Navegar carpetas | Soportada | `Folder:GetSubFolderList()`, `GetClipList()`, `MediaPool:GetCurrentFolder()`, `SetCurrentFolder()` | Restaurar siempre la carpeta previa; ya hay lógica parcial |
| Identidad estable | Soportada | `GetUniqueId()` en proyecto, Media Pool, folder, clip, timeline e item | Persistencia entre importaciones/duplicados requiere prueba real |
| Leer propiedades de clip | Soportada | `MediaPoolItem:GetClipProperty()` | Las claves son strings y pueden variar; validar en Resolve 21 |
| Escribir propiedades de clip | Parcialmente soportada | `MediaPoolItem:SetClipProperty()` | Solo propiedades aceptadas por Resolve; no asumir escritura arbitraria |
| Enumerar / seleccionar timelines | Soportada | `GetTimelineCount()`, `GetTimelineByIndex()`, `SetCurrentTimeline()` | Probar restauración ante error |
| Duplicar timeline | Soportada | `Timeline:DuplicateTimeline(name)` | Candidato a barrera no destructiva; pendiente prueba con Fusion/retime |
| Crear timeline desde clips | Soportada | `MediaPool:CreateTimelineFromClips(...)` | No sustituye duplicación fiel de una edición existente |
| Enumerar pistas e items | Soportada | `GetTrackCount()`, `GetItemListInTrack()` | Ya usada para conflictos; probar tipos video/audio/subtitle |
| Añadir pistas | Soportada | `Timeline:AddTrack(type, options?)` | La inserción por índice tiene restricciones; probar índices límite |
| Leer / cambiar bloqueo | Soportada | `GetIsTrackLocked()`, `SetTrackLock()` | La app desbloquea temporalmente; recuperación tras excepción pendiente |
| Insertar clips por frames | Soportada | `MediaPool:AppendToTimeline([{mediaPoolItem,startFrame,endFrame,trackIndex,recordFrame}])` | Nombre engañoso: admite `recordFrame`; redondeo y FPS variable requieren prueba |
| Insertar títulos/generadores | Soportada | `InsertTitleIntoTimeline`, `InsertFusionTitleIntoTimeline`, generadores y composición Fusion | No equivale a insertar cualquier MediaPoolItem en una pista arbitraria |
| Insertar audio en playhead | Parcialmente soportada | `InsertAudioToCurrentTrackAtPlayhead(...)` | Solo Fairlight/pista seleccionada y offsets en samples |
| Marcadores | Soportada | `AddMarker(...)` en clips, timelines e items | Actualización/borrado y `customData` deben validarse por objeto |
| Borrar clips de timeline | Soportada | `Timeline:DeleteClips(items, ripple?)` | Mutación destructiva; solo tras plan validado y copia/consentimiento |
| Importar / borrar Media Pool | Soportada | `ImportMedia(...)`, `MediaPool:DeleteClips(...)` | Mutación destructiva; la app ya borra plantillas obsoletas/temporales |
| Mover clips/carpetas | Soportada | Métodos `MoveClips` / `MoveFolders` documentados en Media Pool | Pendiente prueba de colisiones y restauración |
| Exportar audio de timeline | Parcialmente soportada | Flujo de render jobs usado por AutoSubs | Es asíncrono y altera presets/jobs; restauración y cancelación requieren smoke test |
| Detectar conflictos de edición | Parcialmente soportada | Composición propia sobre `GetItemListInTrack()` y rangos de frames | Resolve no ofrece una validación transaccional del plan |
| Transacción / rollback atómico | No soportada | No hay método documentado | Implementar compensación y/o escribir sobre timeline duplicada |
| Undo programático agrupado | No soportada | No hay método documentado en la referencia | No prometer integración con la pila Undo |
| Edición ripple compleja / trim semántico | Parcialmente soportada | Hay setters y `DeleteClips(..., ripple)` aislados | No hay una API de plan de edición equivalente a UI; probar caso por caso |
| Garantía de no alterar estado UI | No soportada | Cambios de timeline/página/playhead son operaciones separadas | Solo restauración compensatoria, nunca garantía atómica |

## Regla de diseño

Una función futura solo puede marcarse “soportada” si aparece en la referencia local o se observa en el código con una prueba real. Toda combinación de métodos que prometa atomicidad, no destrucción o restauración debe permanecer “parcialmente soportada” hasta superar un smoke test con inyección de fallos.
