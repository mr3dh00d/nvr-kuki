# Cycle Log: Soporte de cámaras con video H.265

Append only. Newest last. Every entry's `red` block is the evidence that the test
existed and failed before the implementation.

## Baseline

- suite: `docker compose run --rm dev cargo test --locked --workspace` -> 260 passed, 0 failed (40 app, 140 dominio, 17 infra, 19 integración, 44 aceptación)
- commit: `101cf9d`
- recorded: cycle 0, before any change

## Setup S1: T001 fixture H.265

- no es un comportamiento (sin rojo). `tests/fixtures/video/clip_320x180.h265` generado con el comando de research R4
  (debian:bookworm + ffmpeg/libx265): 5643 bytes, empieza con `00 00 00 01 40 01` (VPS). Además, para U25
  (formatos no soportados) se generaron con el mismo método `clip_64x64_yuv444p.h265` (3018 B) y
  `clip_64x64_yuv420p10le.h265` (3007 B), 3 cuadros cada uno.
- commit: none

## Setup S2: T002 libde265 vendorizado

- `third_party/libde265/`: libde265 **1.0.19** (última 1.0.x; `release v1.0.19`, tarball oficial). Solo `libde265/*.cc|h`,
  `libde265/x86/`, `extra/win32cond.*` (necesario en MinGW), `COPYING` y `VERSION`. Sin encoder, dec265, sherlock265,
  CMake ni arm32. Nota: 1.0.19 se compila con C++17 (no C++11).
- commit: none

## Setup S3: T003 crate `libde265-sys`

- `crates/libde265-sys` (build.rs con `cc` 1.12.0 ya en `Cargo.lock`; `config.h` y `de265-version.h` generados en
  OUT_DIR; `x86/*.cc` con `-msse4.1` solo en x86_64; `win32cond.c` solo en Windows; `LIBDE265_STATIC_BUILD`).
  `Cargo.lock`: solo se agregó el paquete local `libde265-sys` y la arista en `nvr-infra`; `--locked` OK.
- test: `tests::decoder_can_be_created_and_freed` (libde265-sys). Setup con rojo de compilación:
  `error[E0425]: cannot find function \`de265_free_decoder\` in module \`super\`` (el C++ ya compilaba); luego FFI
  declarada -> `1 passed`.
- commit: none

## Setup S4: T004 aviso LGPL

- README.md, sección "Licencias de terceros". commit: none

## Cycle 2: U21 negro, blanco y gris (rango limitado)

- test: `h265::tests::limited_range_black_white_and_gray` (new)
- red: guarded single command -> `assertion left == right failed; left: [0, 0, 0, 0] right: [0, 0, 0, 255]`
  (stub de `yuv420_to_rgba` que no escribe)
- green: solo luma (`(298*(Y-16)+128)>>8`) con alfa 255. Suite verde
- refactor: none
- commit: none

## Cycle 3: U21 color conocido usa el croma

- test: `h265::tests::known_color_uses_chroma` (new)
- red: `left: [76, 76, 76, 255] right: [255, 0, 0, 255]`
- green: fórmula BT.601 completa con croma en (fila/2, col/2) (stride de croma = ancho/2 por ahora). Suite verde.
  Nota: el verde puro da B=1 por redondeo; la expectativa se corrigió a `[0, 255, 1, 255]` antes de ver el test en verde
  (error de cálculo mío en el valor esperado, no del código).
- refactor: none
- commit: none

## Cycle 4: U22 dimensiones impares con stride de croma propio

- test: `h265::tests::odd_dimensions_use_the_right_chroma_sample` (new). Una primera versión con una aserción débil
  (`g > r`) pasó en verde por casualidad; se endureció a valores exactos antes de dar el ciclo por válido
  (corrección del test, no del código, explicada aquí).
- red: `left: [29, 111, 17, 255] right: [0, 181, 0, 255]`
- green: usar el stride real de cada plano de croma (`u.1`, `v.1`). Suite verde
- refactor: none
- commit: none

## Cycle 5: U23 el fixture se decodifica en cuadros 320x180 RGBA

- test: `h265_decode::fixture_decodes_into_320x180_rgba_frames` (new)
- red: `se esperaban al menos 10 cuadros, hay 0` (stub de `De265Decoder` con `decode` -> `Ok(None)`)
- green: `De265Decoder` real sobre `libde265-sys` (push_data + push_end_of_frame + decode + get_next_picture, conversión
  con `yuv420_to_rgba`, comprobación 8 bits 4:2:0). Suite verde
- refactor: simplificación de `run`/`drain_pictures`; constante `DE265_ERROR_IMAGE_BUFFER_FULL` corregida a 9
- commit: none

## Cycle 6: U24 decode_skipping, U25 basura y formatos no soportados

- tests (new): `decode_skipping_advances_the_decoder_and_later_frames_still_decode`, `garbage_bytes_never_panic`,
  `decoder_recovers_after_garbage`, `yuv444_is_rejected_with_decode_error`, `ten_bit_is_rejected_with_decode_error`
  (todos en `h265_decode`).
