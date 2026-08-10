# Evidencia de Fase 7

- Fecha: 2026-08-08 (`America/Bogota`)
- Última validación local: 2026-08-10 (`America/Bogota`)
- Rama: `feature/subtitulos-ux-hardening`
- Base de continuación: `9efb636`
- Resolve 21.0.4.5: documentación instalada bajo
  `Developer/Scripting/README.txt`

## Contratos y pruebas puras

| Comando | Resultado |
|---|---|
| `npm run test:media-explorer` | correcto; 4 endpoints y 8 locales |
| `npm run test:analysis` | correcto; 21 comandos, un evento y 8 locales |
| `npm run test:sequencing` | correcto; 11 comandos, 11 capacidades y 8 locales |
| `npm run test:windows-installer` | correcto; versión y recursos Windows coherentes |
| `cargo test -p timeline-engine` | correcto; 6 pruebas |
| `cargo test -p analysis-engine` | correcto; 14 pruebas |
| `npm run build:web` | correcto; 2688 módulos |

`cargo check` ejecutado sin el inicializador soportado falló antes de compilar la aplicación porque CMake seleccionó Visual Studio 2026. Este resultado confirma el motivo por el que `build:win` importa Visual Studio 2022 y fuerza Ninja; no se considera evidencia del build final.

## Invariantes verificadas

- `endFrame` es inclusivo según el ejemplo oficial `7_add_subclips_to_timeline`: `0..23` representa 24 frames.
- Un rango fuera de la duración se rechaza antes de Resolve.
- El timeline duplicado debe coincidir con el timeline guardado en el trabajo.
- El token se recalcula al confirmar y protege contra planes obsoletos.
- Lua valida el resultado con `GetSourceStartFrame`, `GetSourceEndFrame`, `GetStart` y `GetEnd`.
- Cada marcador se vuelve a leer y debe conservar el token en `customData`.
- Cualquier resultado parcial llama `DeleteTimelines`; solo una respuesta completa se persiste.

## Build Windows

Después del hardening del gate de integración, `npm run build:win` se repitió
y finalizó correctamente en 308 s con Rust 1.97.1, Node 24.11.1, CMake
3.29.2 y Ninja 1.12.1. Compiló los 2688 módulos web, todos los crates Windows
y el binario release, y generó:

- binario: `C:\ct\release\autosubs.exe`;
- NSIS: `C:\ct\release\bundle\nsis\AutoSubs_3.8.1-beta.1_x64-setup.exe`;
- SHA-256: `a195762c1c80fb4ef7c86386a8bc4ccadae24ded0cacb0bec073a9c2ba50f06d`.

El build unsigned excluyó correctamente los artefactos del updater.

## Smoke real de Resolve

El runner externo `fuscript.exe` no pudo obtener el objeto Resolve, comportamiento esperado cuando la edición instalada no admite scripting externo. No se creó ni modificó ningún proyecto en esos intentos.

El mismo runner se ejecutó correctamente dentro de DaVinci Resolve 21.0.4.5
desde `Workspace -> Scripts`. Se usó un MP4 sintético de 72 frames a 24 fps y
el proyecto desechable `AutoSubs_Phase7_Smoke_20260808_083042`. Resultado:

```text
PHASE7_SMOKE_OK project=AutoSubs_Phase7_Smoke_20260808_083042 fps=24 new=aa54dc39-e518-42bd-bb7e-f6cc80742cef duplicate=e0fdda55-12da-4f39-901d-0029a450ef80 rollback=timeline_range_verification_failed
```

La prueba confirmó dos clips y dos marcadores en `NEW`, un clip y un marcador
en `DUPLICATE` y eliminación completa de la timeline parcial al provocar un
rango inválido después de la primera inserción. Al terminar restauró el
proyecto anterior, eliminó el proyecto desechable y se retiró el lanzador
temporal de la carpeta `Fusion\Scripts\Utility`.

## Gate de integración GitHub

La primera ejecución del PR detectó que el build nativo de KNF heredaba el CRT
Debug (`/MDd`) durante `cargo test`, incompatible con el ONNX Runtime precompilado
en Release (`/MD`). En Windows, KNF ahora conserva el CRT Release (`/MD`) también
para perfiles Cargo de depuración, sin desactivar símbolos ni aserciones de Rust.

Los dos smokes de transcripción ya no dependen de archivos WAV ausentes: generan
audio PCM determinista y libre de licencias en directorios temporales. Además se
serializan entre sí porque comparten estado global de modelos y GPU. Con estos
ajustes pasaron sin filtros los mismos comandos del workflow:

- `cargo test -p transcription-engine --no-default-features --features windows`:
  64 pruebas correctas y una ignorada;
- `cargo test --workspace --no-default-features --features windows`: workspace
  completo correcto, incluidos los dos smokes herméticos de inferencia.

El runner limpio también reveló que `ort-sys` puede dejar `DirectML.dll` ya
preparado en `debug\deps`; intentar sobrescribirlo con `Copy-Item -Force`
falla si Windows mantiene el archivo abierto. El gate ahora compila primero con
`--no-run` y copia el DLL desde la raíz del perfil únicamente cuando falta. La
ruta idempotente se validó tanto con un destino existente y bloqueado como con
un destino ausente antes de repetir correctamente todo el workspace local.

El workflow limita `push` a `main`; las ramas feature se validan mediante
`pull_request`, evitando dos jobs Windows equivalentes por cada actualización.

## Warnings conservados

El frontend mantiene warnings históricos: clase Tailwind ambigua, regla CSS inválida heredada, importación estática/dinámica de `resolve-api.ts` y chunk principal superior a 500 kB. Rust mantiene warnings de lifetimes y código no usado; Tauri advierte que el bundle unsigned no contiene la variable del updater. No se ocultaron ni reclasificaron como fallos de Fase 7.
