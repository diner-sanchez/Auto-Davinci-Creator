# Handoff de sesión — Auto-Davinci-Creator

Última actualización: 2026-08-06

## Punto exacto de reanudación

- Workspace: `D:\Code\PoliticCreatorPro`
- Rama activa: `refactor/phase-2-resolve-only`
- Último commit funcional: `b567b6d` — `refactor: establish Resolve-only Windows baseline`
- Base de Fase 2: `68b280a` — baseline reproducible de build Windows
- Línea base original: `15eddb9` (`main`, `origin/main`, `upstream/main`)
- Estado esperado al cerrar: árbol limpio, sin push ni PR

Al comenzar otra sesión:

```powershell
Set-Location D:\Code\PoliticCreatorPro
git status --short --branch
git log -3 --oneline --decorate
```

No cambiar a `main` para continuar el trabajo. Partir de
`refactor/phase-2-resolve-only` y crear una rama nueva únicamente cuando se
defina el siguiente incremento.

## Trabajo completado

La Fase 0 dejó la auditoría técnica en `11f342c`. La Fase 1 estableció el build
Windows reproducible en `68b280a`. La Fase 2 convirtió el producto a una única
superficie Windows x64 + DaVinci Resolve en `b567b6d`.

Se retiraron Adobe CEP, CLI/headless, entrada standalone y empaquetado
macOS/Linux. Se conservaron el motor local, el bridge localhost, la integración
Lua de Resolve, plantillas Fusion, edición/importación/exportación de documentos
y el actualizador Windows.

Contrato operativo preservado:

```text
React -> Tauri IPC -> Rust -> HTTP 127.0.0.1:56002 -> Lua -> Resolve
                    -> transcription-engine / diarize
```

No se modificaron los handlers Lua ni se inventaron métodos de la API de
Resolve. Para cualquier trabajo posterior en Resolve, usar como fuentes, en
este orden: documentación oficial instalada o snapshot de la skill, código Lua
probado en `autosubs_core.lua` y sólo después referencias históricas de Fusion.

## Verificación ya realizada

- `npm run build:web`: correcto, 2685 módulos.
- Tests del motor: 60 correctos, 1 ignorado.
- Tests del workspace: 7 tests app correctos y 2 bloqueados exclusivamente por
  fixtures WAV ausentes.
- `npm run build:win`: correcto; instalador NSIS unsigned generado.
- NSIS inspeccionado: sólo recursos Resolve, sin Adobe/CEP.
- Antirregresión de símbolos, dependencias, JSON, formato Rust y whitespace:
  correcta.

Artefacto local de referencia, no instalado:

- `C:\ct\release\bundle\nsis\AutoSubs_3.8.0_x64-setup.exe`
- tamaño: `69,077,623` bytes
- SHA-256: `88DDDDB741DB46C209F6047CF254464AD1FE41B1DFA5776912751CCEBF14ADDA`

La evidencia completa está en `docs/phase-2/test-evidence.md` y la descripción
del resultado en `docs/phase-2/resolve-only-baseline.md`.

## Límites y deuda conocidos

1. `cargo test --workspace --no-default-features --features windows` no puede
   quedar verde sin `src-tauri/tests/data/test-audio.wav` y
   `src-tauri/tests/data/jfk.wav`. No deshabilitar los tests ni inventar medios;
   decidir primero la procedencia/licencia de fixtures pequeños.
2. No se ejecutó el launcher, instalador ni smoke test dentro de Resolve por la
   restricción explícita de no escribir fuera del workspace.
3. El build mantiene warnings conocidos: lifetimes elididos, dos structs JSON
   sin construir, `__TAURI_BUNDLE_TYPE`, CSS inválido generado y bundle web
   mayor de 500 kB.
4. `npm` reportó 9 vulnerabilidades en la auditoría del lockfile. Deben
   clasificarse antes de actualizar dependencias de forma masiva.
5. ADR-0002 sigue propuesto y su sección de contexto aún describe superficies
   ya retiradas; actualizarla antes de usarla como diseño vigente.
6. No hay validación real contra Resolve 21 posterior a la simplificación. Esa
   prueba requiere autorización explícita y un proyecto desechable.

## Siguiente incremento recomendado

Primero revisar y aceptar la Fase 2. Después crear una rama desde `b567b6d` para
un incremento pequeño de caracterización y contratos, no una reescritura:

1. actualizar ADR-0002 al estado Resolve-only actual;
2. caracterizar con tests puros el límite entre Tauri y
   `transcription-engine`;
3. definir entradas/resultados serializables y progreso/cancelación sin mover
   todavía el código de producción;
4. modelar por separado snapshot, plan, validación y aplicación no destructiva
   en Resolve;
5. clasificar cada operación propuesta como soportada, parcialmente soportada,
   no soportada o pendiente de prueba real.

El smoke test real de Resolve debe ser un incremento independiente y guiado:
proyecto desechable, launcher generado con autorización, conexión sólo por
localhost, lectura de proyecto/timeline, exportación de audio, modelo pequeño
con licencia/tamaño informados, inserción heredada y comprobación de restauración
del estado.

## Restricciones que deben mantenerse

- No hacer push, PR, force-push ni rebase destructivo sin solicitud explícita.
- No modificar `origin/main` ni `main`.
- No instalar dependencias, launcher o producto fuera del workspace sin
  autorización explícita.
- No tocar proyectos de producción de Resolve.
- Tratar fallos de pruebas como hallazgos; no ocultarlos con cambios funcionales.
- Preservar los documentos históricos de Fase 0 y Fase 1 aunque mencionen
  superficies retiradas.

## Prompt breve para la próxima sesión

> Continúa desde `docs/SESSION-HANDOFF.md`. Verifica primero rama, HEAD y árbol
> limpio. No hagas push, PR, instalaciones ni cambios fuera del workspace. Lee
> la evidencia de Fase 2 y propón/implementa el siguiente incremento acotado sin
> modificar la API Lua de Resolve ni inventar métodos no documentados.
