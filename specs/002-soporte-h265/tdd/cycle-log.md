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


## Cycle 10: U12 persistencia "h265" (T010)

- test (new): `store::tests::the_codec_is_written_and_read_back_as_h264_h265_or_the_unsupported_name`.
- red: `left: Unsupported("h265") right: H265` (store.rs:548, la lectura no conocía "h265").
- green: `match self.codec.as_str() { "h264" => H264, "h265" => H265, _ => Unsupported }`. refactor: none.

## Cycle 11: U16-U19 fábrica de decodificadores en la sesión (T011)

- scaffolding sin comportamiento: `DecoderFactory` en `ports.rs`; `SessionEnv.decoders` reemplaza a `decoder`; la sesión
  agrupa stream + decodificador en `Link` (viven y mueren juntos) y pide el decodificador al abrir (primero con `H264`
  fijo para ver los rojos). Dobles: `Rig` de `session::tests` solo cambia de firma (`SharedDecoder`/`ScriptFactory` devuelven
  el mismo `ScriptDecoder`; sus accesos pasan de `rig.decoder.0` a `rig.decoder.borrow_mut().0`, sin tocar aserciones);
  `us3_live_view.rs` usa `FakeDecoders`/`SlowDecoders` (fábricas en `doubles.rs`). nvr-app: `AppDecoders` con stub que falla.
  Suite verde antes de los tests nuevos (157 + 44 + ...).
- tests (new): `on_open_the_session_asks_the_factory_for_the_decoder_of_the_stream_codec`,
  `a_saved_h265_camera_starts_connecting_and_opens_its_stream`, `a_reconnection_asks_the_factory_for_a_new_decoder`,
  `a_factory_without_a_decoder_for_the_codec_leaves_the_session_unsupported_without_retrying`.
- red U16: `left: [H264] right: [H265]`. U17: `left: Unsupported right: Connecting`. U19: `left: NoSignal right: Unsupported`.
  U18 pasó de inmediato; rojo retro con mutante temporal (no pedir decodificador si `failures > 0`): `left: 1 right: 2`; revertido.
- green: `decoder_for(&stream.codec())`; error de la fábrica -> `Unsupported` (terminal); `CameraSession::new` solo trata
  `Codec::Unsupported(_)` como terminal (antes `!= H264`).
- refactor: none. Los tests existentes con `Codec::Unsupported("h265")` siguen válidos tal cual.

## Cycle 12: U13, U15 perfiles H.265 y U14 preferencia H.264 (T012, T018)

- CAMBIO EXPLÍCITO de un test existente por cambio de spec (FR-001): `onvif::tests::profiles_give_resolution_and_codec_for_each_profile`
  esperaba `Codec::Unsupported("H265")` para el perfil `H265`; ahora espera `Codec::H265`. Rojo previo:
  `left: ...Unsupported("H265")... right: ...H265...`. Los otros tests de `select_profiles` con `Unsupported("H265")` siguen
  válidos (cualquier `Unsupported` se ignora) y no se tocaron.
- tests (new): `encoding_names_are_case_insensitive_and_hevc_means_h265`,
  `with_only_h265_profiles_grid_is_the_smallest_and_full_the_largest_and_both_are_h265`,
  `h264_and_h265_profiles_compete_by_resolution_alone`, `without_h264_or_h265_profiles_there_is_no_compatible_stream`,
  `at_equal_resolution_h264_is_preferred_for_grid_and_for_full_whatever_the_order`.
- red: parse `left: [Unsupported("h265"), Unsupported("H265"), Unsupported("HEVC"), ...] right: [H265, H265, H265, H265, H264, ...]`;
  solo H.265: panic en `select_profiles(..).unwrap()` (onvif.rs:669); H.264+H.265: `left: "sub" right: "main"` en full;
  empate (U14): `left: "main265" right: "main264"`. U15 pasó de inmediato; rojo retro con mutante (candidatos incluyen
  `Unsupported(_)`): `left: Ok(Selection{..JPEG..}) right: Err(NoCompatibleStream)`; revertido.
- green: parse acepta H265/HEVC sin distinguir mayúsculas; candidatos H264|H265; claves `(píxeles, es_h264)` (grid: `!es_h264` con `min`).

## Cycle 13: U20 el plan B guarda el códec del stream (T013)

- test (new): `probe::tests::the_saved_codec_is_the_one_the_main_stream_announces` (dobles del test: `DummyStream(Codec)`, `PathCamera::speaking`).
- red: `left: H264 right: H265`. green: `codec = stream.codec()` del stream principal abierto. refactor: none.

## Cycle 14: U28 fábrica de la app (T014)

