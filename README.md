# Auto-Davinci-Creator

Aplicación local Windows x64 para generar, editar e insertar subtítulos en DaVinci Resolve. El producto usa React + Tauri, ejecuta transcripción y diarización localmente y se comunica con Resolve mediante HTTP loopback en `127.0.0.1:56002`.

## Alcance

- Host único: DaVinci Resolve.
- Plataforma de distribución: Windows x64.
- Entrada de audio: pistas de la timeline activa.
- Salida: documentos locales, SRT/TXT y escritura de subtítulos mediante el puente Lua existente.
- Sin CLI, modo standalone, Adobe CEP ni paquetes macOS/Linux.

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
React -> Tauri IPC -> Rust -> HTTP 127.0.0.1:56002 -> Lua -> DaVinci Resolve
                    -> crates locales de transcripción/diarización
```

La referencia del puente está en [Resolve-Integration/README.md](Resolve-Integration/README.md). La auditoría y las decisiones del fork están en [docs](docs).

## Licencia

El código se distribuye bajo MIT. Los modelos descargables conservan sus licencias individuales; revise la atribución y las restricciones de uso antes de distribuir pesos.
