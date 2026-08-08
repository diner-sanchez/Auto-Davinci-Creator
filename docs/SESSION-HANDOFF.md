# Handoff de sesión — PoliticCreatorPro / AutoSubs

Última actualización: 2026-08-08 (`America/Bogota`)

## Punto exacto de reanudación

- Workspace: `D:\Code\PoliticCreatorPro`
- Rama: `feature/subtitulos-ux-hardening`
- Base solicitada: `9efb636` — `feat: stabilize phase 7 editorial workflow`
- Línea base original: `15eddb9` (`main`, `origin/main`, `upstream/main`)
- Alcance soportado: Windows x64 + DaVinci Resolve exclusivamente
- No se hizo push, PR, merge a `main` ni instalación del producto

La integración final de esta rama cierra la Fase 7. El índice y la evidencia
canónica están en [phase-index.md](phase-index.md) y
[phase-7/test-evidence.md](phase-7/test-evidence.md).

## Fases acumuladas

| Fase | Resultado | Commit de base |
|---:|---|---|
| 1 | Build Windows reproducible e instalador NSIS unsigned | `68b280a` |
| 2 | Producto exclusivo Windows x64 + Resolve | `b567b6d` |
| 3 | Explorador de Media Pool y timelines | `7f76e37` |
| 4 | Pipeline de análisis reanudable | `169b3d6` |
| 5 | Highlights explicables y revisión persistente | `3932828`–`e85c8cb` |
| 6 | Arquetipos y secuenciación determinista | `500c214` |
| 7 | Escritura transaccional y trazable en timelines | `9efb636` + cierre actual |

## Arquitectura vigente

```text
React/TypeScript -> Tauri IPC -> Rust -> crates locales de análisis
                                  -> resolve_bridge.rs
                                  -> HTTP 127.0.0.1:56002
                                  -> autosubs_core.lua
                                  -> DaVinci Resolve
```

El frontend no llama al servidor Lua. Fase 7 hace preflight puro en Rust,
recalcula el token al confirmar y sólo persiste un `TimelineWriteRecord` cuando
Lua devuelve evidencia completa verificada.

## Cierre de Fase 7

- El frame rate queda ligado al timeline analizado y se rechazan planes
  obsoletos o rangos que exceden el medio fuente.
- `NEW` crea una timeline y `DUPLICATE` sólo duplica la timeline asociada al
  trabajo.
- Lua resuelve los medios antes de mutar, comprueba In/Out, posición y
  marcadores después de cada inserción.
- Cualquier fallo restaura la timeline anterior y elimina el destino parcial;
  si Resolve impide borrarlo, lo renombra `[INCOMPLETO]`.
- El recibo conserva IDs y frames por clip, token, revisión y fecha de
  publicación.
- No se añadieron cadenas visibles; las ocho locales siguen sincronizadas.

## Verificación

- `npm run test:sequencing`: 11 comandos, 11 capacidades, 8 locales.
- `npm run test:analysis`: 21 comandos, un evento, 8 locales.
- `npm run test:media-explorer`: 4 endpoints, 8 locales.
- `npm run test:windows-installer`: contrato Windows correcto.
- `cargo test -p timeline-engine -p analysis-engine`: 20 pruebas correctas.
- `npm run build:win`: correcto; binario release y NSIS generados.
- Smoke Resolve: `scripts/resolve-phase-7-smoke.lua` cubre `NEW`,
  `DUPLICATE` y rollback en un proyecto desechable; el resultado exacto queda
  registrado en la evidencia de Fase 7.

## Advertencias y límites conocidos

1. Persisten warnings históricos de Tailwind/CSS, chunk web, lifetimes Rust y
   bundling Tauri unsigned; no bloquean el build.
2. La selección manual de pistas editoriales queda fuera de Fase 7.
3. No se ejecutó el instalador generado.
4. Los documentos de Fases 0–1 son históricos y no deben reinterpretarse como
   superficies actualmente soportadas.

## Siguiente incremento

La Fase 8 es análisis multimodal avanzado. Antes de ampliarla:

1. verificar rama, HEAD y árbol limpio;
2. leer `AGENTS.md`, [phase-index.md](phase-index.md) y este handoff;
3. preservar la transacción de Fase 7 y el contrato Lua documentado;
4. contrastar cualquier nueva API con la documentación instalada de Resolve;
5. mantener sincronizadas las ocho locales ante cambios visibles.

No reintroducir CLI, standalone, Adobe CEP, macOS ni Linux. No ejecutar
`npm run setup-resolve` sin autorización explícita.