- test (new): `decoders::tests::the_factory_gives_each_codec_its_own_decoder_and_refuses_unsupported_ones` (clips reales: H.264 -> 640x360, H.265 -> 320x180).
- red (contra el stub que siempre falla): `left: None right: Some((640, 360))`. green: `AppDecoders` -> `OpenH264Decoder`/`De265Decoder`/error;
  cableada en `PortsFactory` (`SessionPorts.decoders`). Build release OK: `dist/nvr-kuki.exe` 5.99 MB (< 15 MB); imports solo
  KERNEL32/advapi32/bcrypt/crypt32/dwmapi/gdi32/imm32/iphlpapi/msvcrt/ntdll/ole32/opengl32/shell32/shlwapi/user32/uxtheme/ws2_32
  (sin libstdc++/libgcc/winpthread).

## Cycle 15: A1-A13 aceptación H.265 (T015, T016, T018)

- `tests/acceptance/us5_h265.rs` con `OpenH264Decoder`/`De265Decoder` reales y dobles de cámara/red (`ClipFeed` repite los clips
  del fixture, modos Live/Stalled/Down/Garbage/Undecodable) sobre `FakeClock`; sin dormir. Fixtures ONVIF nuevos
  (`get_profiles_{h265_main_sub,jpeg_only,equal_resolution,h264_sub_h265_main}.xml`); `FakeCamera.profiles` reemplaza a `h265_only`;
  `FakeRtsp.h265_paths`.
- CAMBIO EXPLÍCITO de 2 tests existentes (solo su preparación, aserciones intactas): `us2_credentials::a_device_without_h264_profiles_is_rejected_as_incompatible`
  y `us1_discovery::a_camera_with_onvif_but_no_compatible_stream_never_triggers_the_rtsp_plan_b` usaban un dispositivo solo H.265 como
  "sin formato compatible"; con la v2 H.265 es compatible (fallaban con `NoCompatibleStream` esperado), así que ahora usan
  `PROFILES_JPEG_ONLY`.
- red A2: `left: H264 right: H265` (`inspect_camera` fijaba `Codec::H264`); green: `codec: selection.grid.codec`.
- A1, A3-A13 pasaron de inmediato (el trabajo ya estaba hecho por T011-T013). Rojo retro con mutantes temporales, todos revertidos:
  A1 (plan B guarda H264) -> A1 falla; factory fija en H264 -> 7 fallan (A3, A4, A5, A6, A7, A12, A13); A8 (desempate invertido en full) -> A8;
  A10 (candidatos incluyen Unsupported) -> A10; sesión que trata H265 guardado como no soportado -> 8 fallan; A7 (sin tiempo de decodificación) -> A7;
  A11 (lee "h264" como Unsupported) -> A11; A4 (ampliar ignorado) -> A4; A12 (`decode().unwrap()`) -> A12 (primero la basura RTP de
  libde265 nunca daba `DecodeError`, el test no ejercitaba el camino; se añadió `Undecodable` con el clip de 10 bits y entonces el mutante lo mata).
  A9 pasó de inmediato y queda cubierto por U13/U14 (mismo código de selección y `requested_tokens`).
- Suite verde, lint limpio, build OK.
- A9 retro rojo: mutante (grid con `max_by_key`) -> A9 y A2 fallan; revertido.
- mutation (nvr-domain: session, onvif, probe, camera, store): 292 mutantes, 261 caught, 30 unviable, 1 timeout
  (`session.rs:151` `||`->`&&` en `CameraSession::run`: bucle infinito, preexistente), 0 MISSED.
- commit: none

## Cycle 16: decodificador ante advertencias de libde265 y fila×stride (T019, revisión del lead)

- test: `h265::tests::a_decode_step_continues_on_ok_buffer_full_and_warnings_and_fails_only_on_errors`, `h265::tests::each_row_reads_its_own_luma_with_a_padded_stride`
- red: `error[E0433]: failed to resolve: use of undeclared type \`Step\`` (primer test); el segundo nace verde, rojo retroactivo con el mutante escapado `row * y.1` → `row / y.1`: `h265.rs:235:9: fila 1 blanca left: [0, 0, 0, 255, 0, 0, 0, 255] right: [255, 255, 255, 255, 255, 255, 255, 255]`
- green: `next_step(err, more)` puro: advertencias (≥ 1000, como `de265_isOK`) continúan; antes cortaban la decodificación y podían perder cuadros con una cámara real.
- mutacion `h265.rs` (`--test-workspace=true`): 73 mutantes, 69 caught, 3 unviable, 1 missed: `Drop for De265Decoder` → `()` (solo fuga memoria, no observable en tests; aceptado). `cpu.rs`: 0 missed. Dominio (fase 3): 0 missed.
- prototipo (herramienta, sin test propio): el último tramo se imprime y cuenta para el máximo; acepta `CAM_PASSWORD`.
- suite verde (319), lint limpio.
- commit: este

