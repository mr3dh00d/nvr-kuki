# Implementation Plan: Descubrimiento de cámaras y vista en vivo

**Branch**: `001-camaras-descubrimiento-vista-vivo` | **Date**: 2026-12-02 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-camaras-descubrimiento-vista-vivo/spec.md`

## Summary

App de escritorio nativa (un solo `.exe`) que busca cámaras ONVIF en la LAN, pide y valida usuario/contraseña
por cámara, las guarda con la contraseña cifrada (DPAPI) y muestra el video en vivo de todas en una cuadrícula.
Enfoque: workspace Rust con un **dominio puro** (protocolo ONVIF mínimo propio, máquina de estados de cámara,
almacén, layout) detrás de puertos, una capa de infraestructura (UDP, HTTP, RTSP con `retina`, decodificación
H.264 con `openh264` estático, DPAPI) y una UI **egui/eframe**. Toolchain **Rust 1.77.2** (última con soporte
oficial de Windows 7) compilado en Docker con mingw. El video no se recodifica ni se graba (solo H.264 en v1).
Detalles y alternativas en [research.md](./research.md).

## Technical Context

**Language/Version**: Rust 1.77.2 fijado (`rust-toolchain.toml`); edición 2021; `Cargo.lock` versionado y `--locked`.

**Primary Dependencies**: `eframe`/`egui` (glow, línea con MSRV ≤ 1.77, a confirmar en T001), `retina` + `tokio`
(RTSP), `openh264` (decodificación H.264, enlazado estático), `quick-xml`, `ureq`, `sha1`, `serde`/`serde_json`,
`windows-sys` (DPAPI), `log`, `if-addrs` (enumerar interfaces IPv4 para sondear cada una, research R3: la std no lo permite; elegido por el usuario el 2026-12-03 frente a solo la interfaz principal o una llamada propia a `GetAdaptersAddresses`). `futures` 0.3 como dependencia directa de `nvr-infra` solo para leer el stream de `retina` (`StreamExt`); ya estaba en el árbol vía `retina`, no agrega crates. Plan B RTSP (FR-021): amplía el alcance de v1 (constitución IV dice "cámaras ONVIF") a cámaras con solo RTSP; justificado por el usuario el 2026-12-03 (su cámara Yoosee no tiene ONVIF visible); no agrega dependencias ni transcodifica. `http-auth` 0.1 como dependencia directa de `nvr-domain` para calcular la respuesta HTTP Digest de las llamadas SOAP (cálculo puro, sin red); es la misma librería que `retina` usa para el Digest de RTSP, ya estaba en el árbol y no agrega crates. Cada una con MSRV ≤ 1.77 verificado en T001.

**Storage**: archivo `cameras.json` en `%APPDATA%\nvr-kuki\` con contraseñas protegidas por DPAPI
([contrato](./contracts/config-file.md)).

**Testing**: `cargo test` en Docker; tests de aceptación sobre los casos de uso del dominio; integración con
servidor ONVIF/RTSP falso; `cargo-mutants` sobre `nvr-domain` (≥ 80 %). Validación en Windows 7 por
[quickstart](./quickstart.md).

**Target Platform**: Windows 7 SP1, 8, 8.1 y 10 (x86_64). Desarrollo y tests en Linux/Docker, compilación cruzada
`x86_64-pc-windows-gnu`. i686 (32 bits) queda como extensión futura si el equipo del suegro lo requiere.

**Project Type**: desktop-app (workspace de 3 crates).

**Performance Goals**: 8 cámaras a 640×360 y ≤15 fps en un CPU de doble núcleo de ~10 años sin congelar la UI
(SC-004); descubrimiento < 15 s (SC-002); primera imagen < 10 s (SC-003).

**Constraints**: un solo ejecutable (≲ 15 MB objetivo, a medir); sin internet ni navegador; sin ffmpeg; sin APIs
de Windows > 7 (excepto detrás de comprobación en tiempo de ejecución); RAM objetivo ≲ 200 MB con 8 cámaras.

**Scale/Scope**: 1–8 cámaras típicas, máximo 16; un usuario; ~4 pantallas (bienvenida, búsqueda, credenciales, cuadrícula).

## Constitution Check

*GATE: debe pasar antes de Phase 0. Re-evaluado tras Phase 1.*

| Principio | Estado | Evidencia |
|---|---|---|
| I. Liviano y local | ✅ Pasa | Un exe, sin navegador/WebView; sin red externa ni telemetría (FR-019). Peso y RAM con objetivos medibles en el quickstart. |
| II. Windows 7/8/10 | ⚠️ Pasa con riesgo controlado | Toolchain 1.77.2 + egui; **T001 es un spike bloqueante** que valida compilación y arranque en Win7 y el modo compatible (Mesa) antes de cualquier lógica. Plan B documentado (R1). |
| III. Credenciales y red protegidas | ✅ Pasa | DPAPI; tipo `Password` redactado; URLs RTSP sin credenciales; descubrimiento solo LAN (filtro de IP); sin credenciales por defecto. |
| IV. Video sin transcodificar | ✅ Pasa | Solo se decodifica para mostrar; sin recodificar ni grabar; ffmpeg no se usa. |
| V. Test-First / TDD | ✅ Pasa | Dominio puro tras puertos (`contracts/domain-ports.md`); mocks solo en límites; `cargo-mutants` ≥ 80 % en el dominio. |
| VI. Docker | ✅ Pasa | `Dockerfile` + `compose.yaml` con servicios `dev` y `build`; sin Rust en el host. |

**Tras el diseño (Phase 1)**: sin violaciones nuevas. Se registra en *Complexity Tracking* la única decisión que
roza la constitución (toolchain antiguo).

## Project Structure

### Documentation (this feature)

```text
specs/001-camaras-descubrimiento-vista-vivo/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── config-file.md
│   ├── onvif-usage.md
│   └── domain-ports.md
├── checklists/requirements.md
└── tasks.md             # lo crea /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml                    # workspace
rust-toolchain.toml           # 1.77.2 + target x86_64-pc-windows-gnu
Dockerfile                    # rust:1.77.2 + mingw-w64 + nasm + g++-mingw-w64
compose.yaml                  # servicios: dev (tests), build (cross a Windows); código montado como volumen
crates/
├── nvr-domain/               # PURO: sin egui, tokio ni red
│   └── src/
│       ├── discovery.rs      # Probe, parseo de ProbeMatches, filtro LAN, deduplicación
│       ├── onvif.rs          # SOAP: construcción/parseo, UsernameToken, perfiles, errores
│       ├── camera.rs         # DiscoveredCamera, SavedCamera, Credentials, Password
│       ├── session.rs        # CameraSession: estados, reintentos con jitter
│       ├── store.rs          # carga/guardado, límite 16, archivo dañado
│       ├── layout.rs         # grid_for
│       └── ports.rs          # traits (contracts/domain-ports.md)
├── nvr-infra/                # adaptadores
│   └── src/                  # udp.rs, http.rs, rtsp.rs (retina), h264.rs (openh264), dpapi.rs, fs.rs, logging.rs
└── nvr-app/                  # egui + main
    └── src/                  # main.rs, app.rs, screens/{welcome,search,credentials,grid}.rs, frames.rs (buzón de último cuadro)
