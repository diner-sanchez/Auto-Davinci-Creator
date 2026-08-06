# ADR-0001: orientar el producto futuro a Resolve en Windows x64

- Estado: aceptado como dirección; implementación diferida
- Fecha: 2026-08-06

## Contexto

La especificación del fork busca una aplicación local Windows x64 para DaVinci Resolve. La línea base también contiene macOS/Linux, standalone, CLI y Adobe. Estas superficies comparten motor, UI, tipos, recursos y pasos de build, por lo que retirarlas en fase 0 impediría auditar dependencias y regresiones.

## Decisión

El próximo cambio funcional podrá producir un artefacto Windows x64 Resolve-only, pero esta fase no elimina superficies. La retirada seguirá una matriz de imports, comandos, eventos, recursos, configuraciones Tauri, instalador y scripts. `main` permanece intacta; los cambios pasan por `develop` y ramas de trabajo.

El build objetivo deberá:

- fijar y comprobar Rust MSVC, VS Build Tools 2022 (o CMake compatible con VS 2026), LLVM y Vulkan SDK;
- aprovisionar el sidecar FFmpeg de forma verificable;
- desacoplar Adobe de `beforeBuildCommand` antes de eliminarlo;
- retirar hooks, permisos, puertos y recursos de superficies eliminadas;
- conservar el motor local y el bridge Resolve detrás de contratos explícitos.

## Consecuencias

Se reduce alcance futuro sin confundir “no usado por Resolve” con “no compartido”. Temporalmente se mantiene deuda multiplataforma y multiintegración. La decisión de eliminar CLI/standalone/Adobe exige un incremento separado y pruebas de equivalencia del motor.
