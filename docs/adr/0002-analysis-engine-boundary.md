# ADR-0002: separar el motor de análisis de las integraciones de host

- Estado: propuesto
- Fecha: 2026-08-06

## Contexto

Transcripción, diarización, traducción, formateo, caché y modelos viven en crates reutilizables, pero el ejecutable Tauri coordina a la vez UI, CLI, Resolve, Adobe, actualizador y ciclo de vida. Esto dificulta probar el motor sin sidecars e integraciones, y hace que el build de una superficie arrastre a las demás.

## Decisión propuesta

Definir un límite de motor independiente con entradas serializables, progreso/cancelación y resultados tipados. El motor no conocerá Tauri, Resolve, Adobe ni rutas de UI. Adaptadores externos resolverán archivos, consentimiento de red, eventos y escritura en el host.

El contrato distinguirá explícitamente:

- análisis completamente local;
- descarga de artefactos con licencia/tamaño/URL visibles;
- traducción remota opcional con consentimiento;
- plan de edición puro, validación contra snapshot de Resolve y aplicación no destructiva separada.

## Consecuencias

Permitirá pruebas unitarias del análisis y un build Resolve-only más pequeño. Requiere migración incremental: no se moverá código hasta contar con tests de caracterización y con el sidecar/build Windows reproducible.