tests/
├── acceptance/               # un test por criterio de aceptación, sobre los casos de uso
├── integration/              # servidor ONVIF/RTSP falso + infra real sobre loopback
└── fixtures/                 # respuestas SOAP de ejemplo, clip H.264 corto
```

**Structure Decision**: workspace de tres crates. El dominio no depende de nada de plataforma (constitución V) y es
el único objetivo de mutation testing; la infraestructura concentra todo lo que toca Windows, la red o C/C++;
la UI solo presenta estados.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Toolchain Rust antiguo (1.77.2) que limita las versiones de dependencias | Es la última versión con soporte oficial de Windows 7 (principio II, no negociable) | Rust reciente deja de arrancar en Win7; el target `win7-windows-*` es nivel 3 y exige nightly + `build-std` (queda como plan B) |
| Cliente ONVIF propio en vez de una librería | Las librerías Rust existentes son embrionarias y arriesgan MSRV; el subconjunto necesario es pequeño y testeable al 100 % | Adoptar una librería inmadura traería código sin tests propios y posible incompatibilidad con 1.77 |
| Dependencia de C/C++ (`openh264`) compilada desde fuente | No existe un decodificador H.264 en Rust puro suficientemente maduro y ffmpeg no puede ser requisito (IV) | Media Foundation no es multiplataforma para tests y falta en ediciones "N" de Win7 |
