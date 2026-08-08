# Auto-Davinci-Creator

Aplicación editorial local para Windows x64 y DaVinci Resolve. Explora el Media Pool, ejecuta análisis reanudables, propone highlights explicables y prepara secuencias narrativas; también genera, edita e inserta subtítulos. React se comunica con Tauri por IPC, el análisis vive en crates Rust locales y solo el backend accede al puente Lua de Resolve por HTTP loopback.

## Alcance

- Host único: DaVinci Resolve.
- Plataforma de distribución: Windows x64.
- Entrada: timelines y activos seleccionados desde el Media Pool.
- Análisis local persistente: transcripción, diarización, scoring de highlights y trabajos cancelables/reanudables.
- Revisión editorial: aprobación/rechazo de candidatos y planificación determinista por arquetipo en español.
- Salida actual: documentos locales, SRT/TXT, subtítulos y primeros montajes no destructivos.
- La Fase 7 crea una timeline nueva o duplica la seleccionada, verifica rangos y marcadores en Resolve y revierte cualquier escritura parcial.
- Sin CLI, modo standalone, Adobe CEP ni paquetes para otras plataformas.

## Desarrollo

Los comandos se ejecutan desde `AutoSubs-App`:

```powershell
npm ci
npm run build:web
npm run dev:win
```

Para una compilación nativa reproducible consulte [CONTRIBUTING.md](CONTRIBUTING.md). `npm run setup-resolve` escribe un launcher en el perfil de Resolve y no debe ejecutarse sobre una instalación real sin consentimiento explícito.

## Arquitectura

```text
React -> Tauri IPC -> Rust -> crates locales de análisis
                    -> HTTP 127.0.0.1:56002 -> Lua -> DaVinci Resolve
```

La referencia del puente está en [Resolve-Integration/README.md](Resolve-Integration/README.md). El índice y la evidencia de las Fases 1–7 están en [docs/phase-index.md](docs/phase-index.md).

## Licencia

El código se distribuye bajo MIT. Los modelos descargables conservan sus licencias individuales; revise la atribución y las restricciones de uso antes de distribuir pesos.
