---
feature: 002-soporte-h265
loop: outside-in
profile: .specify/memory/tdd-profile.md
spec_criteria: 9
planned_at: 101cf9d
updated_at: 101cf9d
suite_baseline: green
---

# Test List: Soporte de cámaras con video H.265

**Trazas**: `US1.2` = historia 1, escenario 2 de `spec.md`; `FR-nnn`/`SC-nnn` de `spec.md`; `EC-n` = n-ésimo
caso borde de `spec.md` (EC-1 otro formato, EC-2 datos dañados, EC-3 cambio de códec, EC-4 4K, EC-5 archivo de v1).

**Punto de entrada de aceptación**: los casos de uso del dominio (`add_camera`, `CameraSession`) con dobles solo en
los límites (red, cámara, reloj) y el **decodificador H.265 real** (`De265Decoder`) alimentado con el fixture, igual
que v1. El render egui se valida con el quickstart.

## Outer loop: acceptance behaviors

Tests en `tests/acceptance/us5_h265.rs`.

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| A1 | Una cámara sin ONVIF cuyo `/onvif1` y `/onvif2` son H.265 se agrega por IP y queda guardada con códec H.265 | US1.1, FR-001 | example | PENDING | |
| A2 | Una cámara ONVIF con solo perfiles H.265 se agrega (grid = menor, full = mayor) | US1.1, FR-001 | example | PENDING | |
| A3 | Una sesión sobre un stream H.265 (fixture) pasa a `Live` y entrega cuadros RGBA del tamaño del video | US1.2, FR-002 | example | PENDING | |
| A4 | Ampliar una cámara H.265 abre su `full_uri` y entrega cuadros | US1.3, FR-002 | example | PENDING | |
| A5 | Una cámara H.264 y una H.265 en vivo a la vez; el fallo de una no afecta a la otra | US1.4, FR-002 | example | PENDING | |
| A6 | Una cámara H.265 que pierde señal pasa a `NoSignal` y se reconecta sola con un decodificador nuevo | US1.5, FR-002, SC-006 | example | PENDING | |
| A7 | Con carga, una cámara H.265 baja de 15 a 10 fps y el aviso de carga aparece, igual que H.264 | US2.2, FR-006 | example | PENDING | |
| A8 | Cámara con H.264 y H.265 a igual resolución → se guarda H.264 | US3.1, FR-003 | example | PENDING | |
| A9 | Cámara con H.264 solo reducida y H.265 principal → grid H.264 reducida, full H.265 principal | US3.2, FR-003 | example | PENDING | |
| A10 | Una cámara MJPEG sigue rechazada con el mensaje en español | EC-1, FR-007 | example | PENDING | |
| A11 | Un `cameras.json` de v1 (`"codec":"h264"`) se lee y sus cámaras siguen en vivo | EC-5, FR-008 | example | PENDING | |
| A12 | Datos H.265 dañados no cierran la app: la cámara se recupera o queda `NoSignal` y la otra sigue | EC-2, FR-009 | example | PENDING | |
| A13 | Una cámara guardada como H.265 cuyo stream ahora es H.264 se ve con el decodificador H.264 | EC-3, FR-002 | example | PENDING | |

## Inner loop: unit behaviors

### `crates/nvr-domain/src/h265_rtp.rs` (contracts/h265-rtp.md)

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U1 | Una NAL única con marker produce una unidad Annex-B `00 00 00 01`+NAL | FR-002 | example | DONE | `h265_rtp::tests::single_nal_with_marker_yields_one_annex_b_unit` |
| U2 | Un AP (48) se separa en sus NAL, cada una con código de inicio | FR-002 | example | DONE | `h265_rtp::tests::an_aggregation_packet_is_split_into_its_nals` |
| U3 | Un AP con un tamaño que excede el payload se descarta entero | FR-009 | example | DONE | `h265_rtp::tests::an_aggregation_packet_with_an_oversized_length_is_dropped_whole`, `h265_rtp::tests::an_ap_whose_last_size_field_is_cut_short_is_dropped_whole` |
| U4 | Un FU (49) S…E reconstruye la cabecera original (tipo, F, LayerId, TID) y concatena fragmentos | FR-002 | example | DONE | `h265_rtp::tests::fragments_rebuild_the_original_header_and_concatenate`, `h265_rtp::tests::a_single_packet_fragment_with_start_and_end_is_a_whole_nal`, `h265_rtp::tests::a_new_fragment_start_over_an_open_one_drops_the_unit` |
| U5 | Un FU sin inicio descarta la unidad en curso | FR-009 | example | DONE | `h265_rtp::tests::a_fragment_without_start_drops_the_unit_in_progress` |
| U6 | Un salto de secuencia en medio de un FU descarta la unidad | FR-009 | example | DONE | `h265_rtp::tests::a_sequence_gap_inside_a_fragment_drops_the_unit` |
| U7 | Un salto de secuencia fuera de un FU descarta la unidad al cerrarse | FR-009 | example | DONE | `h265_rtp::tests::a_sequence_gap_outside_fragments_drops_the_unit_when_it_closes` |
| U8 | Un cambio de timestamp sin marker cierra la unidad anterior | FR-002 | example | DONE | `h265_rtp::tests::a_timestamp_change_without_marker_closes_the_previous_unit`, `h265_rtp::tests::a_timestamp_change_plus_marker_can_yield_two_units` |
| U9 | PACI (50), tipos 51–63 y payloads < 2 bytes se descartan | FR-009 | example | DONE | `h265_rtp::tests::paci_reserved_types_and_tiny_payloads_are_discarded` |
| U10 | La envoltura 65535 → 0 del número de secuencia no es un salto | FR-002 | example | DONE | `h265_rtp::tests::the_sequence_wrap_from_65535_to_0_is_not_a_gap`, `h265_rtp::tests::consecutive_sequence_numbers_are_not_a_gap` |
| U11 | Una unidad vacía no se emite | FR-002 | example | DONE | `h265_rtp::tests::a_unit_without_nals_is_not_emitted` |