- red: la implementación del ciclo 5 ya cubría estos comportamientos, así que pasaron en verde al escribirlos. Para
  ver el rojo se aplicó una mutación temporal (sin comprobación de formato; `decode_skipping` sin empujar datos):
  -> `tras saltar 5 unidades aún salen cuadros, hay 0` y `el formato no soportado debe dar DecodeError` (x2).
  Mutación revertida (copia verificada); los de basura no tienen mutación que los falle: solo detectan pánicos.
- green: sin cambios de producción tras revertir la mutación. Suite: 260 -> 270 tests en verde (1 libde265-sys, 3 h265 infra, 5 integración h265)
 ; lint limpio; `build` OK.
- refactor: none
- commit: none

## Cycle 7: U1-U11 despaquetizador H.265 (T005)

- tests (new): 16 en `h265_rtp::tests` (ver test-list U1-U11).
- red: U1 con stub `push -> vec![]`: `left: [] right: [AccessUnit([0, 0, 0, 1, 38, 1, 170, 187])]`. Con el mínimo de U1
  (agrega la NAL y cierra con marker) se escribieron U2-U11; 12 fallaron, p. ej. U8 `left: [] right: [AccessUnit([0, 0, 0, 1, 2, 1, 1])]`,
  U4 `left: [...227, 3, 147, 1, 2, 0, 0, 0, 1...]` (fragmentos sueltos), U7 devolvía la unidad dañada, U11 `left: [AccessUnit([0, 0, 0, 1, 100, 1, 9])]`.
  U10 y el no-salto consecutivo pasaron de inmediato (el mínimo no miraba secuencia): se cubren por mutación.
- green: depacketizador completo (cierre por marker o cambio de timestamp, AP, FU, salto de secuencia con `wrapping_add`).
- refactor: none. Lint: `then(|| ..)` -> `then_some`.
- mutation (test-after, red retro): `cargo mutants` sobre h265_rtp.rs: 3 MISSED (`|`->`^` en la cabecera del FU,
  `|=` en `damaged`). Test nuevo `a_new_fragment_start_over_an_open_one_drops_the_unit` (inicio sobre fragmento abierto)
  en rojo con la mutación; la `|` de bits disjuntos era equivalente: se reescribió con `+` (la mutación `^` ya no existe)
  y `|=` con `if`. Final: 37 mutantes, 35 caught, 2 unviable, 0 MISSED.
- commit: none

## Cycle 8: U26, U27 pista H.265 en RetinaVideoSource (T008)

- scaffolding sin comportamiento: `Codec::H265`, `VideoStream::codec()` (H264 en RetinaStream y en los dobles de
  `probe.rs`, `store.rs`, `session.rs`, `tests/acceptance/doubles.rs`), `store.rs` escribe `Codec::H265` como "h265"
  (solo para compilar; la persistencia y la lectura son T010).
- tests (new): `rtsp_h265::an_h265_track_opens_reports_h265_and_decodes_with_libde265`,
  `rtsp_h265::a_track_that_is_neither_h264_nor_h265_is_unsupported`.
- red U26: `panicked at tests/integration/rtsp_h265.rs:142:10` (`open(..).expect(..)` con `UnsupportedCodec`: la pista h265 se rechazaba).
  U27 pasó de inmediato (el rechazo ya existía): rojo retro con mutación temporal (`_ => false` en vez de `return Err(UnsupportedCodec)`)
  -> `panicked at tests/integration/rtsp_h265.rs:172:5`; revertida.
- green: `Source::{H264(Demuxed), H265{session, depacketizer, ready}}`; para h265 se hace setup+play y se consume el
  `Session<Playing>` crudo (`PacketItem::Rtp`: seq, timestamp, mark, payload) hacia `H265Depacketizer`.
- refactor: `next_h264`/`next_h265` extraídas. Helpers de `rtsp_decode.rs` pasaron a `pub(crate)` (sin cambiar tests).
- commit: none

## Cycle 9: U29 % de CPU y prototipo h265_probe (T009)

- tests (new): `cpu::tests::{a_saturated_machine_is_100_percent, an_idle_process_is_0_percent, one_busy_core_out_of_four_is_25_percent, a_zero_interval_or_zero_cores_gives_0_instead_of_nan}`.
- red: saturado con stub `0.0`: `left: 0.0 right: 100.0`; guarda: `left: inf right: 0.0` (división por 0).
  `idle` y `25 %` pasaron de inmediato con la fórmula (son casos de la misma fórmula).
- green: `cpu_percent = cpu / (wall * núcleos) * 100`, con 0 si la capacidad es <= 0.
- `examples/h265_probe.rs` (sin test propio: E/S de plataforma, validar con la cámara): features añadidas a `windows-sys`
  (Threading, Registry, SystemInformation; sin crates nuevos). Build Windows OK, `dist/h265-probe.exe`, imports: solo
  KERNEL32, advapi32, bcrypt, msvcrt, ntdll, ws2_32.
- Suite verde, lint limpio.
- commit: none

