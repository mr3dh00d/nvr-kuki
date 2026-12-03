---
description: "Task list for 002-soporte-h265"
---

# Tasks: Soporte de cámaras con video H.265

**Input**: Design documents from `/specs/002-soporte-h265/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: obligatorios (constitución V, TDD). Cada test se ve fallar antes de su implementación y la falla se
registra en `tdd/cycle-log.md`. Los ids `[Axx]`/`[Uxx]` remiten a `tdd/test-list.md`.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [x] T001 Generar `tests/fixtures/video/clip_320x180.h265` con el comando de research R4 (contenedor desechable) y verificar con `file`/tamaño que es Annex-B con VPS/SPS/PPS repetidos
- [x] T002 Vendorizar la última libde265 1.0.x estable en `third_party/libde265/` (solo `libde265/` fuente + `COPYING` + `README` de versión), sin encoder/herramientas
- [x] T003 Crear `crates/libde265-sys` (workspace member): `build.rs` con `cc` (C++11, `x86/*.cc` con `-msse4.1`, `config.h` mínimo generado), FFI de research R3, y un test de humo `decoder_can_be_created_and_freed`; compila en Docker para Linux y `x86_64-pc-windows-gnu` con `--locked` sin paquetes nuevos en `Cargo.lock`
- [x] T004 Aviso de licencia LGPL-3.0 de libde265 en `README.md` y justificación de dependencia en el plan (ya escrita)

## Phase 2: Foundational (bloquea las historias)

- [x] T005 [P] Tests [U1] [U2] [U3] [U4] [U5] [U6] [U7] [U8] [U9] [U10] [U11] del despaquetizador en `crates/nvr-domain/src/h265_rtp.rs`, luego `H265Depacketizer` (contracts/h265-rtp.md)
- [x] T006 [P] Tests [U21] [U22] de YUV 4:2:0 → RGBA, luego la conversión en `crates/nvr-infra/src/h265.rs`
- [x] T007 Tests de integración [U23] [U24] [U25] en `tests/integration/h265_decode.rs`, luego `De265Decoder` (implementa `FrameDecoder`) en `crates/nvr-infra/src/h265.rs`
- [x] T008 Tests de integración [U26] [U27] (servidor RTSP falso que sirve el fixture como RTP H.265) en `tests/integration/`, luego la pista `h265` en `crates/nvr-infra/src/rtsp.rs` (PLAY crudo + `H265Depacketizer`) y `VideoStream::codec()` (contracts/video-ports.md)
- [x] T009 Test [U29] del cálculo de % de CPU, luego el prototipo `crates/nvr-infra/examples/h265_probe.rs` (research R6); build `h265-probe.exe` para Windows y entregarlo al usuario (checkpoint de medición, quickstart §1)

## Phase 3: User Story 1 - Ver en vivo una cámara H.265 (P1) 🎯 MVP

**Goal**: la Yoosee H.265 se agrega y se ve en la cuadrícula y ampliada.

**Independent Test**: agregar por IP una cámara solo H.265 y verla en vivo (A1–A6).

- [x] T010 [P] [US1] Tests [U12] y luego `Codec::H265` con persistencia `"h265"` en `crates/nvr-domain/src/camera.rs` y `store.rs` (data-model.md Codec)
- [x] T011 [US1] Tests [U16] [U17] [U18] [U19] y luego `DecoderFactory` y `VideoStream::codec()` en `crates/nvr-domain/src/ports.rs`, sesión que elige decodificador por el códec del stream en `session.rs`
- [x] T012 [US1] Tests [U13] [U15] y luego selección de perfiles que acepta H.265 en `crates/nvr-domain/src/onvif.rs` (data-model.md Selección)
- [x] T013 [US1] Test [U20] y luego el plan B guarda el códec del stream en `crates/nvr-domain/src/probe.rs`
- [x] T014 [US1] Test [U28] y luego la fábrica de decodificadores (H.264/H.265) en `crates/nvr-app` (`main.rs`, `screens/grid.rs`)
- [x] T015 [US1] Tests de aceptación [A1] [A2] [A3] [A4] [A5] [A6] [A10] [A11] [A12] [A13] en `tests/acceptance/us5_h265.rs`

## Phase 4: User Story 2 - El equipo antiguo sigue respondiendo (P2)

- [x] T016 [US2] Test de aceptación [A7] (degradación por carga con una cámara H.265) en `tests/acceptance/us5_h265.rs`; si falla, ajustar `session.rs`
- [x] T017 [US2] Medición con el prototipo en el PC de la familia (quickstart §1) registrada en `research.md` R6 (requiere al usuario)

## Phase 5: User Story 3 - Preferir el formato más liviano (P3)

- [x] T018 [US3] Tests [U14] y de aceptación [A8] [A9], luego la preferencia H.264 a igual resolución en `crates/nvr-domain/src/onvif.rs`

## Phase 6: Polish

- [x] T019 Mutación de `h265_rtp.rs`, `onvif.rs`, `session.rs`, `probe.rs`, `camera.rs` (≥ 80 %, sin `MISSED` nuevos sin justificar) y de `nvr-infra/src/h265.rs` con `--test-workspace=true`
- [x] T020 Suite, lint, build release; tamaño del `.exe` < 15 MB (SC-005) registrado en `research.md` R7
- [x] T021 Actualizar `CLAUDE.md` (stack: libde265) y `README.md`
- [ ] T022 Release v1.1.0 en GitHub con `nvr-kuki.exe`, `h265-probe.exe` y sus `.sha256`
- [ ] T023 Escenarios manuales de `quickstart.md` §2 en Windows con la Yoosee (requiere al usuario)

## Dependencies & Execution Order

- Setup (T001–T004) → Foundational (T005–T009) → US1 (T010–T015) → US2 (T016–T017) y US3 (T018) → Polish.
- T005 y T006 son independientes ([P]); T007 depende de T003 y T006; T008 de T005 y T007; T009 de T008.
- T017 y T023 dependen del usuario en Windows; no bloquean la release (se registran como pendientes).
- Todos los comandos cargo se corren de a uno (volumen `/target` compartido).

## Parallel Example: Foundational

T005 (dominio puro) y T006 (conversión de color) tocan archivos distintos; sus tests se pueden escribir en paralelo,
pero los `cargo test` se corren en serie.

## Implementation Strategy

MVP = US1: con T001–T015 la Yoosee funciona. El prototipo (T009) se entrega antes para medir en paralelo; si no
cumple, se replantea el decodificador detrás de `FrameDecoder` sin tocar dominio.
