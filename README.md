# Auto-Davinci-Creator

Aplicación editorial local para Windows x64 y DaVinci Resolve. Explora el Media Pool, ejecuta análisis reanudables, propone highlights explicables y prepara secuencias narrativas; también genera, edita e inserta subtítulos. React se comunica con Tauri por IPC, el análisis vive en crates Rust locales y solo el backend accede al puente Lua de Resolve por HTTP loopback.

## Alcance

- Host único: DaVinci Resolve.
- Plataforma de distribución: Windows x64.
- Entrada: timelines y activos seleccionados desde el Media Pool.
- Análisis local persistente: transcripción, diarización, scoring de highlights y trabajos cancelables/reanudables.
- Revisión editorial: aprobación/rechazo de candidatos y planificación determinista por arquetipo en español.
- Salida actual: documentos locales, SRT/TXT y escritura de subtítulos mediante el puente Lua existente.
- La secuencia se revisa y persiste, pero todavía no se escribe en una timeline; esa aplicación pertenece a la Fase 7.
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

La referencia del puente está en [Resolve-Integration/README.md](Resolve-Integration/README.md). La auditoría y las decisiones del fork están en [docs](docs).

## Licencia

El código se distribuye bajo MIT. Los modelos descargables conservan sus licencias individuales; revise la atribución y las restricciones de uso antes de distribuir pesos.