### `crates/nvr-infra/src/h265.rs` (tests en el módulo y en `tests/integration/h265_decode.rs`)

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U21 | YUV 4:2:0 BT.601 rango limitado → RGBA: Y=16 negro, Y=235 blanco, gris neutro, un color conocido; alfa 255 | FR-002 | example | DONE | `h265::tests::limited_range_black_white_and_gray`, `h265::tests::known_color_uses_chroma` |
| U22 | Dimensiones impares usan el croma de la fila/columna correcta sin salirse del buffer | FR-002 | example | DONE | `h265::tests::odd_dimensions_use_the_right_chroma_sample` |
| U23 | `De265Decoder` decodifica el fixture en cuadros 320×180 RGBA | FR-002 | example | DONE | `h265_decode::fixture_decodes_into_320x180_rgba_frames` |
| U24 | `decode_skipping` avanza el decodificador sin producir RGBA, y el siguiente `decode` sigue dando cuadros | FR-006 | example | DONE | `h265_decode::decode_skipping_advances_the_decoder_and_later_frames_still_decode` |
| U25 | Bytes basura dan `DecodeError` u `Ok(None)`, nunca un pánico | FR-009 | example | DONE | `h265_decode::garbage_bytes_never_panic`, `h265_decode::decoder_recovers_after_garbage`; formato no 8-bit 4:2:0: `h265_decode::yuv444_is_rejected_with_decode_error`, `h265_decode::ten_bit_is_rejected_with_decode_error` |

### `crates/nvr-infra/src/rtsp.rs` (tests en `tests/integration/`)

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U26 | Contra un servidor RTSP falso que sirve el fixture como RTP H.265, `open` da `codec() == H265` y unidades que `De265Decoder` decodifica | FR-001, FR-002 | example | DONE | `rtsp_h265::an_h265_track_opens_reports_h265_and_decodes_with_libde265` |
| U27 | Una pista que no es H.264 ni H.265 sigue dando `UnsupportedCodec` | FR-007 | example | DONE | `rtsp_h265::a_track_that_is_neither_h264_nor_h265_is_unsupported` |

### `crates/nvr-infra/examples/h265_probe.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U29 | % de CPU = tiempo de CPU / (tiempo real × núcleos) × 100, en ambos bordes (0 y saturado) | SC-003 | example | DONE | `cpu::tests::a_saturated_machine_is_100_percent`, `cpu::tests::an_idle_process_is_0_percent`, `cpu::tests::one_busy_core_out_of_four_is_25_percent`, `cpu::tests::a_zero_interval_or_zero_cores_gives_0_instead_of_nan` |

### `crates/nvr-domain/src/camera.rs`, `store.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U12 | `"h265"` ↔ `Codec::H265` en lectura y escritura; `"h264"` igual; otro → `Unsupported` | FR-008, FR-001 | example | PENDING | |

### `crates/nvr-domain/src/session.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U16 | Al abrir, la sesión pide a la fábrica el decodificador del `codec()` del stream | FR-002, EC-3 | example | PENDING | |
| U17 | Un códec guardado `Unsupported` sigue siendo terminal sin abrir | FR-007 | example | PENDING | |
| U18 | Una reconexión crea un decodificador nuevo | FR-002 | example | PENDING | |
| U19 | Si la fábrica no tiene decodificador para el códec, la cámara queda `Unsupported` sin reintentos | FR-007 | example | PENDING | |

### `crates/nvr-domain/src/onvif.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U13 | Perfiles solo H.265 se aceptan: grid = menor, full = mayor, códec H.265 | FR-001 | example | PENDING | |
| U14 | A igual resolución se prefiere H.264, en grid y en full (ambos lados del empate) | FR-003 | example | PENDING | |
| U15 | Sin perfiles H.264 ni H.265 → `NoCompatibleStream` | FR-007 | example | PENDING | |

### `crates/nvr-domain/src/probe.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U20 | El plan B guarda el `codec()` del stream principal abierto (H.265 para la Yoosee) | FR-001 | example | PENDING | |

### `crates/nvr-app`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U28 | La fábrica de la app da un decodificador para H.264 y H.265 y error para `Unsupported` | FR-001, FR-007 | example | PENDING | |

## Invariants and edge cases still to place

- EC-4 (4K que no alcanza): cubierto por la degradación existente (A7) y por usar `grid` reducida; se valida en el
  quickstart con la cámara real.

## Out of scope

- Grabación, audio, decodificación por hardware, transcodificación (spec, Assumptions).
- `sprop-vps/sps/pps` fuera de banda (research R1, riesgo aceptado; se revisa si el prototipo falla).

## Verification commands

Copiados de `.specify/memory/tdd-profile.md`:

- Single test: `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" 2>&1); rc=$?; echo "$out" | grep -q "^test {name} \.\.\. " || { echo "TDD: ningun test coincide con {name}"; exit 3; }; echo "$out"; exit $rc'`
- Full suite: `docker compose run --rm dev cargo test --locked --workspace`
- Acceptance: `docker compose run --rm dev cargo test --locked -p nvr-tests --test acceptance`
- Mutation: `docker compose run --rm dev cargo mutants -p nvr-domain --file {files} --output /tmp`
- Lint: `docker compose run --rm lint`
- Coverage: ninguno (no instalado)
