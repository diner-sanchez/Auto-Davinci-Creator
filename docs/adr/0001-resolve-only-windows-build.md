# ADR-0001: orientar el producto futuro a Resolve en Windows x64

- Estado: implementado en Fase 2
- Fecha: 2026-08-06

## Contexto

La especificación del fork busca una aplicación local Windows x64 para DaVinci Resolve. La línea base también contiene macOS/Linux, standalone, CLI y Adobe. Estas superficies comparten motor, UI, tipos, recursos y pasos de build, por lo que retirarlas en fase 0 impediría auditar dependencias y regresiones.

## Decisión

El producto produce un artefacto Windows x64 Resolve-only. La retirada sigue una matriz de imports, comandos, eventos, recursos, configuraciones Tauri, instalador y scripts.

El build objetivo deberá:

- fijar y comprobar Rust MSVC, VS Build Tools 2022 (o CMake compatible con VS 2026), LLVM y Vulkan SDK;
- aprovisionar el sidecar FFmpeg de forma verificable;
- desacoplar Adobe de `beforeBuildCommand` antes de eliminarlo;
- retirar hooks, permisos, puertos y recursos de superficies eliminadas;
- conservar el motor local y el bridge Resolve detrás de contratos explícitos.

## Consecuencias

Se retiraron CLI, entrada standalone, Adobe CEP y empaquetado macOS/Linux. El motor local, documentos de transcript y bridge Resolve se conservaron. Las referencias históricas permanecen únicamente en los informes de Fase 0/1 y en la especificación que documenta la transición.
