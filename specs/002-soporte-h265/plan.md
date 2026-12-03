# Implementation Plan: Soporte de cámaras con video H.265

**Branch**: `002-soporte-h265` | **Date**: 2026-12-03 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/002-soporte-h265/spec.md`

## Summary

Agregar H.265 junto a H.264 sin transcodificar. `retina` (cliente RTSP) no despaquetiza H.265, pero permite hacer
SETUP/PLAY de esa pista y entrega los paquetes RTP crudos: el **despaquetizador RFC 7798** se escribe como código
puro en el dominio y entrega unidades de acceso Annex-B. Las decodifica **libde265** (C++, LGPL-3.0), vendorizada y
compilada estáticamente dentro del `.exe` con el crate `cc` (ya en el árbol), detrás del puerto `FrameDecoder` que
ya existe. El decodificador se elige **por el códec que anuncia el stream al abrirse**, no por el guardado, así una
cámara que cambia de códec sigue funcionando. La selección de perfiles acepta H.264 y H.265 y prefiere H.264 a igual
resolución. Antes de cablear todo se entrega un **prototipo** (`h265-probe.exe`, ejemplo de `nvr-infra` que usa los
mismos adaptadores) para que el agente en el PC Windows mida CPU y fps contra la cámara real.

## Technical Context

**Language/Version**: Rust 1.77.2 (fijado por Windows 7, sin cambio); C++11 para libde265 (mingw-w64 posix, libstdc++ estática como en v1)

**Primary Dependencies**: las de v1 + **libde265 1.0.x vendorizada** en `third_party/libde265/` (fuente oficial, LGPL-3.0) compilada por un crate nuevo del workspace `crates/libde265-sys` con `cc` 1.12 (ya en `Cargo.lock`, no agrega paquetes). Sin ffmpeg (decisión del usuario).

**Storage**: `cameras.json` de v1; el campo `codec` acepta además `"h265"` (compatibilidad hacia atrás: `"h264"` sigue igual)

**Testing**: `cargo test` en Docker (perfil TDD de v1); fixture nuevo `tests/fixtures/video/clip_320x180.h265` (Annex-B, generado una vez con ffmpeg/x265 en un contenedor desechable; comando en research R4); servidor RTSP falso en loopback para H.265

**Target Platform**: Windows 7 SP1 / 8 / 8.1 / 10 x86_64 (`x86_64-pc-windows-gnu`); Linux en Docker para tests

**Project Type**: desktop-app (workspace Rust existente)

**Performance Goals**: SC-002/SC-003 en el PC de la familia: ≥ 10 fps en la cuadrícula con la cámara H.265 (calidad reducida) y ≤ 50 % de CPU; se miden con el prototipo antes de cablear

**Constraints**: un solo `.exe` < 15 MB (hoy 4,9 MB; libde265 suma ~1–1,5 MB); sin internet; sin transcodificar; libde265 sin hilos propios (cada cámara ya decodifica en su hilo)

**Scale/Scope**: hasta 16 cámaras como en v1; una cámara H.265 real (Yoosee, `/onvif1` principal y `/onvif2` reducida)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principio | Estado | Nota |
|---|---|---|
| I. Liviano y local | ✅ con justificación | Dependencia nueva libde265 (≈1–1,5 MB, C++), justificada: única forma de ver la cámara H.265 de la familia; elegida por el usuario frente a ffmpeg (más pesado). Sin runtime externo, sin red, sin telemetría. |
| II. Windows 7/8/10 | ✅ | libde265 es C++11 portable, sin APIs de Windows 10; se compila con el mismo mingw y libstdc++ estática. Las rutas SSE se eligen en tiempo de ejecución (CPUs sin SSE4.1 usan C puro). Verificación: build en Docker + prototipo en el PC real. |
| III. Credenciales y red | ✅ | Sin cambios: mismas credenciales, mismo guardia LAN, nada de contraseñas en URIs/logs. |
| IV. Video sin transcodificar | ✅ | Solo se decodifica para mostrar. ffmpeg no se usa. El alcance v1 ("rechazar H.265") se amplía por esta spec. |
| V. TDD | ✅ | Despaquetizador RFC 7798 y selección de perfiles en el dominio puro (mutación ≥ 80 %); adaptador libde265 con test de integración contra el fixture; servidor RTSP falso H.265. |
| VI. Docker | ✅ | libde265 se compila dentro de la imagen existente (g++ nativo para tests Linux, mingw para Windows). El fixture se genera una vez en un contenedor desechable. |

Licencia: libde265 es LGPL-3.0 y se enlaza estáticamente en un ejecutable MIT. Se cumple publicando el código
fuente completo del proyecto (permite volver a enlazar) y agregando `third_party/libde265/COPYING` y un aviso en
`README.md`. Uso familiar, repositorio propio.

## Project Structure

### Documentation (this feature)

```text
specs/002-soporte-h265/
├── plan.md              # Este archivo
├── research.md          # Fase 0
├── data-model.md        # Fase 1
├── quickstart.md        # Fase 1
├── contracts/
│   ├── video-ports.md   # Cambios en VideoStream / FrameDecoder / SessionEnv
│   └── h265-rtp.md      # Despaquetizado RFC 7798 y selección de perfiles
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
third_party/libde265/           # fuente vendorizada (LGPL-3.0) + COPYING
crates/
├── libde265-sys/               # NUEVO: build.rs (cc) + FFI mínima (decoder new/push/decode/picture/free)
├── nvr-domain/src/
│   ├── camera.rs               # Codec::H265; serialización "h265"
│   ├── h265_rtp.rs             # NUEVO: despaquetizador RFC 7798 (puro)
│   ├── onvif.rs                # selección de perfiles H.264/H.265
│   ├── probe.rs                # plan B: el códec sale del stream abierto
│   ├── ports.rs                # VideoStream::codec(), DecoderFactory
│   └── session.rs              # decodificador elegido por el códec del stream
├── nvr-infra/
│   ├── src/rtsp.rs             # pista h265: PLAY crudo + h265_rtp
│   ├── src/h265.rs             # NUEVO: FrameDecoder con libde265 + YUV420→RGBA
│   └── examples/h265_probe.rs  # NUEVO: prototipo para el PC Windows (CPU y fps)
└── nvr-app/src/main.rs         # fábrica de decodificadores por códec
tests/
├── fixtures/video/clip_320x180.h265
├── integration/h265_decode.rs  # NUEVO
└── acceptance/us5_h265.rs      # NUEVO
```

**Structure Decision**: se mantiene el workspace de v1. Lo puro (RFC 7798, selección) va al dominio para TDD y
mutación; la FFI aislada en `libde265-sys` para que `nvr-infra` no tenga `unsafe` disperso.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| Dependencia C++ nueva (libde265) | Ver la cámara H.265 de la familia | ffmpeg: más pesado y opcional por constitución; decodificador Rust puro: no existe uno maduro; HEVC por hardware: no existe en Windows 7 |
| Despaquetizador propio | `retina` 0.4 no soporta H.265 | Esperar soporte upstream: sin fecha; cambiar de cliente RTSP: rompe v1 |
