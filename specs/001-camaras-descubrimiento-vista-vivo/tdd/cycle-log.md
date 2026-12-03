# Cycle Log: Descubrimiento de cámaras y vista en vivo

Append only. Newest last. Every entry's `red` block is the evidence that the test
existed and failed before the implementation.

## Baseline

- suite: `docker compose run --rm dev cargo test --locked --workspace` -> 0 passed, 0 failed (9 targets, workspace vacío de T002–T008)
- commit: `bc0926e` (el workspace aún no está commiteado)
- recorded: cycle 0, before any change

## Cycle 1: U1 Password Debug muestra ***

- test: `camera::tests::password_debug_is_redacted` (new)
- red: guarded single command from tdd-profile.md with name `camera::tests::password_debug_is_redacted`
  -> assertion `left == right` failed; left: "Password(\"s3creta-Ñ\")" right: "***" (1 failed; stub minimo `Password` con derive(Debug) para que compilara)
- green: impl manual de `Debug` que escribe `***` en `crates/nvr-domain/src/camera.rs`. Suite `cargo test --locked --workspace` -> 1 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 2: U2 Password Display muestra ***

- test: `camera::tests::password_display_is_redacted` (new)
- red: guarded single command from tdd-profile.md with name `camera::tests::password_display_is_redacted`
  -> assertion `left == right` failed; left: "s3creta-Ñ" right: "***" (1 failed; stub de `Display` que escribe el texto para poder compilar)
- green: `Display` escribe `***`. Suite -> 2 passed, 0 failed
- refactor: `Debug` ahora delega en `Display` (un solo lugar donde se decide la redaccion); suite verde tras el cambio
- commit: none (uncommitted, user has not asked for commits)

## Cycle 3: U3 Credentials Debug incluye usuario y no la contraseña

- test: `camera::tests::credentials_debug_shows_user_but_not_password` (new)
- red: guarded single command from tdd-profile.md with name `camera::tests::credentials_debug_shows_user_but_not_password`
  -> `assertion failed: !shown.contains(SECRET)` (1 failed; stub de `Credentials` con `Debug` manual que filtraba la contraseña)
- green: `Debug` de `Credentials` formatea la contraseña con el `Debug` redactado de `Password`. Suite -> 3 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 4: U4 Credentials con usuario vacío se rechaza

- test: `camera::tests::credentials_reject_empty_username` (new)
- red: guarded single command from tdd-profile.md with name `camera::tests::credentials_reject_empty_username`
  -> `assertion left == right failed; left: None right: Some(EmptyUsername)` (1 failed; stub: `Credentials::new` pasó a devolver `Result` siempre `Ok` y se agregó `CredentialsError::EmptyUsername`)
- green: guarda `username.is_empty()` en `Credentials::new`. Suite -> 4 passed, 0 failed
- refactor: none needed. Nota: el test de U3 pasó de `Credentials::new(..)` a `Credentials::new(..).unwrap()` por el cambio de firma a `Result` (no cambia su aserción; ajuste de compilación, no para pasar)
- commit: none (uncommitted, user has not asked for commits)

## Cycle 5: U5 Credentials acepta usuario Unicode y contraseña vacía

- test: `camera::tests::credentials_accept_unicode_username_and_empty_password` (new)
- red: guarded single command from tdd-profile.md with name `camera::tests::credentials_accept_unicode_username_and_empty_password`
  -> `assertion left == right failed; left: "" right: "niño-ü"` (1 failed; stubs de `username()` y `Password::expose()` que devolvían "")
- green: `username()` y `Password::expose()` devuelven los campos reales. Suite -> 5 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 6: U6 RtspUri rechaza usuario o contraseña incrustados

- test: `camera::tests::rtsp_uri_rejects_embedded_credentials` (new)
- red: guarded single command from tdd-profile.md with name `camera::tests::rtsp_uri_rejects_embedded_credentials`
  -> `assertion left == right failed: rtsp://admin:clave@192.168.1.5:554/stream1; left: Ok(RtspUri(...)) right: Err(EmbeddedCredentials)` (1 failed; stub: `RtspUri::parse` devolvía siempre `Ok`; `DeviceId` agregado como newtype sin lógica)
- green: `RtspUri::parse` rechaza `@` en la autoridad (entre `://` y el primer `/`). Suite -> 6 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 7: U7 RtspUri acepta rtsp://host:puerto/ruta sin credenciales

- test: `camera::tests::rtsp_uri_accepts_host_port_and_path_without_credentials` (new)
- red: guarded single command from tdd-profile.md with name `camera::tests::rtsp_uri_accepts_host_port_and_path_without_credentials`
  -> `assertion left == right failed; left: "" right: "rtsp://192.168.1.5:554/stream1"` (1 failed; el parse ya aceptaba la URI desde U6, el rojo viene del stub `as_str()` que devolvía "")
- green: `RtspUri::as_str` devuelve la URI almacenada. Suite -> 7 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 8: U11 is_lan_address acepta los extremos de 10/8

- test: `discovery::tests::lan_accepts_10_8_edges_and_rejects_neighbors` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::lan_accepts_10_8_edges_and_rejects_neighbors`
  -> `assertion failed: is_lan_address(ip(10, 0, 0, 0))` (1 failed; stub `is_lan_address` devolvía `false`)
- green: `is_lan_address` compara el primer octeto con 10 en `crates/nvr-domain/src/discovery.rs`. Suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 9: U12 is_lan_address acepta los extremos de 172.16/12

- test: `discovery::tests::lan_accepts_172_16_12_edges_and_rejects_neighbors` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::lan_accepts_172_16_12_edges_and_rejects_neighbors`
  -> `assertion failed: is_lan_address(ip(172, 16, 0, 0))` (1 failed)
- green: rama `a == 172 && (16..=31).contains(&b)`. Suite -> 9 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 10: U13 is_lan_address acepta los extremos de 192.168/16

- test: `discovery::tests::lan_accepts_192_168_16_edges_and_rejects_neighbors` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::lan_accepts_192_168_16_edges_and_rejects_neighbors`
  -> `assertion failed: is_lan_address(ip(192, 168, 0, 0))` (1 failed)
- green: rama `a == 192 && b == 168`. Suite -> 10 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 11: U14 is_lan_address acepta los extremos de 169.254/16

- test: `discovery::tests::lan_accepts_169_254_16_edges_and_rejects_neighbors` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::lan_accepts_169_254_16_edges_and_rejects_neighbors`
  -> `assertion failed: is_lan_address(ip(169, 254, 0, 0))` (1 failed)
- green: rama `a == 169 && b == 254`. Suite -> 11 passed, 0 failed
- refactor: las cuatro ramas se condensaron en `matches!((a, b), (10, _) | (172, 16..=31) | (192, 168) | (169, 254))`; suite re-ejecutada en verde (11 passed)
- commit: none (uncommitted, user has not asked for commits)

## Cycle 12: U85 Cada error tiene mensaje en español con acción sugerida

- test: `messages::tests::every_error_has_a_spanish_message_with_a_suggested_action` (new)
- red: guarded single command from tdd-profile.md with name `messages::tests::every_error_has_a_spanish_message_with_a_suggested_action`
  -> `panicked at crates/nvr-domain/src/messages.rs:41:13` (starts_with del titular de onvif-usage.md §2; 1 failed. Primer rojo con stub que devolvía "" y aserción de no vacío; el test se reforzó antes de pasar a verde con titulares exactos, verbo de acción y lista de jerga, y se re-ejecutó en rojo). Scaffolding T014: `ports.rs` con los traits y `CameraError` creado antes, sin lógica
- green: `user_message` en `crates/nvr-domain/src/messages.rs` con titular del contrato + acción. Suite -> 12 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 13: U100 Password::expose devuelve el texto original (mutante omitido)

- test: `camera::tests::password_expose_returns_original_text` (new; behavior added to the list mid-loop)
- red: n/a, test-after admitted. `cargo mutants -p nvr-domain` reported
  `MISSED crates/nvr-domain/src/camera.rs:19:9: replace Password::expose -> &str with ""`
  (15 mutants: 1 missed, 12 caught, 2 unviable). The test passed on first run (guarded single: 1 passed); the
  deliberate mutant is the one cargo-mutants had just shown surviving.
- green: no production change. Re-run `cargo mutants -p nvr-domain --output /tmp` -> 15 mutants: 13 caught, 0 missed,
  2 unviable. Suite -> 13 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Phase 2 scaffolding (not behaviors)

- T014: `crates/nvr-domain/src/ports.rs` (traits of contracts/domain-ports.md, plain-enum errors, `CameraError`).
  `Url` is `&str` because no URL crate is a dependency. Compiles; exercised through U85.
- T015: `tests/acceptance/doubles.rs` declared with `mod doubles;`; compiles under `-D warnings`
  (`#![allow(dead_code)]`). Not yet exercised by any test.
- `lint` -> clean (fmt + clippy -D warnings). `cargo fmt --all` was applied once to new files.

# Phase 3 (US1)

Outside-in. Eight acceptance tests were written first in `tests/acceptance/us1_discovery.rs` against API stubs
(`discover_cameras` returning `NoCameras`, `discovery_message` returning `None`). Each was run alone with the guarded
single command and failed for the expected reason. While they stay red by design, the "full suite" of each unit cycle
is `cargo test --locked --workspace -- --skip us1_discovery::`; the skip is removed in the closing step.

- A1 `us1_discovery::three_cameras_listed_once` -> panic `se esperaban camaras, hubo NoCameras`
- A2 `us1_discovery::no_replies_ends_as_no_cameras_with_advice` -> panic on `discovery_message(..).expect(...)` (None)
- A3 `us1_discovery::progress_is_reported_for_each_attempt` -> `left: []` `right: [DiscoveryProgress { sent: 1, total: 3 }, ...]`
- A4 `us1_discovery::cancel_ends_cancelled_without_more_probes` -> `left: NoCameras` `right: Cancelled`
- A5 `us1_discovery::saved_camera_is_marked_and_not_duplicated` -> panic `se esperaban camaras, hubo NoCameras`
- A21 `us1_discovery::same_name_cameras_are_both_listed_and_tell_apart_by_ip` -> same panic
- A22 `us1_discovery::network_down_gives_a_message_instead_of_silence` -> `left: NoCameras` `right: NetworkDown`
- A30 `us1_discovery::replies_outside_the_lan_or_malformed_are_discarded` -> same panic

## Cycle 14: U15 El Probe pide dn:NetworkVideoTransmitter

- test: `discovery::tests::probe_asks_for_network_video_transmitters` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::probe_asks_for_network_video_transmitters`
  -> `assertion failed: probe.contains("<d:Types>dn:NetworkVideoTransmitter</d:Types>")` (1 failed; stub `build_probe` devolvía "")
- green: `build_probe` devuelve el sobre SOAP del Probe con MessageID fijo. Suite (sin A1-A30 aun rojos) -> 14 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 15: U16 Cada intento lleva MessageID UUID distinto del Rng

- test: `discovery::tests::each_probe_has_a_distinct_uuid_message_id_from_the_rng` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::each_probe_has_a_distinct_uuid_message_id_from_the_rng`
  -> `assertion left != right failed; left == right == "urn:uuid:00000000-0000-0000-0000-000000000000"` (1 failed)
- green: `build_probe` toma 128 bits del `Rng` y arma un UUID v4 (`uuid_v4`). Suite (sin A1-A30) -> 15 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 16: U17 ProbeMatch da device_id desde EndpointReference/Address

- test: `discovery::tests::reply_device_id_comes_from_the_endpoint_address` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::reply_device_id_comes_from_the_endpoint_address`
  -> `assertion left == right failed; left: Err(Malformed) right: Ok(DeviceId("urn:uuid:abc-123"))` (1 failed; stub `parse_reply` devolvía `Err(Malformed)`)
- green: `parse_reply` + `element_texts` (quick-xml) leen el elemento `Address`. Suite -> 16 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 17: U18 El nombre sale del scope name, decodificado de URL

- test: `discovery::tests::reply_name_comes_from_the_name_scope_url_decoded` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::reply_name_comes_from_the_name_scope_url_decoded`
  -> `assertion left == right failed; left: Ok("") right: Ok("Cuarto Niño")` (1 failed)
- green: `name_from_scopes` + `percent_decode` en `discovery.rs`. Suite -> 17 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 18: U19 Sin scope de nombre, el nombre es Cámara <ip>

- test: `discovery::tests::reply_without_name_scope_is_named_after_its_ip` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::reply_without_name_scope_is_named_after_its_ip`
  -> `assertion left == right failed; left: Ok("") right: Ok("Cámara 192.168.1.50")` (1 failed)
- green: `unwrap_or_else(|| format!("Cámara {address}"))`. Suite -> 18 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 19: U20 Con varios XAddrs, se toma el primero con IP privada

- test: `discovery::tests::reply_service_is_the_first_xaddr_with_a_lan_ip` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::reply_service_is_the_first_xaddr_with_a_lan_ip`
  -> `assertion left == right failed; left: "" right: "http://192.168.1.77:8080/onvif/b"` (1 failed)
- green: `first_lan_service` en `discovery.rs`. Suite -> 19 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 20: U21 Una respuesta con XAddrs todos públicos se descarta

- test: `discovery::tests::reply_with_only_public_xaddrs_is_discarded` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::reply_with_only_public_xaddrs_is_discarded`
  -> `assertion left == right failed; left: Ok(DiscoveredCamera {...service_url: ""...}) right: Err(NoLanService)` (1 failed; variantes `NoLanService`/`SourceOutsideLan` declaradas antes)
- green: `parse_reply` usa `.ok_or(ReplyError::NoLanService)?`. Suite -> 20 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 21: U22 Una respuesta con IP de origen pública se descarta

- test: `discovery::tests::reply_from_a_public_source_ip_is_discarded` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::reply_from_a_public_source_ip_is_discarded`
  -> `assertion left == right failed; left: Ok(DiscoveredCamera {...}) right: Err(SourceOutsideLan)` (1 failed)
- green: guarda `is_lan_address(reply.source)` al inicio de `parse_reply`. Suite -> 21 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 22: U23 XML mal formado se descarta y las demás se conservan

- test: `discovery::tests::malformed_reply_is_discarded_and_the_others_are_kept` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::malformed_reply_is_discarded_and_the_others_are_kept`
  -> `assertion left == right failed; left: 0 right: 1` (1 failed; stub `cameras_from_replies` devolvía vacío)
- green: `cameras_from_replies` hace `filter_map(parse_reply(..).ok())`. Suite -> 22 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 23: U24 Dos respuestas con el mismo device_id producen una cámara

- test: `discovery::tests::replies_with_the_same_device_id_make_one_camera` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::replies_with_the_same_device_id_make_one_camera`
  -> `assertion left == right failed; left: 2 right: 1` (1 failed)
- green: deduplicación por `device_id` en `cameras_from_replies`. Suite -> 23 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 24: U25 Dos cámaras con igual nombre y distinto device_id se conservan

- test: `discovery::tests::same_name_with_different_device_id_keeps_both_cameras` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::same_name_with_different_device_id_keeps_both_cameras`
  -> n/a: el test pasó a la primera (la deduplicación ya era por `device_id`). Mutante deliberado: comparar por `display_name` en vez de `device_id` -> `assertion left == right failed; left: 1 right: 2` (1 failed); codigo restaurado exactamente
- green: sin cambio de producción. Suite -> 24 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 25: U26 already_saved según el device_id guardado

- test: `discovery::tests::already_saved_is_true_only_for_saved_device_ids` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::already_saved_is_true_only_for_saved_device_ids`
  -> `assertion left == right failed; left: [false, false] right: [true, false]` (1 failed)
- green: `camera.already_saved = saved.contains(&camera.device_id)`. Suite -> 25 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 26: U27 Se envían 3 sondeos por cada interfaz IPv4 privada

- test: `discovery::tests::three_probes_are_sent_on_each_private_interface` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::three_probes_are_sent_on_each_private_interface`
  -> `assertion left == right failed; left: 0 right: 3` (1 failed; stub `discover_cameras` no sondeaba)
- green: `discover_cameras` recorre `ATTEMPTS` x interfaces llamando a `transport.probe` con un `build_probe` nuevo. Suite -> 26 passed, 0 failed (sin A1-A30)
- refactor: la ventana por intento se deriva de 5 s / ATTEMPTS (se quito la constante sin uso); suite re-ejecutada en verde
- commit: none (uncommitted, user has not asked for commits)

## Cycle 27: U28 Las interfaces no privadas no reciben sondeos

- test: `discovery::tests::non_private_interfaces_get_no_probes` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::non_private_interfaces_get_no_probes`
  -> `assertion failed: sent.iter().all(|(i, _)| *i == IFACE_A)` (1 failed)
- green: las interfaces se filtran con `is_lan_address`. Suite -> 27 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 28: U29 Cancelar entre intentos detiene los sondeos restantes

- test: `discovery::tests::cancelling_between_attempts_stops_the_remaining_probes` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::cancelling_between_attempts_stops_the_remaining_probes`
  -> `assertion left == right failed; left: NoCameras right: Cancelled` (1 failed)
- green: `discover_cameras` revisa `cancel` antes de cada sondeo y devuelve `Cancelled`. Suite -> 28 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 29: U30 Se emite un evento de progreso por cada intento

- test: `discovery::tests::one_progress_event_is_emitted_per_probe_sent` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::one_progress_event_is_emitted_per_probe_sent`
  -> `assertion left == right failed; left: [] right: [DiscoveryProgress { sent: 1, total: 6 }, ...]` (1 failed)
- green: `progress(DiscoveryProgress { sent, total })` tras cada sondeo. Suite -> 29 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 30: U31 Sin interfaces privadas el resultado es red no disponible

- test: `discovery::tests::without_private_interfaces_the_network_is_unavailable` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::without_private_interfaces_the_network_is_unavailable`
  -> `assertion left == right failed; left: NoCameras right: NetworkDown` (1 failed)
- green: retorno anticipado `NetworkDown` si no quedan interfaces privadas. Suite -> 30 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 31: U32 Si todas las interfaces fallan al enviar, red no disponible

- test: `discovery::tests::when_every_interface_fails_to_send_the_network_is_unavailable` (new)
- red: guarded single command from tdd-profile.md with name `discovery::tests::when_every_interface_fails_to_send_the_network_is_unavailable`
  -> `assertion left == right failed; left: NoCameras right: NetworkDown` (1 failed)
- green: contador `delivered` de sondeos sin error; 0 -> `NetworkDown`. Suite -> 31 passed, 0 failed (sin A1-A30)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 32: A1 tres cámaras, una por dos interfaces, listadas una vez

- test: `us1_discovery::three_cameras_listed_once` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::three_cameras_listed_once`
  -> panic `se esperaban camaras, hubo NoCameras` (recorded at the start of Phase 3)
- green: `discover_cameras` acumula las respuestas de `probe` y devuelve `Found(cameras_from_replies(..))`. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 33: A2 sin respuestas: sin cámaras con mensaje de revisar encendido y red

- test: `us1_discovery::no_replies_ends_as_no_cameras_with_advice` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::no_replies_ends_as_no_cameras_with_advice`
  -> panic en `discovery_message(&outcome).expect(..)` (None)
- green: `discovery_message` devuelve el texto de `NoCameras` en `messages.rs`. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 34: A3 progreso por cada intento

- test: `us1_discovery::progress_is_reported_for_each_attempt` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::progress_is_reported_for_each_attempt`
  -> `left: []` `right: [DiscoveryProgress { sent: 1, total: 3 }, ...]`
- green: ya provisto por U30; verde al cerrar el lazo externo. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 35: A4 cancelar termina como cancelada sin más sondeos

- test: `us1_discovery::cancel_ends_cancelled_without_more_probes` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::cancel_ends_cancelled_without_more_probes`
  -> `left: NoCameras` `right: Cancelled`
- green: ya provisto por U29; verde al cerrar el lazo externo. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 36: A5 cámara guardada marcada y sin duplicar

- test: `us1_discovery::saved_camera_is_marked_and_not_duplicated` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::saved_camera_is_marked_and_not_duplicated`
  -> panic `se esperaban camaras, hubo NoCameras`
- green: ya provisto por U26 + acumulacion de respuestas. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 37: A21 nombres repetidos, ambas, distinguibles por IP

- test: `us1_discovery::same_name_cameras_are_both_listed_and_tell_apart_by_ip` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::same_name_cameras_are_both_listed_and_tell_apart_by_ip`
  -> panic `se esperaban camaras, hubo NoCameras`
- green: ya provisto por U25 + acumulacion de respuestas. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 38: A22 sin red: aviso de red no disponible

- test: `us1_discovery::network_down_gives_a_message_instead_of_silence` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::network_down_gives_a_message_instead_of_silence`
  -> `left: NoCameras` `right: NetworkDown`
- green: U32 + `discovery_message` -> `user_message(NetworkDown)`. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 39: A30 respuestas fuera de la LAN o mal formadas se descartan

- test: `us1_discovery::replies_outside_the_lan_or_malformed_are_discarded` (new)
- red: guarded single command from tdd-profile.md with name `us1_discovery::replies_outside_the_lan_or_malformed_are_discarded`
  -> panic `se esperaban camaras, hubo NoCameras`
- green: ya provisto por U21/U22/U23 + acumulacion de respuestas. Acceptance suite -> 8 passed, 0 failed
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 40: U91 UdpDiscoveryTransport recibe el ProbeMatch de un respondedor falso en loopback

- test: `discovery_udp::udp_transport_receives_the_probe_match_from_a_fake_responder` (new)
- red: guarded single command from tdd-profile.md with name `discovery_udp::udp_transport_receives_the_probe_match_from_a_fake_responder`
  -> `assertion left == right failed; left: 0 right: 1` (1 failed; run con `cargo test --locked -p nvr-tests --test integration`; stub: `probe` devolvía `Ok(vec![])`. Desviacion: el destino es inyectable (`with_destination`) y el respondedor falso es unicast en 127.0.0.1, porque multicast no es fiable en Docker; no se probó multicast real)
- green: `UdpDiscoveryTransport::probe` en `crates/nvr-infra/src/udp.rs`: bind a la interfaz, `send_to` el destino, `recv_from` hasta el plazo. Guarded single -> `1 passed`; suite completa -> 31 unit + 8 acceptance + 1 integration passed
- refactor: cargo fmt aplicado. Limite conocido: con solo std no se puede enumerar interfaces ni fijar IP_MULTICAST_IF; `local_interfaces` devuelve la lista inyectada
- commit: none (uncommitted, user has not asked for commits)

## Cycle 41: A27 Cerrar la app con una búsqueda en curso la cancela y libera el hilo

- test: `screens::search::tests::dropping_the_worker_cancels_the_search_and_ends_its_thread` (new)
- red: guarded single command from tdd-profile.md with name `screens::search::tests::dropping_the_worker_cancels_the_search_and_ends_its_thread`
  -> `assertion failed: probes.load(Ordering::SeqCst) < 3` (1 failed; `SearchWorker` creado con `Drop` que solo esperaba al hilo, sin cancelar; transporte falso con `thread::sleep(150ms)` por sondeo, único sleep real, en el límite externo)
- green: `Drop` de `SearchWorker` activa la bandera `cancel` antes de `join`. Suite -> 31 unit + 1 search + 8 acceptance + 1 integration passed
- refactor: none needed. Probar el cierre de la ventana de eframe no es posible sin UI; el estado probado es el del worker (estado de pantalla)
- commit: none (uncommitted, user has not asked for commits)

## Cycles 42-44: U101, U102, U103 (mutantes de cargo-mutants, test-after admitido)

- tests: `discovery::tests::listen_windows_of_the_attempts_add_up_to_about_five_seconds`,
  `discovery::tests::delivered_probes_without_replies_end_as_no_cameras`,
  `messages::tests::discovery_outcomes_have_messages_only_when_the_user_needs_one` (new; behaviors added to the list mid-loop)
- red: n/a, test-after. `cargo mutants -p nvr-domain` (62 mutants) reported MISSED: `discovery.rs:194 replace / with * and %`
  (ventana por intento), `discovery.rs:222 replace += with *= and -= in discover_cameras` (`delivered`) y
  `messages.rs:8 replace discovery_message with None / Some("") / Some("xyzzy")` (solo cubierto por A2/A22, que viven en
  otro crate y mutants -p nvr-domain no los corre). Los tests pasaron a la primera.
- green: sin cambio de produccion para U101/U103. Para U102 el mutante `-=` sobrevivio porque `delivered` se infirio como
  `i32` (`-1 != 0`); refactor a `let mut delivered = false` / `delivered = true` con la suite en verde.
  Re-run `cargo mutants -p nvr-domain --output /tmp` -> 60 mutants: 51 caught, 0 missed, 7 unviable, 2 timeouts
  (bucles infinitos de `percent_decode` con `i += 3` mutado, contados como detectados). Suite -> 34 unit + 1 search +
  8 acceptance + 1 integration passed
- refactor: `delivered` entero -> booleano (arriba)
- commit: none (uncommitted, user has not asked for commits)

## Phase 3 scaffolding and notes (not behaviors)

- T023: fixtures `tests/fixtures/onvif/probe_matches_{named,unnamed,public,malformed}.xml`, usados por los tests de aceptacion
  e integracion; los tests unitarios del dominio incrustan XML en linea (el crate no alcanza `tests/fixtures`).
- T029/T030: `crates/nvr-app/src/screens/search.rs` (`SearchScreen`), `crates/nvr-app/src/app.rs`, `main.rs`; render sin tests.
  `main.rs` toma la interfaz IPv4 de salida con un socket UDP `connect` al grupo WS-Discovery (la std no enumera
  interfaces) y un `SystemRng` xorshift sembrado con la hora: pegamento sin test.
- T028: `UdpDiscoveryTransport::local_interfaces` solo devuelve la lista inyectada. Con std no se puede enumerar
  interfaces ni fijar `IP_MULTICAST_IF` (enlazar al IP de la interfaz es lo unico disponible). Pendiente de decision: crate `if-addrs`
  (MSRV bajo) o equivalente para enumerar; no se agrego ninguna dependencia.
- La suite de cada ciclo de unidad uso `-- --skip us1_discovery::` mientras A1-A30 estaban rojos por diseno; el cierre uso la suite completa.

## Cycle 45: A6-A10, A20, A23, A25, A28, A29, A31 aceptacion US2 (outside-in, rojo por diseno)

- test: ``us2_credentials::*` (13 tests nuevos en tests/acceptance/us2_credentials.rs)`
- red: `docker compose run --rm dev cargo test --locked --workspace` -> 13 tests de `us2_credentials::` FAILED por aserciones (p. ej. `left: Err(Camera(NoCompatibleStream))` desde la version final; con los stubs: `left: Err(Camera(Unreachable)) right: Ok(())`, `assertion failed: !requests.is_empty()`); varios fallan en el `unwrap()` del helper `saved_world` porque `add_camera` aun es un stub
- green: pendiente: se cierran al final de los ciclos de unidad (ver Cycle 82)
- refactor: none needed
- notes: Stubs previos para que compile: `Store`/`Env`/`add_camera`... en `store.rs` devolviendo error, `inspect_camera` en `onvif.rs`, tipos de datos en `camera.rs`. Tambien `Clock::unix_secs` (nuevo metodo del puerto: el digest de ONVIF necesita hora de pared; `Instant` no la da) y dobles `FakeCamera`/`FakeClock::unix_secs` en `tests/acceptance/doubles.rs`. T040 fixtures SOAP creados. Los tests de limite de 16 y de renombrado invalido (T037) y el de refresco de IP (A20) se agregaron como tests de aceptacion extra; A20 requirio un caso de uso nuevo (U105, ver abajo). Durante estos ciclos la suite de unidad se corrio con `-- --skip us2_credentials::`.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 46: U8

- test: `camera::tests::name_accepts_one_character_and_rejects_empty`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `camera::tests::name_accepts_one_character_and_rejects_empty` -> `left: Err(Empty) right: Ok(CameraName("A"))` (stub `CameraName::parse` siempre `Err(Empty)`)
- green: vacio -> `Err(Empty)`, otro -> `Ok`. Suite (skip us2) -> verde; confirmada por el rojo del ciclo siguiente: `35 passed; 1 failed` (el nuevo)
- refactor: none needed
- notes: La evidencia verde de U8 se tomo en la misma corrida que mostro el rojo de U9 (el test de U9 ya estaba escrito): 35 passed, solo fallaba U9.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 47: U9

- test: `camera::tests::name_accepts_sixty_characters_and_rejects_sixty_one`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `camera::tests::name_accepts_sixty_characters_and_rejects_sixty_one` -> `left: Ok(CameraName("nnn...")) right: Err(TooLong)`
- green: limite `MAX_NAME_CHARS = 60` por `chars().count()`. Suite (skip us2) -> TOTAL passed=47 failed=0 (tras U10)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 48: U10

- test: `camera::tests::name_with_a_line_break_is_rejected`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `camera::tests::name_with_a_line_break_is_rejected` -> `left: Ok(CameraName("Sala\nPrincipal")) right: Err(LineBreak)`
- green: `text.contains(['\n','\r'])` -> `LineBreak`. Suite (skip us2) -> passed=47 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 49: U33

- test: `onvif::tests::digest_matches_the_known_ws_security_vector`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::digest_matches_the_known_ws_security_vector` -> `left: "" right: "tuOSpGlFlIXsozq4HFNeeGeFLEI="` (stub devolvia vacio; vector de la especificacion WS-Security UsernameToken Profile 1.0)
- green: `Base64(SHA1(nonce_decodificado + created + password))` con `sha1`/`base64` (dependencias ya presentes). Suite (skip us2) -> passed=48 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 50: U34

- test: `onvif::tests::created_is_the_local_time_plus_the_camera_offset_in_utc`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::created_is_the_local_time_plus_the_camera_offset_in_utc` -> `left: "" right: "2024-03-09T14:30:00Z"`
- green: `created_at` con `civil_from_days` (Hinnant). Suite (skip us2) -> passed=49 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 51: U35

- test: `onvif::tests::a_password_with_accents_is_digested_as_utf8_bytes`
- red: n/a: paso a la primera (ya cubierto por la implementacion de U33; `str::as_bytes` es UTF-8). Valor esperado calculado aparte con python/hashlib: `GeAJRfANo0+zXjzBhDIpMoxOmHA=`
- green: sin cambio. Chequeo de mutante: `password.chars().map(|c| c as u8)` -> el test FALLA (`left: "aoVT2t/62Qp5DRTfTM3j6mEx2PA="`); restaurado; suite passed=50 failed=0
- refactor: none needed
- notes: Test que pasa a la primera: validado con mutante deliberado, sin rojo previo.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 52: U36

- test: `onvif::tests::camera_utc_time_becomes_the_offset_from_the_local_clock`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::camera_utc_time_becomes_the_offset_from_the_local_clock` -> `left: Ok(0) right: Ok(5)` (stub devolvia `Ok(0)`)
- green: `clock_offset` con `days_from_civil`; nuevo modulo `xml.rs` (`element_texts`, `first_text`). Suite (skip us2) -> passed=51 failed=0
- refactor: `discovery::element_texts` movido a `xml.rs` y compartido (suite passed=51 failed=0 tras el movimiento)
- commit: none (uncommitted, user has not asked for commits)

## Cycle 53: U37

- test: `onvif::tests::device_information_gives_model_and_serial_number`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::device_information_gives_model_and_serial_number` -> `left: Ok(DeviceInfo { model: "", serial: "" }) right: Ok(DeviceInfo { model: "IPC-100", serial: "SN-0001" })`
- green: `parse_device_info` con `element_texts`. Suite (skip us2) -> passed=52 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 54: U38

- test: `onvif::tests::http_401_is_credentials_rejected`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::http_401_is_credentials_rejected` -> `left: Ok("") right: Err(CredentialsRejected)`
- green: `interpret_response`: 401 -> `CredentialsRejected`. Suite (skip us2) -> passed=53 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 55: U39

- test: `onvif::tests::a_not_authorized_fault_with_http_400_or_500_is_credentials_rejected`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::a_not_authorized_fault_with_http_400_or_500_is_credentials_rejected` -> `assertion left == right failed: 400  left: Ok("") right: Err(CredentialsRejected)`
- green: `is_not_authorized(body)` busca un texto que termine en `:NotAuthorized`. Suite (skip us2) -> passed=54 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 56: U40

- test: `onvif::tests::timeout_or_refused_connection_is_unreachable`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::timeout_or_refused_connection_is_unreachable` -> `left: Ok("") right: Err(Unreachable)`
- green: `Err(_)` -> `Unreachable`. Suite (skip us2) -> passed=55 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 57: U41

- test: `onvif::tests::a_reply_with_invalid_xml_is_a_protocol_error`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::a_reply_with_invalid_xml_is_a_protocol_error` -> `left: Ok("") right: Err(ProtocolError)`
- green: 200 con cuerpo: se valida con `element_texts`, mal formado -> `ProtocolError`, bien formado -> `Ok(cuerpo)`. Suite (skip us2 y el test de U42 ya escrito) -> passed=56 failed=0
- refactor: none needed
- notes: El test de U42 se escribio en la misma edicion que el verde de U41; la corrida verde de U41 lo excluyo con `--skip profiles_give_resolution` (no se oculto ningun rojo: U42 se vio rojo a continuacion).
- commit: none (uncommitted, user has not asked for commits)

## Cycle 58: U42

- test: `onvif::tests::profiles_give_resolution_and_codec_for_each_profile`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::profiles_give_resolution_and_codec_for_each_profile` -> `left: Ok([]) right: Ok([Profile { token: "main", codec: H264, width: 1920, height: 1080 }, ...])`
- green: `parse_profiles` con `quick_xml::Reader` (atributo `token`, `Encoding`, `Width`, `Height`). Suite (skip us2) -> passed=57 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 59: U43

- test: `onvif::tests::grid_is_the_smallest_h264_profile_and_full_the_largest`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::grid_is_the_smallest_h264_profile_and_full_the_largest` -> `called Result::unwrap() on an Err value: NoCompatibleStream` (stub `select_profiles` siempre `Err`)
- green: `min_by_key`/`max_by_key` por pixeles. Suite (skip us2) -> passed=58 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 60: U44

- test: `onvif::tests::with_a_single_h264_profile_grid_and_full_are_the_same`
- red: n/a: paso a la primera. Mutante deliberado (`max_by_key(..).filter(|_| profiles.len() > 1)`) -> FALLA (`unwrap` sobre `None`); restaurado
- green: sin cambio
- refactor: none needed
- notes: Test que pasa a la primera, validado con mutante.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 61: U45

- test: `onvif::tests::profiles_that_are_not_h264_are_ignored_when_choosing`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::profiles_that_are_not_h264_are_ignored_when_choosing` -> `left: "tiny" right: "sub"`
- green: filtro `codec == Codec::H264` antes de min/max. Suite (skip us2) -> passed=60 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 62: U46

- test: `onvif::tests::without_h264_profiles_there_is_no_compatible_stream`
- red: n/a: paso a la primera. Mutante (`_ => Err(ProtocolError)`) -> FALLA (`left: Err(ProtocolError)`); restaurado
- green: sin cambio
- refactor: none needed
- notes: Test que pasa a la primera, validado con mutante.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 63: U47

- test: `onvif::tests::the_stream_uri_is_kept_without_user_or_password_even_if_the_camera_sends_them`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::the_stream_uri_is_kept_without_user_or_password_even_if_the_camera_sends_them` -> panic en `unwrap()` de `parse_stream_uri` (stub `Err(ProtocolError)`)
- green: `parse_stream_uri` + `strip_userinfo`. Suite (skip us2) -> passed=62 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 64: U48

- test: `store::tests::saving_writes_version_1_and_the_password_as_base64_of_the_protected_blob`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::saving_writes_version_1_and_the_password_as_base64_of_the_protected_blob` -> `left: Null right: 1` (stub `to_json` devolvia `{}`)
- green: `to_json` escribe `version` y `password_protected` = base64(protector.protect(pass)). Suite (skip us2) -> passed=63 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 65: U49

- test: `store::tests::the_saved_json_contains_neither_the_plain_password_nor_its_plain_base64`
- red: n/a: paso a la primera. Mutante (guardar la contrasena sin pasar por el protector) -> FALLA; restaurado
- green: sin cambio
- refactor: none needed
- notes: Test que pasa a la primera, validado con mutante.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 66: U50

- test: `store::tests::saving_and_loading_again_returns_the_same_cameras`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::saving_and_loading_again_returns_the_same_cameras` -> `left: [] right: [("urn:uuid:1", "Entrada", ..., "clave-Ñ", ...), ...]`
- green: registros serde `CameraRecord`/`FileRecord`, `load_store` camino feliz. Suite (skip us2) -> passed=65 failed=0
- refactor: fmt
- commit: none (uncommitted, user has not asked for commits)

## Cycle 67: U51

- test: `store::tests::unknown_camera_fields_are_kept_when_saving`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::unknown_camera_fields_are_kept_when_saving` -> `left: Null right: 3`
- green: `#[serde(flatten)] extra` en `CameraRecord` y en `SavedCamera.extra`. Suite (skip us2) -> passed=66 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 68: U52

- test: `store::tests::a_duplicate_device_id_keeps_the_first_and_warns`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::a_duplicate_device_id_keeps_the_first_and_warns` -> `left: ["Primera", "Segunda"] right: ["Primera"]`
- green: bucle en `load_store` que descarta el duplicado y emite `DuplicateDevice`. Suite (skip us2) -> passed=67 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 69: U53

- test: `store::tests::a_newer_file_version_loads_empty_and_the_store_refuses_to_overwrite_it`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::a_newer_file_version_loads_empty_and_the_store_refuses_to_overwrite_it` -> `assertion failed: loaded.store.cameras().is_empty()`
- green: `version > 1` -> vacio, `NewerVersion`, `read_only`; `remove_camera` devuelve `ReadOnly`. Suite (skip us2) -> passed=68 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 70: U54

- test: `store::tests::invalid_json_is_quarantined_loads_empty_and_warns`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::invalid_json_is_quarantined_loads_empty_and_warns` -> `left: [] right: [CorruptFileQuarantined]`
- green: JSON invalido -> `quarantine_corrupt()` + aviso. Suite (skip us2) -> passed=69 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 71: U55

- test: `store::tests::a_read_error_is_treated_like_a_corrupt_file`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::a_read_error_is_treated_like_a_corrupt_file` -> `left: [] right: [CorruptFileQuarantined]`
- green: `Err` de lectura -> mismo camino que archivo danado. Suite (skip us2) -> passed=70 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 72: U56

- test: `store::tests::without_a_file_the_store_loads_empty_with_no_warning`
- red: n/a: paso a la primera. Mutante (`Ok(None) => return quarantined(..)`) -> FALLA (`left: [CorruptFileQuarantined] right: []`); restaurado
- green: sin cambio
- refactor: none needed
- notes: Test que pasa a la primera, validado con mutante.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 73: U57

- test: `store::tests::an_undecryptable_password_leaves_that_camera_auth_failed_and_loads_the_rest`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::an_undecryptable_password_leaves_that_camera_auth_failed_and_loads_the_rest` -> `assertion left == right failed  left: 1 right: 2`
- green: la contrasena que no se descifra deja `auth_failed = true`, password vacio y aviso `UndecryptablePassword`; se cargan las demas. Suite (skip us2) -> passed=72 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 74: U104 (nuevo)

- test: `onvif::tests::inspecting_a_camera_returns_its_grid_and_full_streams_with_authenticated_requests`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::inspecting_a_camera_returns_its_grid_and_full_streams_with_authenticated_requests` -> panic en `unwrap()` (stub `inspect_camera` devolvia `Err(Unreachable)`)
- green: `inspect_camera`: `GetSystemDateAndTime` sin autenticar, luego `GetDeviceInformation`, `GetProfiles`, `GetStreamUri` por perfil con `UsernameToken` (nonce de 16 bytes del `Rng`, digest, nunca la contrasena). Suite (skip us2) -> passed=73 failed=0
- refactor: none needed
- notes: Comportamiento agregado a la lista: cubre T042 (construccion de sobres), que ningun U33-U47 cubria por separado.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 75: U58

- test: `store::tests::with_15_cameras_the_16th_can_be_added_and_the_17th_is_rejected`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::with_15_cameras_the_16th_can_be_added_and_the_17th_is_rejected` -> `left: Err(Camera(Unreachable)) right: Ok(())` (stub `add_camera`)
- green: `add_camera`: limite `MAX_CAMERAS`, `inspect_camera`, alta y `persist` (una escritura atomica). Suite (skip us2) -> passed=74 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 76: U59

- test: `store::tests::adding_a_saved_device_id_updates_its_address_instead_of_duplicating`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::adding_a_saved_device_id_updates_its_address_instead_of_duplicating` -> `left: 2 right: 1`
- green: si el `device_id` existe se actualiza en sitio (url, credenciales, streams); `commit(snapshot)` revierte si falla el guardado. Suite (skip us2) -> passed=75 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 77: U60

- test: `store::tests::every_change_makes_exactly_one_atomic_write`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::every_change_makes_exactly_one_atomic_write` -> panic en `unwrap()` de `rename_camera` (stub `NotFound`); la asercion de escritura tras agregar ya pasaba
- green: `rename_camera`, `update_credentials`, `remove_camera` con `index_of`+`commit`. Suite (skip us2) -> passed=76 failed=0
- refactor: none needed
- notes: Un solo test para los cuatro cambios (la conducta es una); el verde implemento tres operaciones a la vez con la implementacion obvia.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 78: U61

- test: `store::tests::renaming_with_an_invalid_name_leaves_the_store_and_the_file_unchanged`
- red: n/a: paso a la primera (el nombre se valida antes de mutar). Mutante (nombre invalido reemplazado por uno valido) -> FALLA (`left: Ok(()) right: Err(InvalidName(Empty))`); restaurado
- green: sin cambio
- refactor: none needed
- notes: Test que pasa a la primera, validado con mutante.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 79: U62

- test: `store::tests::new_credentials_rejected_by_the_camera_keep_the_previous_password`
- red: n/a: paso a la primera. Mutante (ignorar el resultado de `inspect_camera`) -> FALLA (`left: Ok(()) right: Err(Camera(CredentialsRejected))`); restaurado. Suite (skip us2) -> passed=78 failed=0
- green: sin cambio
- refactor: none needed
- notes: Test que pasa a la primera, validado con mutante.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 80: U105 (nuevo)

- test: `store::tests::a_saved_camera_seen_at_a_new_address_is_refreshed_with_its_stored_credentials`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `store::tests::a_saved_camera_seen_at_a_new_address_is_refreshed_with_its_stored_credentials` -> `left: Err(NotFound) right: Ok(())` (stub `refresh_address`)
- green: `refresh_address`: reinspecciona con las credenciales ya guardadas en la nueva URL, actualiza `service_url` y streams, una escritura. Suite (skip us2) -> passed=79 failed=0
- refactor: none needed
- notes: Comportamiento agregado: A20 pide actualizar la IP 'sin pedir credenciales'; U59 solo cubre el alta con `device_id` repetido.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 81: U106 (nuevo)

- test: `onvif::tests::indented_profiles_parse_like_compact_ones`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `onvif::tests::indented_profiles_parse_like_compact_ones` -> `left: Ok([Profile { token: "main", codec: Unsupported(""), width: 0, height: 0 }, ...]) right: Ok([... codec: H264, width: 1920 ...])`
- green: `Event::End` limpia el elemento actual (el texto en blanco entre elementos pisaba el codec). Suite completa -> TOTAL passed=93 failed=0 (acceptance incluida)
- refactor: none needed
- notes: Bug descubierto por los tests de aceptacion A6 etc. con los fixtures con sangria (`NoCompatibleStream`); se agrego primero el test unitario rojo.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 82: cierre del bucle externo US2 (A6, A7, A8, A9, A10, A20, A23, A25, A28, A29, A31)

- test: ``us2_credentials::*` (13 tests de aceptacion)`
- red: ver Cycle 45; antes de U106 la suite completa mostraba `us2_credentials` con 11 de 13 FAILED (`Err(Camera(NoCompatibleStream))` por el parser de perfiles con fixtures con sangria)
- green: tras U106, suite completa `docker compose run --rm dev cargo test --locked --workspace` -> TOTAL passed=93 failed=0 (34+... unitarios, 21 de aceptacion, 1 de integracion, 1 de app); los 13 tests de US2 pasan sin editar ninguno
- refactor: none needed
- notes: Ningun test de aceptacion se modifico para pasar. A28 prueba 'registros capturados' con las representaciones `Debug` de `Store`, de los errores y de los sobres SOAP enviados: el dominio no tiene otra fuente de registros; el registro a archivo se prueba en U98/U108. A29 revisa que todo sobre autenticado lleve el usuario ingresado y que el sobre no contenga la contrasena.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 83: U92 HttpSoapTransport devuelve el estado 401 del servidor falso

- test: ``soap_http::http_transport_returns_the_401_status_of_the_fake_server` (tests/integration/soap_http.rs)`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `soap_http::http_transport_returns_the_401_status_of_the_fake_server` -> panic en `unwrap()` del `Err(Unreachable)` del stub (1 failed; `cargo test -p nvr-tests --test integration`)
- green: `HttpSoapTransport::post` con `ureq::AgentBuilder::timeout`, `send_string`; `Error::Status` tambien devuelve estado y cuerpo; `Error::Transport` -> `Unreachable`. Suite completa -> TOTAL passed=96 failed=0
- refactor: none needed
- notes: Se escribieron en la misma pasada los tres tests de soap_http (U92, U93, U107) antes del primer rojo: desviacion de 'un test a la vez'. El rojo de U92 si se vio antes del codigo; U93 paso contra el stub (el stub ya devolvia `Unreachable`) y U107 fallo; ver ciclos 84.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 84: U93 tiempo agotado y U107 respuesta valida (HttpSoapTransport)

- test: ``soap_http::http_transport_times_out_when_the_server_does_not_answer`, `soap_http::http_transport_returns_status_and_body_of_a_valid_response``
- red: U93: n/a (paso contra el stub; no es un rojo valido). U107: fallo junto con U92 por el mismo stub
- green: sin cambio adicional. Mutante deliberado para U93 (quitar `.timeout(timeout)`) -> el test FALLA en `assert!(started.elapsed() < 1200ms)` (1.50 s); restaurado y verde
- refactor: none needed
- notes: U93 y U107 son test-after respecto del codigo de U92 (U107 id nuevo, agregado: T038 pide el caso de respuesta valida). El servidor falso retiene el socket 1,5 s (unico sleep real, limite externo).
- commit: none (uncommitted, user has not asked for commits)

## Cycle 85: U94 FsConfigStorage::write_atomic deja el contenido nuevo y ningun .tmp

- test: ``fs_storage::write_atomic_leaves_the_new_content_and_no_tmp_file``
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `fs_storage::write_atomic_leaves_the_new_content_and_no_tmp_file` -> `left: Err(IoError) right: Ok(None)` (stub)
- green: `read` (NotFound -> `Ok(None)`), `write_atomic` = `<archivo>.tmp` + `rename`, crea el directorio. Suite (sin el test de U95 ya escrito) -> TOTAL passed=97 failed=0
- refactor: none needed
- notes: El test de U95 estaba escrito en la misma edicion; la corrida verde de U94 lo excluyo con `--skip quarantine_renames` y U95 se vio en rojo a continuacion.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 86: U95 FsConfigStorage::quarantine_corrupt renombra a cameras.json.bak-AAAAMMDD-HHMMSS

- test: ``fs_storage::quarantine_renames_the_file_with_a_utc_timestamp``
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `fs_storage::quarantine_renames_the_file_with_a_utc_timestamp` -> panic en `unwrap()` de `quarantine_corrupt` (stub `Err(IoError)`)
- green: rename con sello UTC: `nvr_domain::onvif::created_at` reformateado (`T`->`-`, sin `-`/`:`/`Z`), sin crates nuevos; reloj inyectable. Suite completa -> TOTAL passed=98 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 87: U98 el registro reemplaza usuario y contraseña de una URL RTSP por ***

- test: ``logging::tests::user_and_password_of_an_rtsp_url_are_replaced_by_stars` (crates/nvr-infra/src/logging.rs)`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `logging::tests::user_and_password_of_an_rtsp_url_are_replaced_by_stars` -> `left: "abriendo rtsp://admin:clave-Ñ@192.168.1.5:554/stream1 ..." right: "abriendo rtsp://***@192.168.1.5:554/stream1 ..."`
- green: `redact_urls`. Suite completa -> TOTAL passed=99 failed=0
- refactor: none needed
- notes: Desviacion de ubicacion: U98 es un test unitario dentro de logging.rs (T051 lo pide asi) aunque la lista lo agrupaba con `tests/integration/`. La redaccion produce `rtsp://***@host` (usuario y contrasena juntos).
- commit: none (uncommitted, user has not asked for commits)

## Cycle 88: U99 el registro rota al superar el limite y conserva como maximo 3 archivos

- test: ``log_rotation::log_rotates_past_the_limit_and_keeps_at_most_three_files` (tests/integration/log_rotation.rs)`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `log_rotation::log_rotates_past_the_limit_and_keeps_at_most_three_files` -> `left: [] right: ["nvr-kuki.log", "nvr-kuki.log.1", "nvr-kuki.log.2"]` (stub `append` no escribia)
- green: `RotatingFile::append` con `rotate()`; la prueba usa limite 1000 B (la app usa 1 MB x 3 con `standard`). Suite completa -> TOTAL passed=100 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 89: U108 RotatingFile::append nunca escribe credenciales de URLs (nuevo)

- test: ``log_rotation::appended_lines_never_contain_url_credentials``
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `log_rotation::appended_lines_never_contain_url_credentials` -> `left: "abriendo rtsp://admin:clave-Secreta@192.168.1.5:554/s1\n" right: "abriendo rtsp://***@192.168.1.5:554/s1\n"`
- green: `append` aplica `redact_urls`. Suite completa -> TOTAL passed=101 failed=0
- refactor: none needed
- notes: Comportamiento agregado: U98 probaba la funcion pero nada garantizaba que el escritor la usara. `FileLogger` (implementa `log::Log`, solo pegamento) no tiene test propio.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 90: A11 / U89 el campo de contraseña empieza oculto

- test: ``screens::credentials::tests::password_field_starts_hidden_and_the_show_button_toggles_it` (A11), `screens::credentials::tests::the_password_field_starts_hidden` (U89)`
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `screens::credentials::tests::the_password_field_starts_hidden` -> `assertion failed: !CredentialsForm::new().is_password_visible()` (A11 tambien rojo: panic `empieza oculto`; stub `is_password_visible` devolvia `true`; 1 failed; `-p nvr-app --bin nvr-kuki`)
- green: `is_password_visible` devuelve `show_password` (inicial `false`). Suite completa -> TOTAL passed=103 failed=0 (A11 y U89 pasan)
- refactor: none needed
- notes: A11 es 'estado de pantalla' (mas debil que un end-to-end): prueba el struct `CredentialsForm`, no el render de egui.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 91: U90 Mostrar hace visible la contraseña y alternar de nuevo la oculta

- test: ``screens::credentials::tests::show_makes_the_password_visible_and_toggling_again_hides_it``
- red: n/a: paso a la primera (el `toggle_password_visible` ya estaba escrito en el stub de A11). Mutante deliberado (`show_password = false`) -> FALLA (panic en la primera asercion); restaurado; suite -> TOTAL passed=104 failed=0
- green: sin cambio
- refactor: none needed
- notes: Test que pasa a la primera, validado con mutante.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 92: U109 store_message da mensajes en español con accion sugerida (nuevo)

- test: ``messages::tests::store_errors_have_spanish_messages_with_a_suggested_action``
- red: guarded single command from tdd-profile.md (via `red.sh` wrapper, same command) with name `messages::tests::store_errors_have_spanish_messages_with_a_suggested_action` -> `left: "" right: "Usuario o contraseña incorrectos. Revisa los datos e intenta de nuevo."` (stub devolvia vacio)
- green: `store_message`: `Camera(e)` delega en `user_message`; mensajes para limite, nombre, no encontrada, solo lectura y guardado. Suite completa -> TOTAL passed=105 failed=0
- refactor: el `use NameError` pasa solo al modulo de pruebas (suite verde: passed=105 failed=0)
- notes: Comportamiento agregado para la pantalla de credenciales (FR-016): la pantalla no contiene reglas, solo muestra `store_message`.
- commit: none (uncommitted, user has not asked for commits)

## Phase 4 (US2) scaffolding and notes (not behaviors)

- T040: fixtures `tests/fixtures/onvif/{get_system_date_and_time,get_device_information,get_profiles_h264_h265,get_profiles_h265_only,get_stream_uri_main,get_stream_uri_sub,fault_not_authorized}.xml`, usados por `FakeCamera` en `tests/acceptance/doubles.rs`. Sin marcador de comportamiento: queda sin marcar en tasks.md.
- Cambio de puerto: `Clock::unix_secs(&self) -> i64` (hora de pared UTC). `Instant` no da fecha y el `Created` del `UsernameToken` la necesita; se agrego al trait y a `FakeClock`. Es un cambio del contrato `domain-ports.md` (a reflejar en el documento).
- API elegida: `Store::{add_camera, update_credentials, rename_camera, remove_camera, refresh_address}` con `Env { soap, clock, rng, protector, storage }` en vez de funciones libres con cinco argumentos. El servicio Media se llama en la misma `service_url` que Device (contracts/onvif-usage.md no indica descubrir el endpoint de Media con `GetCapabilities`).
- T050: `crates/nvr-infra/src/dpapi.rs` (`cfg(windows)`), sin test (no es comportamiento, no se puede ejecutar en Docker). `docker compose run --rm build` compila (windows-sys 0.52). Sin marcador: queda sin marcar.
- T052: `crates/nvr-app/src/screens/credentials.rs` (`CredentialsScreen`: agregar, validar en hilo aparte, error y reintento sin volver a buscar, renombrar, cambiar contraseña, eliminar), `search.rs` (boton "Agregar", `set_saved`, `take_picked`), `app.rs` y `main.rs` (carga del almacen, `SystemClock`, `config_dir`, `FileLogger::init`; en Linux el protector es `UnavailableProtector`, guardar falla a la vista). Render sin tests (egui 0.28 sin arnes).
- La suite de cada ciclo de unidad uso `-- --skip us2_credentials::` mientras los 13 tests de aceptacion US2 estaban rojos por diseno; el cierre uso la suite completa.
- No se agrego ninguna dependencia.

## Cycles 93-96: U110, U111, U112, U113 (mutantes de cargo-mutants, test-after admitido)

- tests: `onvif::tests::dates_convert_both_ways_across_leap_years_and_month_edges` (U110), `onvif::tests::userinfo_is_stripped_only_from_the_authority` (U111), `onvif::tests::each_authenticated_request_carries_a_fresh_16_byte_nonce` (U112), `onvif::tests::profile_size_is_the_pixel_count_not_a_sum_of_sides` (U113) (nuevos; comportamientos agregados al final de la serie U)
- red: n/a, test-after. `cargo mutants -p nvr-domain --output /tmp` (275 mutantes): 227 caught, 28 missed, 18 unviable, 2 timeouts (los 2 timeouts son los bucles de `percent_decode` ya conocidos). Los 28 missed: aritmetica de `civil_from_days`/`days_from_civil` (solo una fecha probada), `strip_userinfo`, `new_nonce` (-> "xyzzy"/vacio) y `select_profiles` (`*` -> `+`). Los tests nuevos pasaron a la primera.
- green: sin cambio de produccion salvo el refactor de `strip_userinfo` (ver abajo). Re-run solo `onvif.rs`: 177 mutantes, 171 caught, 1 missed (`&&` -> `||` en `strip_userinfo`), 5 unviable. Suite -> TOTAL passed=109 failed=0
- refactor: `strip_userinfo` reescrito con `split_once('/')` + `host_of` (sin la condicion redundante `path.is_empty() && !rest.contains('/')`), y se agrego la asercion de barra final `rtsp://h:554/` a U111; suite verde (passed=109)
- notes: el resultado de la corrida completa final esta en el informe final de la sesion.
- commit: none (uncommitted, user has not asked for commits)

## Phase 4 gate (T094-T099) and final run

- Suite completa `docker compose run --rm dev cargo test --locked --workspace` -> TOTAL passed=109 failed=0 (A6-A11 verdes); `docker compose run --rm lint` limpio; `docker compose run --rm build` compila (incluye DPAPI).
- `cargo mutants -p nvr-domain --output /tmp` (final): 275 mutantes, 255 caught, 0 missed, 18 unviable, 2 timeouts (bucles de `percent_decode`, ya conocidos).

## Cycle 97: U116 solo IPv4 privadas de la lista de direcciones (nuevo)

- test: ``discovery::tests::only_private_ipv4_addresses_are_kept_from_an_interface_list``
- red: guarded single command from tdd-profile.md with that name -> `left: [] right: [192.168.1.20, 10.0.0.5]` (stub `lan_ipv4_only` devolvia vacio)
- green: `lan_ipv4_only` (IPv4 + `is_lan_address`, sin repetidos). Glue delgado `nvr_infra::udp::local_lan_interfaces` con `if-addrs` 0.15 (sin MSRV declarado; compila en 1.77.2; reusa windows-sys 0.61.2 ya en el lock). `primary_interface()` de main.rs reemplazado. Cargo.lock: solo se agrego `if-addrs` (diff verificado). Suite -> verde; `docker compose run --rm build` compila; DLL nueva en el .exe: `iphlpapi.dll` (ok en Win7)
- refactor: none needed
- notes: el glue (`if_addrs::get_if_addrs`) no tiene test: es una llamada al SO.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 98: U114 Media se llama en el XAddr de GetCapabilities (nuevo)

- test: ``onvif::tests::media_calls_go_to_the_media_xaddr_from_get_capabilities``
- red: guarded single command -> `left: [] right: ["http://192.168.1.64/onvif/device_service"]` (nunca se enviaba GetCapabilities)
- green: `inspect_camera` envia `GetCapabilities` (Media) tras `GetDeviceInformation` y usa `parse_media_xaddr` para `GetProfiles`/`GetStreamUri`. Los 12 tests de aceptacion US2 quedaron rojos porque `FakeCamera` no respondia `GetCapabilities`: se extendio el doble (fixture `tests/fixtures/onvif/get_capabilities_media.xml`) sin tocar aserciones. Suite -> verde
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 99: U115 sin XAddr de Media se usa la URL Device (nuevo)

- test: ``onvif::tests::without_a_media_xaddr_media_calls_use_the_device_url``
- red: n/a: paso a la primera (el respaldo `unwrap_or_else` del ciclo 98 ya lo cubria). Validado por cargo-mutants (ver cierre).
- green: sin cambio
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 100: U117 XAddr de Media fuera de la LAN se ignora (nuevo, FR-002)

- test: ``onvif::tests::a_media_xaddr_outside_the_lan_is_ignored_in_favor_of_the_device_url``
- red: guarded single command -> `left: ["http://8.8.8.8/onvif/media_service"] right: ["http://192.168.1.64/onvif/device_service"]`
- green: el `XAddr` pasa por `first_lan_service` (ahora `pub(crate)`); si no es IPv4 de la LAN se usa la URL Device. Suite -> verde (79 unit + 21 acc + 8 int), lint limpio
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Phase 5 (US3) session: start

- baseline: `docker compose run --rm dev cargo test --locked --workspace` -> 113 passed, 0 failed (4 app + 79 domain + 1 infra + 21 acceptance + 8 integration), lint y build verdes segun el cierre de la fase US2.
- Los comandos de un solo test usan el `single` guardado de `tdd-profile.md` (envuelto en `.git/info/tdd-single.sh`, no versionado). La suite de los ciclos de unidad uso `-- --skip us3_live_view::...` mientras los tests de aceptacion US3 estaban rojos por diseno; los cierres usan la suite completa.
- API elegida (cambia el contrato `domain-ports.md`): `CameraSession::new(&SavedCamera)`, `step(&mut SessionEnv)` (un paso por llamada) y `status()`. `SessionEnv { source, decoder, clock, rng, sink: &mut dyn FnMut(Frame) }`. Cada paso espera como mucho 500 ms (`READ_TIMEOUT`) para que el hilo de la app pueda cancelar; la espera entre intentos avanza con `Clock::sleep` en tramos de 500 ms.

## Cycle 101: A12 cuatro camaras guardadas -> cuatro sesiones Live con cuadros (outer)

- test: `us3_live_view::four_saved_cameras_have_four_live_sessions_delivering_frames` (new, `tests/acceptance/us3_live_view.rs`; dobles `FakeFeed`/`FakeDecoder` nuevos en `doubles.rs`, reemplazan a `FakeVideoSource` que nadie usaba)
- red: guarded single command with that name -> `assertion left == right failed left: Connecting right: Live` (stub de `CameraSession::step` vacio para compilar)
- green: ver ciclos 102 y 103; al entregar el cuadro al sink la suite completa quedo verde (116 passed)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 102: U64 Connecting pasa a Live con el primer cuadro decodificado

- test: `session::tests::connecting_becomes_live_with_the_first_decoded_frame` (new)
- red: guarded single command -> `assertion left == right failed: primer cuadro  left: Connecting right: Live`
- green: `step` abre `grid_uri` y, al decodificar un cuadro, pasa a `Live`. Suite (skip us3) -> passed=114 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 103: U75 cada cuadro decodificado se entrega al sink

- test: `session::tests::every_decoded_frame_is_delivered_to_the_sink` (new)
- red: guarded single command -> `left: [] right: [Frame { width: 2, height: 2, ... }, Frame {...}]`
- green: `(env.sink)(frame)` al decodificar. Suite completa -> TOTAL passed=116 failed=0 (A12 verde)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 104: A13 una camara muda 10 s pasa a NoSignal y las otras siguen (outer)

- test: `us3_live_view::a_camera_silent_for_ten_seconds_goes_no_signal_while_the_others_keep_delivering` (new)
- red: guarded single command -> `assertion left == right failed left: Live right: NoSignal`
- green: ver ciclo 105; suite completa -> TOTAL passed=118 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 105: U65 Live sigue Live a los 9,9 s sin datos y pasa a NoSignal a los 10 s

- test: `session::tests::live_stays_live_at_9_9_seconds_without_data_and_goes_no_signal_at_10` (new)
- red: guarded single command -> `assertion left == right failed left: Live right: NoSignal`
- green: `last_data` (reloj inyectado) y `NO_DATA_TIMEOUT` de 10 s al fallar una lectura. Suite -> TOTAL passed=118 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 106: U66 un fallo al abrir el stream pasa de Connecting a NoSignal

- test: `session::tests::a_failure_opening_the_stream_goes_from_connecting_to_no_signal` (new)
- red: guarded single command -> `assertion left == right failed left: Connecting right: NoSignal`
- green: el error de `open` llama a `lose_signal`. Suite -> TOTAL passed=119 failed=0
- refactor: extraido `lose_signal` (suite verde, passed=119)
- commit: none (uncommitted, user has not asked for commits)

## Cycle 107: A14 la camara vuelve y la sesion reconecta sola en < 30 s (outer)

- test: `us3_live_view::a_camera_that_comes_back_reconnects_by_itself_in_under_30_seconds` (new)
- red: a la primera paso (el estado `NoSignal` reabria de inmediato, sin espera). Mutante deliberado no necesario: se agrego al test, antes de tocar codigo, la asercion de "no martilla a la camara" (<= 4 intentos en 12 s) y quedo roja: guarded single command -> `no martilla a la cámara: 1000 intentos en 12 s`
- green: ver ciclos 108 a 112 (espera con tope y jitter); suite completa -> TOTAL passed=125 failed=0
- refactor: none needed
- notes: test fortalecido antes de la implementacion (no se debilito nada); el paso inicial en verde se debio al codigo minimo de los ciclos 102-106.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 108: U67 NoSignal vuelve a Connecting al cumplirse la espera

- test: `session::tests::no_signal_goes_back_to_connecting_when_the_wait_is_over` (new)
- red: guarded single command -> `assertion left == right failed left: Live right: Connecting` (sin espera, reabria y llegaba a Live)
- green: `retry_at` y espera en tramos de `READ_TIMEOUT` mediante `Clock::sleep` (1 s fijo). Suite (skip A14) -> passed=121 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 109: U68 esperas sucesivas 1, 2, 4 y 8 s

- test: `session::tests::successive_waits_are_1_2_4_and_8_seconds` (new)
- red: guarded single command -> `left: [1s, 1s, 1s, 1s] right: [1s, 2s, 4s, 8s]`
- green: contador `failures` y `1 << failures`. Suite (skip A14) -> passed=121 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 110: U69 la espera tope es 15 s

- test: `session::tests::the_wait_is_capped_at_15_seconds` (new)
- red: guarded single command -> `left: [1, 2, 4, 8, 16, 32, 64] right: [1, 2, 4, 8, 15, 15, 15]` (primero rojo por el limite de pasos del helper: se subio de 100 a 1000 en el helper de pruebas para ver la falla real)
- green: `MAX_WAIT` de 15 s. Suite (skip A14) -> passed=122 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 111: U70 el jitter del Rng suma entre 0 y 1 s

- test: `session::tests::the_rng_jitter_adds_between_0_and_1_second_to_each_wait` (new)
- red: guarded single command -> `left: [1000, 2000, 4000, 8000] right: [1250, 2999, 4500, 8000]`
- green: `rng.next_u64() % 1000` ms sumado a la espera. Suite (skip A14) -> passed=123 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 112: U71 al llegar a Live la siguiente espera vuelve a 1 s

- test: `session::tests::reaching_live_resets_the_next_wait_to_one_second` (new)
- red: guarded single command -> `assertion left == right failed left: 4s right: 1s`
- green: `failures = 0` al llegar a `Live`. Suite completa -> TOTAL passed=125 failed=0 (A14 verde)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 113: A15 la cuadricula maximiza el area y mantiene 16:9 (outer)

- test: `us3_live_view::the_grid_maximizes_the_cell_area_and_keeps_16_9_for_any_window_size` (new; 7 cantidades x 6 ventanas, oraculo de fuerza bruta propio del test)
- red: guarded single command -> `1 cámaras en 1920x1080: GridLayout { cols: 0, rows: 0, cell_w: 0.0, cell_h: 0.0 }` (stub `grid_for` que devuelve ceros)
- green: ver ciclos 114 a 120; suite completa -> TOTAL passed=133 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 114: U78 grid_for con 0 camaras no da recuadros

- test: `layout::tests::zero_cameras_give_no_cells` (new)
- red: n/a: paso a la primera (el stub ya devolvia ceros). Mutante deliberado (`cols: 1` en el stub) -> `left: (1, 0)`; restaurado y re-ejecutado en verde.
- green: sin cambio de produccion (la rama `count == 0` quedo escrita en el ciclo 115)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 115: U79 una camara da 1x1 del mayor tamano 16:9 que cabe

- test: `layout::tests::one_camera_gets_the_biggest_16_9_cell_that_fits` (new)
- red: guarded single command -> `left: (0, 0) right: (1, 1)`
- green: `grid_for` con `fit(1, count, ...)` (recuadro = min(ancho/cols, alto/filas * aspecto)). Suite en verde
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 116: U80 cuatro camaras en ventana 16:9 dan 2x2

- test: `layout::tests::four_cameras_in_a_16_9_window_make_a_2_by_2_grid` (new)
- red: guarded single command -> `left: (1, 4) right: (2, 2)`
- green: se recorren todas las columnas y gana el recuadro mas ancho. Suite (skip A15) -> passed=129 failed=0 (al terminar el ciclo 117)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 117: U81 cinco camaras en ventana 16:9 dan 3x2

- test: `layout::tests::five_cameras_in_a_16_9_window_make_a_3_by_2_grid` (new)
- red: guarded single command -> `left: (2, 3) right: (3, 2)` (empate: 2x3 y 3x2 dan el mismo recuadro)
- green: recorrido de mas a menos columnas y `TIE_MARGIN` (1,0001) para que un empate lo gane la cuadricula mas ancha. Suite (skip A15) -> passed=129 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 118: U82 en una ventana alta y angosta se prefieren mas filas

- test: `layout::tests::a_tall_narrow_window_prefers_more_rows_than_columns` (new)
- red: n/a: paso a la primera. Primer intento con datos de prueba equivocados (5 camaras en 400x1000 dan 1x5, que si es el recuadro mayor): `left: (1, 5) right: (2, 3)`; el test aun no habia pasado nunca y se corrigio el dato esperado (6 camaras en 600x900 -> 2x3) por un error de aritmetica del propio test, no del codigo. Mutante deliberado (`>` por `<` en la comparacion) -> `left: (6, 1) right: (2, 3)`; restaurado.
- green: sin cambio de produccion
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 119: U83 dieciseis camaras en ventana 16:9 dan 4x4

- test: `layout::tests::sixteen_cameras_in_a_16_9_window_make_a_4_by_4_grid` (new)
- red: n/a: paso a la primera. Mutante deliberado (`min` por `max` en `fit`) -> `left: (16, 1) right: (4, 4)`; restaurado.
- green: sin cambio de produccion
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 120: U84 los recuadros siempre son 16:9 y caben en la ventana

- test: `layout::tests::cells_are_always_16_9_and_fit_inside_the_window` (new)
- red: n/a: paso a la primera. Mutante deliberado (`cell_h: cell_w / aspect * 1.2`) -> falla la aserción de proporción; restaurado. Suite completa -> TOTAL passed=133 failed=0 (A15 verde)
- green: sin cambio de produccion
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 121: A16 sin camaras guardadas la pantalla inicial es la bienvenida (outer)

- test: `us3_live_view::without_saved_cameras_the_initial_screen_is_the_welcome` (new)
- red: guarded single command -> `assertion left == right failed left: LiveView right: Welcome` (stub `initial_screen` que devuelve `LiveView`)
- green: ver ciclo 122; suite completa -> TOTAL passed=135 failed=0
- notes: `initial_screen` no existia aun (la tarea T074, historia US4, lo implementa); se implemento aqui porque A16 lo exige. T074 queda abierta porque A18 sigue PENDING. Toma `&Store`.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 122: U63 initial_screen es la vista en vivo con al menos una camara y la bienvenida con cero

- test: `store::tests::the_initial_screen_is_live_view_with_a_camera_and_welcome_with_none` (new)
- red: guarded single command -> `assertion left == right failed left: LiveView right: Welcome`
- green: `if store.cameras.is_empty() { Welcome } else { LiveView }` en `store.rs`. Suite completa -> TOTAL passed=135 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 123: A17 ampliar una camara cambia a full_uri y volver restaura grid_uri (outer)

- test: `us3_live_view::zooming_a_live_camera_switches_to_the_full_stream_and_going_back_restores_the_grid` (new)
- red: guarded single command -> `left: ["rtsp://192.168.1.1:554/sub"] right: ["rtsp://192.168.1.1:554/sub", "rtsp://192.168.1.1:554/main"]` (stub `set_zoomed` vacio)
- green: ver ciclos 124-125; suite completa -> TOTAL passed=138 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 124: U74 (1/2) por defecto la sesion abre grid_uri

- test: `session::tests::by_default_the_session_opens_the_grid_uri` (new)
- red: n/a: paso a la primera (el codigo solo conocia `grid_uri`). Mutante deliberado (abrir `full_uri`) -> `left: ["rtsp://192.168.1.64:554/main"] right: ["rtsp://192.168.1.64:554/sub"]`; restaurado.
- green: sin cambio de produccion
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 125: U74 (2/2) ampliada abre full_uri y volver restaura grid_uri

- test: `session::tests::zooming_reopens_the_stream_with_the_full_uri_and_unzooming_restores_the_grid` (new)
- red: guarded single command -> `assertion left == right failed left: Live right: Connecting` (`set_zoomed` vacio)
- green: `full_uri`, `zoomed` y `set_zoomed` (descarta el stream y vuelve a `Connecting` si estaba conectando o en vivo). Suite completa -> TOTAL passed=138 failed=0 (A17 verde)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 126: A33 un codec que no es H.264 deja la camara en Unsupported sin reintentos (outer, tarea T059)

- test: `us3_live_view::a_camera_that_is_not_h264_is_unsupported_and_is_never_retried` (new; fila A33 agregada a la lista para la tarea T059 [U72])
- red: guarded single command -> `assertion left == right failed left: NoSignal right: Unsupported`
- green: ver ciclo 127; suite completa -> TOTAL passed=140 failed=0
- commit: none (uncommitted, user has not asked for commits)

## Cycle 127: U72 un codec que no es H.264 deja la sesion en Unsupported y no reintenta

- test: `session::tests::a_codec_that_is_not_h264_leaves_the_session_unsupported_without_retrying` (new)
- red: guarded single command -> `assertion left == right failed left: NoSignal right: Unsupported`
- green: `StreamError::UnsupportedCodec` al abrir -> `Unsupported`; los estados terminales no hacen nada en `step`. Suite completa -> TOTAL passed=140 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 128: A34 credenciales rechazadas dejan la camara en AuthFailed sin reintentos (outer, tarea T059)

- test: `us3_live_view::rejected_credentials_leave_the_camera_auth_failed_and_are_never_retried` (new; fila A34 para T059 [U73])
- red: guarded single command -> `assertion left == right failed left: NoSignal right: AuthFailed`
- green: ver ciclo 129; suite completa -> TOTAL passed=142 failed=0
- commit: none (uncommitted, user has not asked for commits)

## Cycle 129: U73 un rechazo de credenciales deja la sesion en AuthFailed y no reintenta

- test: `session::tests::rejected_credentials_leave_the_session_auth_failed_without_retrying` (new)
- red: guarded single command -> `assertion left == right failed left: NoSignal right: AuthFailed`
- green: `StreamError::CredentialsRejected` -> `AuthFailed`. Suite completa -> TOTAL passed=142 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 130: U118 un stream que se cierra en Live pasa a NoSignal de inmediato (nuevo)

- test: `session::tests::a_stream_that_closes_while_live_goes_no_signal_at_once` (new)
- red: guarded single command -> `assertion left == right failed left: Live right: NoSignal` (antes solo el plazo de 10 s cambiaba el estado)
- green: `read_stream` clasifica todo error distinto de `Timeout` con `fail` (la misma ruta que los errores al abrir). Suite completa -> TOTAL passed=143 failed=0
- refactor: `step` partido en `wait_to_retry`, `open_stream`, `read_stream`, `fail` y `lose_signal` en el mismo paso (suite verde, passed=143)
- commit: none (uncommitted, user has not asked for commits)

## Cycle 131: U119 una camara guardada que no es H.264 arranca Unsupported (nuevo, T064 `StreamSelection.codec`)

- test: `session::tests::a_saved_camera_that_is_not_h264_starts_unsupported_and_never_opens_a_stream` (new)
- red: guarded single command -> `assertion left == right failed left: Connecting right: Unsupported`
- green: `CameraSession::new` deriva el estado inicial del codec guardado. Suite -> verde (ver ciclo 132)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 132: U120 una camara guardada con contrasena que no se pudo descifrar arranca AuthFailed (nuevo, U57)

- test: `session::tests::a_saved_camera_with_an_undecryptable_password_starts_auth_failed_and_never_opens` (new)
- red: guarded single command -> `assertion left == right failed left: Connecting right: AuthFailed`
- green: `auth_failed` del `SavedCamera` fija el estado inicial. Suite completa -> TOTAL passed=145 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 133: U121 `run` da pasos hasta que quien llama pide parar (nuevo, T064 `CameraSession::run`)

- test: `session::tests::run_keeps_stepping_until_the_caller_asks_to_stop` (new)
- red: guarded single command -> `assertion left == right failed left: 0 right: 4` (stub de `run` vacio)
- green: `loop { step; if until(self) { break } }`. Suite -> verde (ver ciclo 134)
- refactor: none needed
- notes: `run(env, until)` en vez de `run(source, decoder, clock, rng, sink)`: la condicion `until` recibe la sesion para que el hilo de la app lea el estado y aplique `set_zoomed`.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 134: U122 `run` termina solo en un estado terminal (nuevo)

- test: `session::tests::run_returns_by_itself_when_the_session_becomes_terminal` (new)
- red: guarded single command -> `assertion left == right failed: se detiene en el primer estado terminal left: 1001 right: 1`
- green: `run` termina si `until` lo pide o la sesion es terminal (`is_terminal`). Suite completa -> TOTAL passed=147 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 135: U86 el buzon entrega solo el ultimo cuadro publicado

- test: `frames::tests::the_mailbox_delivers_only_the_last_published_frame` (new, `crates/nvr-app/src/frames.rs`)
- red: guarded single command -> `assertion left == right failed left: None right: Some(Frame { width: 1, height: 1, rgba: [2, 2, 2, 2] })` (stub: `publish` vacio)
- green: `publish` guarda el cuadro en un `Arc<Mutex<Option<Frame>>>`. Suite -> verde
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 136: U87 tras tomar el cuadro el buzon queda vacio hasta el siguiente

- test: `frames::tests::after_taking_the_frame_the_mailbox_is_empty_until_the_next_one` (new)
- red: n/a: paso a la primera (`take` ya usaba `Option::take`). Mutante deliberado (`.take()` por `.clone()`) -> `left: Some(Frame {...}) right: None`; restaurado.
- green: sin cambio de produccion
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 137: U88 publicar sobre un cuadro no consumido lo reemplaza sin bloquear

- test: `frames::tests::publishing_over_an_unconsumed_frame_replaces_it_without_blocking` (new)
- red: guarded single command -> `assertion left == right failed left: [false, false, false] right: [false, true, true]` (stub de `publish` que devolvia `false`; el test pide que informe el reemplazo)
- green: `publish` devuelve `replace(frame).is_some()`. Suite completa -> TOTAL passed=150 failed=0
- refactor: none needed
- notes: el buzon no bloquea porque el candado solo se toma para intercambiar el `Option`; el test no puede probar "no bloquea" mas alla de que termina sin consumidor.
- commit: none (uncommitted, user has not asked for commits)

## Cycle 138: T061 clip de prueba (no es un comportamiento)

- `tests/fixtures/video/clip_640x360.h264` (8130 bytes, 10 unidades de acceso: SPS, PPS, IDR y 9 P; un cuadrado rojo que se mueve sobre un degradado), generado una sola vez con el codificador de `openh264` 0.5 (`Encoder::with_config`, 300 kbps, 10 fps) mediante un ejemplo desechable `crates/nvr-infra/examples/gen_clip.rs` (ya borrado; no hay ffmpeg ni dependencias nuevas). Sin marcador de comportamiento: queda sin marcar en `tasks.md`.
- Nota: `cargo run -p nvr-infra --example ...` solo del crate falla al compilar `logging.rs` (`log::set_boxed_logger` pide la feature `std` de `log`, que en el workspace activa otro crate): se compilo con `cargo build --workspace --examples`. Preexistente, no se toco.

## Cycle 139: U97 OpenH264Decoder produce un cuadro RGBA de 640x360 desde el clip

- test: `rtsp_decode::the_decoder_turns_the_test_clip_into_an_rgba_frame_of_640_by_360` (new, `tests/integration/rtsp_decode.rs`; trocea el clip Annex-B en unidades de acceso)
- red: guarded single command -> `el primer cuadro (SPS + PPS + IDR) se decodifica` (el stub `OpenH264Decoder::decode` devolvia `Ok(None)`)
- green: `Decoder::new(OpenH264API::from_source())`, `decode` y `write_rgba8` en `crates/nvr-infra/src/h264.rs`. Suite completa -> TOTAL passed=151 failed=0
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 140: U123 cada estado sin video tiene su texto en espanol (nuevo, estado de pantalla)

- test: `screens::grid::tests::each_status_without_video_has_its_spanish_label` (new, `crates/nvr-app/src/screens/grid.rs`)
- red: guarded single command -> `assertion left == right failed left: None right: Some("Conectando…")` (stub `status_text` que devolvia `None`)
- green: `match` de `CameraStatus` a "Conectando…", "Sin señal", "Formato no compatible", "Revisar contraseña" y `None` para `Live`. Suite -> verde (ver cierre)
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## T069/T070 pantalla de cuadricula y bienvenida (glue, no son comportamientos)

- `crates/nvr-app/src/screens/grid.rs` (`GridScreen`: un hilo por sesion que corre `CameraSession::run` con puertos propios, buzon `FrameMailbox` por recuadro, textura solo cuando `take()` devuelve un cuadro nuevo, nombre y estado por recuadro, clic en un recuadro `Live` lo amplia y "Volver a todas las cámaras" lo restaura; soltar la pantalla pide parar los hilos, que terminan solos en <= 500 ms), `screens/welcome.rs` (boton "Buscar cámaras"), `app.rs` (navegacion Bienvenida / Vista en vivo / Buscar cámaras; arranque con `initial_screen`) y `main.rs` (fabrica de puertos). Sin test propio: no hay arnes de UI en egui 0.28 (se valida con el quickstart). Sin marcador de comportamiento: T069 y T070 quedan sin marcar en `tasks.md`.
- DESVIACION: `main.rs` usa un `UnwiredVideoSource` que siempre falla (toda camara queda "Sin señal") hasta que entre el adaptador de U96, que necesita `futures` como dependencia directa (ver ciclo 142). Las otras piezas de la vista en vivo (sesiones, buzon, decodificador, cuadricula) estan cableadas.
- Con una camara ampliada, los hilos de las otras siguen decodificando (publican en su buzon, que la interfaz no consume).

## Cycle 141: U124 una cuadricula con recuadros apenas mas grandes gana a una mas ancha (nuevo, test-after)

- test: `layout::tests::a_grid_with_a_slightly_bigger_cell_beats_a_wider_one`
- red: n/a, test-after. `cargo mutants -p nvr-domain --file session.rs --file layout.rs --output /tmp` (45 mutantes): 33 caught, 1 missed, 10 unviable, 1 timeout. El missed: `layout.rs:30` `replace * with +` en `best.cell_w * TIE_MARGIN`. El timeout: `session.rs:118` `||` por `&&` en `run` (bucle infinito, equivale a atrapado). Con el test nuevo, el mutante `*` -> `+` falla: `left: (2, 1) right: (1, 2)`; restaurado y re-ejecutado en verde.
- green: sin cambio de produccion
- refactor: none needed
- commit: none (uncommitted, user has not asked for commits)

## Cycle 142: U96 RetinaVideoSource contra un servidor RTSP falso: BLOCKED por una dependencia

- Hecho y validado fuera del repo (copia en el directorio temporal de la sesion, mismas imagenes y volumenes Docker): `crates/nvr-infra/src/rtsp.rs` (`RetinaVideoSource` con retina 0.4.11 sobre tokio de 2 hilos, TCP interleaved, credenciales por autenticacion Basic/Digest de RTSP, SPS/PPS de avcC + NAL con longitud -> Annex-B para OpenH264, mapeo 401 -> `CredentialsRejected`, codec no H.264 -> `UnsupportedCodec`) y el servidor RTSP falso en `tests/integration/rtsp_decode.rs` (OPTIONS/DESCRIBE con SDP y `sprop-parameter-sets`/SETUP interleaved/PLAY y paquetes RTP por TCP del clip, con 401 + Basic). En la copia: `cargo test` 8 + 106 + 1 + 29 + 11 en verde (incluidos `the_rtsp_source_delivers_the_access_units_of_the_fake_server` y `the_rtsp_source_reports_rejected_credentials`), `clippy -D warnings` limpio y `cargo build --release --target x86_64-pc-windows-gnu -p nvr-app` compila.
- Bloqueo: `retina::client::Demuxed` solo se lee con `futures::StreamExt::next()`, y `futures` no es dependencia directa de `nvr-infra` (esta en `Cargo.lock` solo como dependencia de retina). Anadirla es `futures = "0.3"` en `crates/nvr-infra/Cargo.toml` (el `Cargo.lock` solo gana una linea `"futures"` en `nvr-infra`; ningun crate nuevo). No se anadio porque la regla de la sesion prohibe agregar dependencias.
- Parche listo para aplicar una vez aprobada la dependencia: `specs/001-camaras-descubrimiento-vista-vivo/tdd/u96-rtsp-adapter.patch` (`git apply`; verificado con `git apply --check`). Incluye el adaptador, la dependencia, el test de integracion y el cambio de `main.rs` que reemplaza `UnwiredVideoSource` por `RetinaVideoSource`.
- red: no hay red registrada en el repo para U96 (el adaptador no puede compilar aqui sin la dependencia). En la copia, el test fallo primero con `there is no reactor running, must be called from the context of a Tokio 1.x runtime` (soltar la sesion de retina fuera del runtime); se corrigio con `Runtime::enter()` en `Drop`.
- notes: U96 queda BLOCKED; T066 y T060 quedan abiertas.

## Phase 5 (US3) gate (T100-T105) and final run

- Suite completa `docker compose run --rm dev cargo test --locked --workspace` -> TOTAL passed=153 failed=0 (8 app + 106 dominio + 1 infra + 29 aceptacion + 9 integracion; A12-A17, A33 y A34 verdes)
- `docker compose run --rm lint` -> sin salida, codigo 0. `docker compose run --rm build` -> compila el `.exe` de Windows (con la fuente de video no cableada, ver ciclo 142).
- `cargo mutants -p nvr-domain --output /tmp` (final): 328 mutantes, 295 caught, 0 missed, 30 unviable, 3 timeouts (los 2 bucles de `percent_decode` ya conocidos y `||` -> `&&` en `CameraSession::run`, que es un bucle infinito).
- Behaviors DONE: A12-A17, A33, A34, U63-U75, U78-U84, U86-U88, U97, U118-U124. BLOCKED: U96 (dependencia). No se hizo U76, U77 ni A24 (fase de pulido).
- No se anadio ninguna dependencia al repo; `Cargo.lock` no cambio.
- `.git/info/tdd-single.sh` y `.git/info/suite.sh` son ayudantes locales (no versionados) que envuelven el comando `single` y la suite del perfil.

## Cycle 143: U96 RetinaVideoSource contra un servidor RTSP falso (T060/T066; adaptador construido test-after en copia, aplicado aqui con rojo real)

- test: `rtsp_decode::the_rtsp_source_delivers_the_access_units_of_the_fake_server` y `rtsp_decode::the_rtsp_source_reports_rejected_credentials` (`tests/integration/rtsp_decode.rs`, servidor RTSP falso en loopback)
- origen: el codigo salio de una copia de trabajo (ciclo 142, test-after). Aqui se aplico con disciplina: primero solo el test, el servidor falso y un marcador `RetinaVideoSource` cuyo `open` devolvia `Unreachable`; despues el adaptador.
- red: `cargo test --locked -p nvr-tests --test integration the_rtsp_source` -> `abre el stream con las credenciales por autenticación RTSP: Unreachable` y `assertion failed: matches!(result, Err(StreamError::CredentialsRejected))`
- green: `crates/nvr-infra/src/rtsp.rs` del parche (retina sobre tokio de 2 hilos, TCP interleaved, 401 -> `CredentialsRejected`, avcC/AVC -> Annex-B), `futures = "0.3"` en `nvr-infra` (Cargo.lock solo gana la linea `"futures"`), `main.rs` usa `RetinaVideoSource` en lugar de `UnwiredVideoSource`. Suite -> verde.
- tambien: `log` con la feature `std` en el workspace (`cargo build -p nvr-infra` solo fallaba en `log::set_boxed_logger`); el Cargo.lock no cambia por ello.
- refactor: none needed. Parche `.patch` borrado.
- commit: none (lead commits after review)

## Cycle 144: A18 la pantalla inicial es la vista en vivo con camaras guardadas (T071; caracterizacion)

- test: `us4_non_technical::with_saved_cameras_the_initial_screen_is_the_live_view`
- red: n/a, el comportamiento ya existia (U63). Mutante deliberado (`is_empty()` negado en `initial_screen`) -> `left: Welcome right: LiveView`; restaurado y en verde.
- green: sin cambio de produccion. T074: `initial_screen` ya existia y `App::new` lo usa (verificado).
- commit: none (lead commits after review)

## Cycle 145: A26 archivo dañado -> lista vacia, aviso en español y copia .bak (T073, T075)

- test: `us4_non_technical::a_corrupt_config_file_starts_empty_with_a_spanish_warning_and_a_backup` y `notices::tests::load_warnings_become_spanish_notices_until_dismissed` (nuevo, `crates/nvr-app/src/notices.rs`)
- red: marcador `warning_message` que devolvia "" -> panic en `assert!(text.contains("dañado"))` (`us4_non_technical.rs:66`); luego marcador `Notices::from_warnings` vacio -> `left: [] right: ["El archivo de configuración estaba dañado ..."]`
- green: `messages::warning_message` (las 4 variantes de `StoreWarning`), `Notices` (estado de avisos descartable), y cableado: `main.rs` registra cada aviso con `log::warn!` (nvr-app gana `log`) y `App` pinta una franja con "Entendido" (glue sin test). Suite -> verde.
- refactor: none needed
- commit: none (lead commits after review)

## Cycle 146: A19 todo mensaje visible en español, con accion, sin jerga ni contraseña (T072)

- test: `us4_non_technical::every_visible_message_is_spanish_says_what_to_do_and_has_no_jargon_or_password` (recorre `user_message`, `store_message`, `discovery_message`, `warning_message`; 23 mensajes)
- red: n/a, los textos ya cumplian. Mutante deliberado (un aviso con "Mira la lista de cámaras (HTTP 404)") -> `sin accion sugerida: ... (HTTP 404).`; restaurado y en verde. Las etiquetas de estado de `grid.rs` ya las fija U123.
- green: sin cambio de produccion. T106/T107 (gates US4): suite completa en verde.
- commit: none (lead commits after review)

## Cycle 147: A24 + U76 + U77 degradacion de carga del fps (T088, T076; FR-018, EC-5)

- test: acceptance `us3_live_view::decoding_over_the_budget_lowers_the_fps_of_that_session_only_and_reports_it` (doble nuevo `SlowDecoder` en `doubles.rs`: cada cuadro consume tiempo del `FakeClock`); unit `session::tests::a_moving_average_of_8_decodes_over_the_budget_lowers_the_target_fps`, `decoding_within_the_budget_never_changes_the_target_fps`, `each_step_down_is_judged_against_its_own_budget_and_5_fps_is_the_floor` (el `Rig` ahora comparte el reloj en `Rc` y el `ScriptDecoder` puede tener costo)
- umbrales elegidos: fps objetivo inicial 15, escalones 15 -> 10 -> 5 (piso 5); presupuesto = 1 s / fps objetivo (66,67 ms, 100 ms); ventana de 8 decodificaciones, se juzga con la ventana llena y se vacia tras cada juicio; baja solo si el promedio es estrictamente mayor al presupuesto (100 ms justo a 10 fps no baja, 101 ms si; 66 ms a 15 fps no baja, 67 ms si). El tiempo se mide con `Clock::now()` antes y despues de `decode`.
- red: marcadores `target_fps()` -> 15 y `load_reduced()` -> false. Acceptance: `left: 15 right: 10` (`us3_live_view.rs:266`). Unit: `left: 15 right: 10` (`session.rs:649`, la aserciones de 7 muestras ya pasaban).
- green: `CameraSession` gana `target_fps` y la ventana `decode_times`, `record_decode_time`, `target_fps()`, `load_reduced()`. U77 y el escalon 10->5 / piso entraron en verde sin cambio (caracterizan ambos lados del borde; cubiertos por la mutacion final).
- glue sin test: `grid.rs` (`LOAD_NOTICE` en español, `Shared.load_reduced` lo escribe el hilo de la sesion, `GridScreen::ui` pinta el aviso si alguna camara bajo el fps). Nota: el fps objetivo se informa pero aun no se usa para descartar cuadros en el hilo de decodificacion.
- refactor: none needed
- commit: none (lead commits after review)

## Cycle 148: A32 + U125 los transportes se niegan a hablar fuera de la LAN (T077; FR-019, FR-002)

- test: `tests/acceptance/privacy.rs` (`privacy::the_http_transport_refuses_..._before_connecting`, `the_rtsp_source_refuses_...`, `the_udp_transport_refuses_..._before_sending`, destino 8.8.8.8) y unit `discovery::tests::only_urls_to_a_lan_or_loopback_ip_are_local` (U125, agregado)
- red: HTTP `left: Err(Unreachable) right: Err(OutsideLan)`; RTSP `assertion failed: matches!(result, Err(StreamError::OutsideLan))` (marcador: variante nueva `StreamError::OutsideLan`); UDP `left: Err(NetworkDown) right: Err(OutsideLan)`; unit con marcador `false`: panic en `http://192.168.1.64/onvif/device_service`.
- decision: se permite LAN (`is_lan_address`) y loopback (los tests de integracion usan servidores en 127.0.0.1); se rechazan nombres de host, IPv6 y cualquier otra IP. UDP acepta ademas exactamente el grupo WS-Discovery 239.255.255.250.
- green: `discovery::url_host_is_local` (dominio, reusa `is_lan_address`), guarda al inicio de `HttpSoapTransport::post`, `RetinaVideoSource::open` y `UdpDiscoveryTransport::probe`. Suite verde. (Nota: la implementacion de `url_host_is_local` se escribio antes de su test unitario y se revirtio a un marcador para ver el rojo real.)
- revision de dependencias: `cargo tree -e normal` (255 crates) sin sentry/telemetria/analytics/reqwest/hyper/TLS; red solo con `ureq` (sin TLS), `retina`/`tokio` y sockets propios. `webbrowser` (via eframe) solo abre URL a peticion de la UI, no genera trafico por si mismo.
- refactor: none needed
- commit: none (lead commits after review)
- Mutacion final: 352 mutantes, 315 caught, 0 missed, 34 unviable, 3 timeouts (los mismos 3 conocidos). Suite 167 passed (111 dominio + 36 aceptacion). T088, T076, T077, T079 hechos.

## Cycle 149: U126 el fps objetivo reducido descarta cuadros antes de RGBA y del sink (T109; FR-018, EC-5)

- test: `session::tests::at_a_reduced_fps_a_frame_before_the_interval_is_decoded_but_not_converted_or_delivered` (10 fps: a 99 ms del ultimo entregado se descarta, a 100 ms exactos pasa; el contador del doble separa `decode` de `decode_skipping`), `at_15_fps_every_frame_is_delivered_even_if_it_comes_before_the_interval` (caracterizacion) e integracion `rtsp_decode::skipping_decodes_keeps_the_inter_frame_references_so_the_last_frame_is_identical`
- decision de puerto: `FrameDecoder::decode_skipping(&mut self, &AccessUnit) -> Result<(), DecodeError>` (decodifica sin convertir a RGBA); es el cambio minimo y no rompe `decode` (U97). Solo se descarta con el fps reducido (`load_reduced`); a 15 fps se entrega todo. Intervalo medido con `Clock::now()` desde el ultimo cuadro entregado; `contracts/domain-ports.md` actualizado.
- red: `left: 2 right: 1` ("a 99 ms del ultimo entregado: descartado", `session.rs:770`), con `decode_skipping` provisional por defecto en el trait.
- green: `CameraSession.last_delivered` + `is_due`; `read_stream` usa `decode_skipping` si no toca. Suite verde. Tests de 15 fps e integracion pasaron de inmediato (caracterizan).
- refactor: se quita el default de `decode_skipping` y se implementa en `OpenH264Decoder` (sin write_rgba8), `FakeDecoder` y `SlowDecoder`. Suite, lint verdes.
- commit: none (lead commits after review)
- Mutacion final: 357 mutantes, 319 caught, 0 missed, 35 unviable, 3 timeouts (los 3 conocidos).

## Cycle 150: A27 el hilo termina y no hay sondeos tras `drop` (T110; F2, EC-8)

- test: `screens::search::tests::dropping_the_worker_cancels_the_search_and_ends_its_thread` (reforzado, no debilitado: antes solo `probes < 3` tras `drop`, que valia 1-2 con o sin cancelacion; ahora, sin sleep fijo, espera por condicion: el `Sender` del doble vive en el transporte que posee el hilo, y tras `drop` el canal debe estar `Disconnected` de inmediato, ademas de `probes < 3`)
- red (mutante del hallazgo, `Drop::drop` con cuerpo vacio): `assertion left == right failed: el hilo sigue vivo tras drop  left: Some(Empty) right: Some(Disconnected)` (`search.rs:233`). Comando: guarded single `screens::search::tests::dropping_the_worker_cancels_the_search_and_ends_its_thread`
- red (mutante 2, sin `cancel.store(true)` pero con `join`): `la busqueda no se cancelo: 3 sondeos` (`search.rs:238`)
- green: sin cambio de produccion; restaurado, test en verde. Suite verde.
- refactor: none needed
- mutacion `cargo mutants -p nvr-app --file crates/nvr-app/src/screens/search.rs`: antes 11 missed (incl. `:74`), despues 10 missed / 1 caught; `:74` (`Drop::drop`) ya no sobrevive. Los 10 restantes son `progress`/`outcome`/`take_picked`/`set_saved`/`ui` (F8, fuera de T110).
- commit: none (lead commits after review)

## Cycle 151: A11 + U89 + U90 la contraseña se oculta en el campo (T111; F3, F10)

- test: `screens::credentials::tests::the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it` (fusiona los tres tests redundantes `password_field_starts_hidden_and_the_show_button_toggles_it`, `the_password_field_starts_hidden` y `show_makes_the_password_visible_and_toggling_again_hides_it`; cubre el valor inicial, la etiqueta del boton y la alternancia en ambos sentidos. No se pierde ninguna asercion: el valor inicial y las dos alternancias siguen afirmados y se agregan las etiquetas)
- extraccion (estructural, antes del rojo): `CredentialsForm::hide_password()` (es exactamente lo que `form_ui` pasa a `TextEdit::password`) y `CredentialsForm::toggle_label()`; `form_ui` los usa y se elimina `is_password_visible`. El `!` que antes vivia en el glue (`credentials.rs:195`) esta ahora en `hide_password`.
- red: simbolo inexistente (el test no compilaba con `hide_password`/`toggle_label` aun sin declarar); luego, con el seam y el test en verde, mutantes: quitar el `!` de `hide_password` -> panic `credentials.rs:304` ("empieza oculto"); quitar el `!` de `toggle_password_visible` -> panic `credentials.rs:308`. Comando: guarded single `screens::credentials::tests::the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it`
- green: restaurado, verde.
- refactor: none needed
- mutacion `cargo mutants -p nvr-app --file crates/nvr-app/src/screens/credentials.rs`: antes 15 missed (incl. `delete !` en `:181,:195,:207`), despues 14 missed / 7 caught; los `!` de contraseña ya no sobreviven. Los 14 restantes son flujo/dibujo de `form_ui`, `poll`, `submit`, `run`, `saved_list_ui` (F8, fuera de T111).
- commit: none (lead commits after review)

## Cycle 152: A29 solicitudes autenticadas solo con las credenciales ingresadas (T112; F4, FR-005)

- test: `us2_credentials::only_authenticated_requests_with_the_users_credentials_are_sent` reescrito. Por que el test anterior estaba mal: afirmaba `unauthenticated || body.contains("<wsse:Username>admin</wsse:Username>")` y el usuario ingresado era `admin`, asi que un intento extra con `admin` y otra contraseña (la adivinanza clasica) pasaba; ademas no miraba el digest. Es un refuerzo, no un debilitamiento: ahora, sin `||`, el usuario ingresado es `papa`, y por cada solicitud con `UsernameToken` se afirma `Username == "papa"` y `PasswordDigest == password_digest(nonce, created, contraseña ingresada)`, que haya al menos una solicitud autenticada y que la contraseña no viaje.
- soporte (estructural): `doubles::wsse_token` (parte de `FakeCamera::authorized`, mismo parseo) devuelve el `UsernameToken`; `authorized` lo reusa.
- red (mutante deliberado en `inspect_camera`: un intento extra con `Credentials::new("admin","admin")` antes de `GetDeviceInformation`): `assertion left == right failed  left: "admin" right: "papa"` (`us2_credentials.rs:219`). Comando: guarded single `us2_credentials::only_authenticated_requests_with_the_users_credentials_are_sent`
- green: mutante revertido (`onvif.rs` restaurado), test en verde.
- refactor: none needed
- commit: none (lead commits after review)

## Cycle 153: U96 SPS/PPS fuera de banda y `avcc_parameter_sets` (T113; F5, FR-010)

- test: unitarios `rtsp::tests::an_avcc_with_one_sps_and_one_pps_yields_both_in_order`, `an_avcc_with_two_sps_yields_both_before_the_pps` (el contador `0xE2` prueba la mascara `& 0x1f`), `an_avcc_with_two_pps_yields_both_after_the_sps`, `an_avcc_without_parameter_sets_yields_an_empty_list`, `a_truncated_avcc_yields_none_at_every_cut_point`, `annex_b_puts_each_parameter_set_and_each_nal_behind_a_start_code`, `a_frame_whose_nal_length_overruns_the_data_is_rejected` (PPS de 3 y 4 bytes: con 2 bytes `2 + len` y `2 * len` coinciden); integracion `rtsp_decode::parameter_sets_announced_only_in_the_sdp_still_give_decodable_video` (el servidor falso, con `in_band = false`, no manda SPS/PPS por RTP: solo `sprop-parameter-sets` en el SDP)
- red (mutantes): `avcc_parameter_sets` devolviendo `Some(vec![])` -> `left: Some([]) right: Some([[103, 66, 0], [104, 206, 60]])` (3 unitarios); camino de `next_access_unit` sin SPS/PPS (`None` en lugar de `avcc_parameter_sets`) -> integracion `rtsp_decode.rs:283` `left: [0,0,0,1,101,...] right: [0,0,0,1,103,66,...]`; `pos - 2` en `:158` y `pos *= 2 + len` en `:166` -> fallan los unitarios con `left/right` de listas. Comando: guarded single `rtsp_decode::parameter_sets_announced_only_in_the_sdp_still_give_decodable_video` y `cargo test -p nvr-infra --lib -- rtsp::tests`.
- green: sin cambio de produccion (los tests caracterizan codigo existente; los rojos son de mutantes). Restaurado, suite verde. Las pruebas ven el mismo servidor que U96, con la fuente `true` (en banda) como antes.
- refactor: `spawn_rtsp_server(in_band: bool)` y `send_clip(.., in_band)` en `rtsp_decode.rs` (un flag, los dos tests existentes siguen con `true`).
- mutacion `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/rtsp.rs`: antes 22 missed en `avcc_parameter_sets`, despues 62 mutantes: 57 caught, 1 timeout (`avc_to_annex_b` `+=` -> `*=`, bucle infinito conocido), 0 missed, 4 unviable.
- nota: una primera corrida de mutacion lanzada mientras corrian otros `cargo test` en paralelo (volumen `/target` compartido) dio 3 `MISSED` falsos; se repitio en solitario. Regla: nada en paralelo con `cargo mutants`.
- commit: none (lead commits after review)

## Cycle 154: U116 enumeracion real de interfaces (T114; F6, FR-001)

- test: `udp::tests::only_the_lan_addresses_of_the_enumerated_interfaces_are_returned`, `no_interfaces_or_only_public_ones_give_an_empty_list`, `the_real_enumeration_returns_the_private_addresses_of_this_machine` (oraculo independiente: lee `if_addrs` directo; todo lo devuelto es privado y existe en el equipo, y si el equipo tiene una direccion privada la lista no queda vacia), `the_transport_reports_exactly_the_interfaces_it_was_built_with` (`new` y `with_destination`)
- extraccion: `local_lan_interfaces_from(enumerate)` (punto de inyeccion) y `system_addresses()`; `local_lan_interfaces()` los compone.
- red (mutantes): `local_lan_interfaces_from` ignorando el enumerador y devolviendo `vec![]` -> `left: [] right: [192.168.1.10, 10.0.0.2]`; `system_addresses -> vec![]` -> `el equipo tiene una direccion privada` (`udp.rs:145`; un primer intento de este test usaba `system_addresses()` como oraculo y por eso no lo mataba: corregido con `if_addrs` directo); `UdpDiscoveryTransport::local_interfaces -> vec![]` -> `left: [] right: [192.168.1.10, 10.0.0.2]` (`udp.rs:153`). Comando: `cargo test -p nvr-infra --lib -- udp::tests`.
- green: restaurado, verde.
- refactor: none needed
- mutacion `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/udp.rs`: antes 2 missed (`:18`, `:83`), despues 15 mutantes: 9 caught, 6 unviable, 0 missed.
- commit: none (lead commits after review)

## Cycle 155: U98 + U99 + U108 registro: bordes de la redaccion, de la rotacion y `FileLogger` (T115; F7, FR-008)

- test: unitarios `logging::tests::a_url_without_a_path_ends_at_the_whitespace_and_later_at_signs_are_untouched`, `a_slash_right_after_the_authority_ends_it_and_the_path_is_untouched`, `the_file_logger_writes_a_timestamped_redacted_line_per_record`, `the_file_logger_is_enabled_up_to_info_and_not_for_debug_or_trace`, `the_installed_logger_writes_info_lines_redacted_and_skips_debug_ones` (unico que instala el registro global); integracion `log_rotation::a_line_that_fills_the_file_exactly_does_not_rotate_but_one_byte_more_does` (100 bytes caben, 101 rotan) y `small_lines_that_fit_never_rotate_and_an_empty_file_is_not_rotated_for_a_long_line`
- separacion: `FileLogger::new(dir)` (sin tocar el global) y `init` lo usa.
- red (mutantes): `||` -> `&&` en la deteccion de fin de autoridad (`logging.rs:14`) -> fallan los dos unitarios de redaccion (`logging.rs:151,159`); `size > 0 && ..` -> `||` en `:57` -> `log_rotation.rs:77` y `:98`; `size + len` -> `size * len` -> `:77`; `>` -> `>=` -> `:77`; `>` -> `==` -> `:77`/`:35`; sin `log::set_max_level` -> `logging.rs:212` (`init` no deja pasar `info!`); `<=` -> `<` en `enabled` -> `logging.rs:198`. Comando: `cargo test -p nvr-infra -p nvr-tests -- logging log_rotation`.
- green: restaurado, verde.
- refactor: none needed
- mutacion `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/logging.rs`: antes los survivors de F7 (`:14`, `:57` x2, `:96`, `:106`, `:110`), despues 26 mutantes: 24 caught, 2 unviable, 0 missed.
- commit: none (lead commits after review)

## Cycle 156: A29/FR-005 digest fijo calculado aparte, constantes compartidas de mensajes (T120; F11, F15)

- test: `us2_credentials::the_first_authenticated_request_carries_a_digest_computed_independently` (nuevo; `FakeRng(11)` y `FakeClock` dan nonce `AAAAAAAAAAwAAAAAAAAADQ==` y `Created` `2024-03-09T14:30:05Z`; el digest esperado `p10ardcbE6AjRezoPzEElo/Ez1U=` se calculo con `hashlib` y con `openssl dgst -sha1`, no con este codigo)
- red (mutante: `password_digest` con `created` antes del nonce): `left: "nLbItxlzXZavKs2YQ6lDeqc/tng=" right: "p10ardcbE6AjRezoPzEElo/Ez1U="` (`us2_credentials.rs:249`); con el mutante, los otros 36 tests de aceptacion siguen en verde (el doble usa la misma funcion): era el hueco F11 y solo este test lo ve.
- constantes: `nvr_domain::messages::ACTION_VERBS` y `JARGON` (pub, una sola definicion usada por los tests de `messages.rs` y por `us4_non_technical.rs`) y `CAMERA_ERROR_MESSAGES + STORE_ERROR_MESSAGES + DISCOVERY_MESSAGES + LOAD_WARNING_MESSAGES` en lugar de `5 + 12 + 2 + 4`. Deriva resuelta con la union: los tests de dominio ahora tambien aceptan "Elimina" como verbo y rechazan 14 palabras de jerga en vez de 7 (mas estricto en jerga; un verbo mas permitido, ya admitido por A19). Los mismos mensajes pasan en verde.
- refactor: estructural (constantes compartidas), suite verde.
- commit: none (lead commits after review)

## Cycle 157: lógica de las pantallas extraída y probada (T118; F8)

- test: `grid::tests::{zooming_flags_only_the_chosen_tile_and_going_back_clears_every_flag, dropping_a_tile_asks_its_session_thread_to_stop, a_new_state_is_published_once_and_the_load_flag_always_follows_the_session, only_a_click_on_a_live_tile_counts, a_published_frame_becomes_a_texture_once_and_is_consumed, four_tiles_fill_a_two_by_two_grid_with_a_gap_between_them, the_grid_is_centered_in_an_offset_area_and_a_lone_tile_is_not_stretched, the_zoomed_camera_is_one_cell_centered_in_the_area, the_tile_aspect_is_sixteen_by_nine}`; `search::tests::*` (progreso, resultado, fracción, etiquetas, estado) y `credentials::tests::*` (transiciones de estado); ids U144-U153
- extraccion: `grid.rs` `Shared::new`, `publish_state`, `is_zoomed`, `counts_as_click`, `zoomed_rect`, `tile_rects`; `search.rs` `progress_fraction`, `search_button_label`, `camera_row_text`, `can_add`, `collect_outcome`, `cancel`; `credentials.rs` los botones Cancelar sin operador. Los tests caracterizan codigo existente: los rojos son de mutantes aplicados a mano.
- red (mutantes, comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked -p nvr-app -- --exact "{name}" ...'`): `is_zoomed` `==`->`!=` -> `left: [true, false, true]`; `Tile::drop` sin `stop.store` -> `grid.rs:395`; `publish_state` `==`->`!=` -> `grid.rs:403`; `refresh_texture` sin cuadro -> `grid.rs:432`; `col * cell_w` -> `+` -> `left: [[802.0 2.0]..` vs esperado; `total / 2.0` -> `* 2.0` -> `left: [[-2298.0 -848.0]..`; `ASPECT` `/`->`%`; `counts_as_click` `&&`->`||`; `zoomed_rect` alto/2 -> `left: [[100.0 275.0]..`; `outcome -> None` y `progress -> None` -> `search.rs:309,335`; `/`->`%` en la fraccion -> `left: 1.0`; `can_add` sin `!`; `cancel` sin `last = Cancelled` -> `left: None`; `set_saved` vacio -> `left: []`; `take_picked` con `clone` ; `start` sin `last = None`; `has_target -> true`; `open` sin limpiar error; `poll` sin cerrar el formulario; `run` sin `pending`. 21 de 22 en rojo; el 22 (`submit` con guarda `if false`) no compilo (guarda inalcanzable) y lo cubre la corrida de cargo mutants.
- green: restaurado cada mutante, suite verde (33 tests en nvr-app).
- refactor: `cargo fmt`; clippy obliga a `if a && b` (no `if a { if b }`), asi que el `&&` de `search.rs` "Agregar" queda como pegamento.
- mutacion: ver el resultado en el informe de T118 (cargo mutants -p nvr-app, solo).
- commit: none (lead commits after review)

## Cycle 158: retro-red U100 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `camera::tests::password_expose_returns_original_text`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `camera::tests::password_expose_returns_original_text` con el cambio "Password::expose devuelve """ (crates/nvr-domain/src/camera.rs) -> `crates/nvr-domain/src/camera.rs`: 226:9: assertion `left == right` failed left: ""
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 159: retro-red U101 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `discovery::tests::listen_windows_of_the_attempts_add_up_to_about_five_seconds`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `discovery::tests::listen_windows_of_the_attempts_add_up_to_about_five_seconds` con el cambio "ATTEMPT_WINDOW suma 0,5 s en vez de 5 s" (crates/nvr-domain/src/discovery.rs) -> `crates/nvr-domain/src/discovery.rs`: 644:9: 498ms
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 160: retro-red U102 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `discovery::tests::delivered_probes_without_replies_end_as_no_cameras`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `discovery::tests::delivered_probes_without_replies_end_as_no_cameras` con el cambio "sin camaras devuelve NetworkDown" (crates/nvr-domain/src/discovery.rs) -> `crates/nvr-domain/src/discovery.rs`: 654:9: assertion `left == right` failed left: NetworkDown
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 161: retro-red U103 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `messages::tests::discovery_outcomes_have_messages_only_when_the_user_needs_one`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `messages::tests::discovery_outcomes_have_messages_only_when_the_user_needs_one` con el cambio "Found/Cancelled dan mensaje vacio en vez de None" (crates/nvr-domain/src/messages.rs) -> `crates/nvr-domain/src/messages.rs`: 171:9: assertion `left == right` failed left: Some("")
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 162: retro-red U110 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::dates_convert_both_ways_across_leap_years_and_month_edges`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::dates_convert_both_ways_across_leap_years_and_month_edges` con el cambio "bisiestos /4 -> /5 en days_from_civil" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 681:13: assertion `left == right` failed: 1970-01-01T00:00:00Z left: Ok(-1641600)
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 163: retro-red U111 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::userinfo_is_stripped_only_from_the_authority`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::userinfo_is_stripped_only_from_the_authority` con el cambio "host_of no quita el userinfo" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 687:9: assertion `left == right` failed left: "rtsp://u:p@192.168.1.5:554"
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 164: retro-red U112 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::each_authenticated_request_carries_a_fresh_16_byte_nonce`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::each_authenticated_request_carries_a_fresh_16_byte_nonce` con el cambio "nonce constante (no usa el Rng)" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 725:13: nonce repetido
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 165: retro-red U113 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::profile_size_is_the_pixel_count_not_a_sum_of_sides`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::profile_size_is_the_pixel_count_not_a_sum_of_sides` con el cambio "tamano = ancho + alto" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 830:9: assertion `left == right` failed left: "box"
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 166: retro-red U124 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `layout::tests::a_grid_with_a_slightly_bigger_cell_beats_a_wider_one`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `layout::tests::a_grid_with_a_slightly_bigger_cell_beats_a_wider_one` con el cambio "TIE_MARGIN 1.0001 -> 1.1" (crates/nvr-domain/src/layout.rs) -> `crates/nvr-domain/src/layout.rs`: 145:9: assertion `left == right` failed left: (2, 1)
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 167: retro-red U115 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::without_a_media_xaddr_media_calls_use_the_device_url`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::without_a_media_xaddr_media_calls_use_the_device_url` con el cambio "sin XAddr de Media la URL queda vacia" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 805:9: assertion `left == right` failed left: [""]
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 168: retro-red U25 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `discovery::tests::same_name_with_different_device_id_keeps_both_cameras`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `discovery::tests::same_name_with_different_device_id_keeps_both_cameras` con el cambio "dedupe por nombre en vez de device_id" (crates/nvr-domain/src/discovery.rs) -> `crates/nvr-domain/src/discovery.rs`: 514:9: assertion `left == right` failed left: 1
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 169: retro-red U35 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::a_password_with_accents_is_digested_as_utf8_bytes`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::a_password_with_accents_is_digested_as_utf8_bytes` con el cambio "digest de la contrasena en Latin-1 en vez de UTF-8" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 387:9: assertion `left == right` failed left: "aoVT2t/62Qp5DRTfTM3j6mEx2PA="
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 170: retro-red U44 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::with_a_single_h264_profile_grid_and_full_are_the_same`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::with_a_single_h264_profile_grid_and_full_are_the_same` con el cambio "con un solo perfil no hay grid" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 504:58: called `Result::unwrap()` on an `Err` value: NoCompatibleStream
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 171: retro-red U46 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `onvif::tests::without_h264_profiles_there_is_no_compatible_stream`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `onvif::tests::without_h264_profiles_there_is_no_compatible_stream` con el cambio "sin H.264 devuelve el primer perfil en vez de NoCompatibleStream" (crates/nvr-domain/src/onvif.rs) -> `crates/nvr-domain/src/onvif.rs`: 529:9: assertion `left == right` failed left: Ok(Selection { grid: Profile { token: "hevc", codec: Unsupported("H265"), width: 1920, height: 1080 }, full: Profile { token: "hevc", codec: Unsupported("H265"), width: 1920, height: 1080 } })
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 172: retro-red U49 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `store::tests::the_saved_json_contains_neither_the_plain_password_nor_its_plain_base64`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `store::tests::the_saved_json_contains_neither_the_plain_password_nor_its_plain_base64` con el cambio "el JSON guarda la contrasena en claro" (crates/nvr-domain/src/store.rs) -> `crates/nvr-domain/src/store.rs`: 472:9: { "version": 1,
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 173: retro-red U56 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `store::tests::without_a_file_the_store_loads_empty_with_no_warning`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `store::tests::without_a_file_the_store_loads_empty_with_no_warning` con el cambio "sin archivo se trata como corrupto (aviso)" (crates/nvr-domain/src/store.rs) -> `crates/nvr-domain/src/store.rs`: 656:9: assertion `left == right` failed left: [CorruptFileQuarantined]
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 174: retro-red U61 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `store::tests::renaming_with_an_invalid_name_leaves_the_store_and_the_file_unchanged`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `store::tests::renaming_with_an_invalid_name_leaves_the_store_and_the_file_unchanged` con el cambio "nombre invalido se acepta y se guarda otro" (crates/nvr-domain/src/store.rs) -> `crates/nvr-domain/src/store.rs`: 856:9: assertion `left == right` failed left: Ok(())
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 175: retro-red U62 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `store::tests::new_credentials_rejected_by_the_camera_keep_the_previous_password`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `store::tests::new_credentials_rejected_by_the_camera_keep_the_previous_password` con el cambio "el rechazo de la camara se ignora y se guardan las credenciales nuevas" (crates/nvr-domain/src/store.rs) -> `crates/nvr-domain/src/store.rs`: 872:9: assertion `left == right` failed left: Ok(())
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 176: retro-red U77 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `session::tests::decoding_within_the_budget_never_changes_the_target_fps`, `session::tests::each_step_down_is_judged_against_its_own_budget_and_5_fps_is_the_floor`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `session::tests::decoding_within_the_budget_never_changes_the_target_fps` con el cambio "siempre baja el fps tras una ventana" (crates/nvr-domain/src/session.rs) -> `crates/nvr-domain/src/session.rs`: 732:9: assertion `left == right` failed left: 5; `session::tests::each_step_down_is_judged_against_its_own_budget_and_5_fps_is_the_floor` con el cambio "siempre baja el fps tras una ventana" (crates/nvr-domain/src/session.rs) -> `crates/nvr-domain/src/session.rs`: 753:9: assertion `left == right` failed: 100 ms es justo el presupuesto de 10 fps left: 5
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 177: retro-red U78 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `layout::tests::zero_cameras_give_no_cells`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `layout::tests::zero_cameras_give_no_cells` con el cambio "0 camaras no tiene caso especial" (crates/nvr-domain/src/layout.rs) -> `crates/nvr-domain/src/layout.rs`: 58:9: assertion `left == right` failed left: (0, 1)
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 178: retro-red U82 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `layout::tests::a_tall_narrow_window_prefers_more_rows_than_columns`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `layout::tests::a_tall_narrow_window_prefers_more_rows_than_columns` con el cambio "columnas y filas intercambiadas en el candidato" (crates/nvr-domain/src/layout.rs) -> `crates/nvr-domain/src/layout.rs`: 104:9: assertion `left == right` failed left: (2, 5)
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 179: retro-red U83 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `layout::tests::sixteen_cameras_in_a_16_9_window_make_a_4_by_4_grid`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `layout::tests::sixteen_cameras_in_a_16_9_window_make_a_4_by_4_grid` con el cambio "solo se prueban hasta 2 columnas" (crates/nvr-domain/src/layout.rs) -> `crates/nvr-domain/src/layout.rs`: 114:9: assertion `left == right` failed left: (2, 8)
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 180: retro-red U84 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `layout::tests::cells_are_always_16_9_and_fit_inside_the_window`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `layout::tests::cells_are_always_16_9_and_fit_inside_the_window` con el cambio "alto = ancho / 1.5" (crates/nvr-domain/src/layout.rs) -> `crates/nvr-domain/src/layout.rs`: 132:17: 1 cámaras en 1920x1080: GridLayout { cols: 1, rows: 1, cell_w: 1920.0, cell_h: 1280.0 }
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 181: retro-red U87 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `frames::tests::after_taking_the_frame_the_mailbox_is_empty_until_the_next_one`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `frames::tests::after_taking_the_frame_the_mailbox_is_empty_until_the_next_one` con el cambio "take no vacia el buzon (clone)" (crates/nvr-app/src/frames.rs) -> `crates/nvr-app/src/frames.rs`: 52:9: assertion `left == right` failed left: Some(Frame { width: 1, height: 1, rgba: [1, 1, 1, 1] })
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 182: retro-red U90 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `screens::credentials::tests::the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `screens::credentials::tests::the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it` con el cambio "alternar solo muestra, nunca oculta" (crates/nvr-app/src/screens/credentials.rs) -> `crates/nvr-app/src/screens/credentials.rs`: 316:9: tras Ocultar vuelve a estar oculto
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 183: retro-red U93 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `soap_http::http_transport_times_out_when_the_server_does_not_answer`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `soap_http::http_transport_times_out_when_the_server_does_not_answer` con el cambio "timeout fijo de 30 s en vez del recibido" (crates/nvr-infra/src/http.rs) -> `tests/integration/soap_http.rs`: 89:5: 1.500689579s
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 184: retro-red U107 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `soap_http::http_transport_returns_status_and_body_of_a_valid_response`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `soap_http::http_transport_returns_status_and_body_of_a_valid_response` con el cambio "el cuerpo de la respuesta se descarta" (crates/nvr-infra/src/http.rs) -> `tests/integration/soap_http.rs`: 77:5: assertion `left == right` failed left: (200, "")
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 185: retro-red U96 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `rtsp_decode::the_rtsp_source_delivers_the_access_units_of_the_fake_server`, `rtsp_decode::the_rtsp_source_reports_rejected_credentials`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `rtsp_decode::the_rtsp_source_delivers_the_access_units_of_the_fake_server` con el cambio "las unidades de acceso salen vacias" (crates/nvr-infra/src/rtsp.rs) -> `tests/integration/rtsp_decode.rs`: 247:20: range end index 5 out of range for slice of length 0; `rtsp_decode::the_rtsp_source_reports_rejected_credentials` con el cambio "el 401 ya no se traduce a CredentialsRejected" (crates/nvr-infra/src/rtsp.rs) -> `tests/integration/rtsp_decode.rs`: 306:5: assertion failed: matches!(result, Err(StreamError::CredentialsRejected))
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 186: retro-red A18 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `us4_non_technical::with_saved_cameras_the_initial_screen_is_the_live_view`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `us4_non_technical::with_saved_cameras_the_initial_screen_is_the_live_view` con el cambio "initial_screen siempre da Welcome" (crates/nvr-domain/src/store.rs) -> `tests/acceptance/us4_non_technical.rs`: 54:5: assertion `left == right` failed left: Welcome
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 187: retro-red A19 (T116, F1; rojo retroactivo, el test se escribio despues del codigo)

- test: `us4_non_technical::every_visible_message_is_spanish_says_what_to_do_and_has_no_jargon_or_password`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" ...'`, sin errores de compilacion): `us4_non_technical::every_visible_message_is_spanish_says_what_to_do_and_has_no_jargon_or_password` con el cambio "un mensaje visible con jerga (HTTP 404)" (crates/nvr-domain/src/messages.rs) -> `tests/acceptance/us4_non_technical.rs`: 136:13: jerga "HTTP": HTTP 404: no se encontró ninguna cámara. Revisa que estén encendidas y conectadas a la misma red que este equipo, y vuelve a intentar.
- green: restaurado con `git checkout -- <archivo>`, arbol limpio y test en verde (suite completa verde al cierre de T116).
- refactor: none
- commit: none (retroactive evidence, T116)

## Cycle 188: retro-red A35 (T122, N2; el test se escribio despues del codigo)

- test: `us2_credentials::the_seventeenth_camera_is_rejected`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single, sin errores de compilacion): con el cambio "el limite pasa de `>= MAX_CAMERAS` a `> MAX_CAMERAS`" (crates/nvr-domain/src/store.rs:255) -> `tests/acceptance/us2_credentials.rs`: 297:5: assertion `left == right` failed left: Ok(()) right: Err(LimitReached)
- green: restaurado (con `git checkout -- <archivo>`), arbol limpio y test en verde.
- refactor: none
- commit: none (lead commits after review)

## Cycle 189: retro-red A36 (T122, N2; el test se escribio despues del codigo)

- test: `us2_credentials::renaming_with_an_invalid_name_is_rejected_and_changes_nothing`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single, sin errores de compilacion): con el cambio "rename_camera ignora el nombre recibido y usa uno valido fijo" (crates/nvr-domain/src/store.rs:318) -> `tests/acceptance/us2_credentials.rs`: 308:5: el renombrado invalido ya no da `InvalidName`
- green: restaurado (con `git checkout -- <archivo>`), arbol limpio y test en verde.
- refactor: none
- commit: none (lead commits after review)

## Cycle 190: retro-red U127 (T122, N2; el test se escribio despues del codigo)

- test: `messages::tests::load_warnings_have_spanish_messages_with_a_suggested_action`
- red (retroactivo; cambio minimo aplicado al codigo de produccion, test ejecutado con el comando guarded single, sin errores de compilacion): con el cambio "el aviso NewerVersion pierde su accion sugerida" (crates/nvr-domain/src/messages.rs) -> `crates/nvr-domain/src/messages.rs`: 245:13: `NewerVersion` sin accion sugerida
- green: restaurado (con `git checkout -- <archivo>`), arbol limpio y test en verde.
- refactor: none
- commit: none (lead commits after review)

## Cycle 191: T121 (N1) aserciones incondicionales en la enumeracion real

- test: `udp::tests::the_real_enumeration_returns_exactly_the_private_addresses_of_this_machine` (reemplaza a `..._returns_the_private_addresses_of_this_machine`: sin `if` sobre el entorno, `assert_eq!` de `local_lan_interfaces()` contra el oraculo `if_addrs` filtrado a privadas/enlace local; en un equipo sin ninguna la igualdad con la lista vacia es una afirmacion real, no una omision)
- red (mutante `system_addresses -> vec![]`): `udp.rs:143:9: assertion left == right failed left: [] right: [172.31.0.2]`
- green: mutante revertido a mano (el archivo tenia cambios sin commit, no se uso `git checkout`); 4 tests de `udp` en verde.
- refactor: none
- commit: none (lead commits after review)

## Cycle 192: U154 (T124, F8b) condicion del boton "Agregar"

- test: `screens::search::tests::the_add_button_is_drawn_only_for_new_cameras_and_reports_the_click`
- red (retroactivo, la decision se extrajo a `add_clicked` y se probo; mutante `&&` -> `||` en `add_clicked`): `search.rs:337:9: una camara guardada no ofrece Agregar`
- green: mutante revertido; test en verde. Dibujo: `SearchScreen::ui` solo llama a `add_clicked(camera, || ui.button("Agregar").clicked())`.
- refactor: extraer `add_clicked`
- commit: none (lead commits after review)

## Cycle 193: U155 (T124, F8b) Cancelar cierra el formulario

- test: `screens::credentials::tests::cancelling_closes_the_form_and_otherwise_it_stays_open_on_the_same_target`
- red (retroactivo; `form_ui` ahora devuelve `FormEvent` y la decision es `keep_form`; mutante `FormEvent::Cancel => Some(target)`): `credentials.rs:339:9: assertion failed: keep_form(Target::Rename(id.clone()), FormEvent::Cancel).is_none()`
- green: mutante revertido; test en verde.
- refactor: `form_ui -> bool` pasa a `-> FormEvent`; `ui` usa `keep_form`
- commit: none (lead commits after review)

## Cycle 194: T125 (N4) vocabulario de pruebas fuera de la API publica

- test: `messages::tests::load_warnings_have_spanish_messages_with_a_suggested_action`, `messages::tests::*` y `us4_non_technical::every_visible_message_is_spanish_says_what_to_do_and_has_no_jargon_or_password` (mismas palabras: `JARGON` identico, 14 palabras; `ACTION_VERBS` sin el inerte `Elimina`, que ningun mensaje usa: mas estricto)
- cambio: `ACTION_VERBS`/`JARGON` pasan a `messages::vocabulary`, compilado solo con `cfg(any(test, feature = "test-support"))`; `nvr-tests` activa `test-support` en su dev-dependency.
- red: n/a (refactor de ubicacion, sin cambio de comportamiento); suite verde antes y despues.
- refactor: mover constantes
- commit: none (lead commits after review)

## Cycle 195: U156 (T126) respuesta HTTP Digest

- test: `onvif::tests::http_digest_response_matches_the_rfc_2617_vector_and_hides_the_password` (vector "Mufasa" de RFC 2617)
- red: `onvif.rs:394:18: called Option::unwrap() on a None value` (con `http_digest_authorization` como stub que devuelve `None`)
- green: `http_digest_authorization` con `http-auth` (`DigestClient`, solo desafios `Digest`; cnonce inyectado). Dependencia directa de nvr-domain (solo la arista en Cargo.lock; `--locked` ok).
- refactor: none
- commit: none (lead commits after review)

## Cycle 196: U161 (T127) transporte con `Authorization` y `WWW-Authenticate`

- test: `soap_http::http_transport_sends_the_authorization_header_and_returns_the_www_authenticate_of_a_401`, `soap_http::http_transport_sends_no_authorization_header_when_none_is_given`
- red (error de compilacion, cambio de firma del puerto): `soap_http.rs:108:10: error[E0061]: this method takes 3 arguments but 4 arguments were supplied` y `soap_http.rs:112:25: error[E0609]: no field www_authenticate on type HttpResponse`
- green: `SoapTransport::post(.., authorization: Option<&str>, ..)`, `HttpResponse.www_authenticate`, `HttpSoapTransport` envia la cabecera y lee la respuesta. Actualizados los sitios de llamada/implementaciones existentes a la nueva firma (sin tocar aserciones): `soap_http.rs` (3 llamadas, `None`), `privacy.rs`, `doubles.rs`, `store.rs`, `onvif.rs`, `screens/credentials.rs` (literales `HttpResponse` con `www_authenticate: None`).
- refactor: none
- commit: none (lead commits after review)

## Cycle 197: U157 (T128) reintento unico con Digest

- test: `onvif::tests::a_401_with_a_digest_challenge_is_retried_once_with_authorization_and_accepted`
- red: `onvif.rs:970:52: called Result::unwrap() on an Err value: CredentialsRejected`
- green: `post_with_digest` + `request_target` en `inspect_camera` para las llamadas autenticadas.
- refactor: none
- commit: none (lead commits after review)

## Cycle 198: U158 (T128) segundo 401 -> rechazo con exactamente dos solicitudes

- test: `onvif::tests::if_the_retry_with_digest_is_also_a_401_the_camera_is_rejected_after_exactly_two_requests`
- red: `onvif.rs:998:9: assertion left == right failed left: ["GetSystemDateAndTime", "GetDeviceInformation"]` (sin reintento aun)
- green: cubierto por el cambio del ciclo 197 (ciclo con el test escrito antes de la implementacion).
- refactor: none
- commit: none (lead commits after review)

## Cycle 199: U159 (T128) 401 sin desafio o solo Basic, sin reintento

- test: `onvif::tests::a_401_without_a_challenge_or_with_only_basic_is_rejected_without_retry`
- red: el test pasaba antes de implementar (guarda de comportamiento previo). Retro-rojo: ver mutacion de `onvif.rs` en el ciclo 201 (0 MISSED, incluye los mutantes de `post_with_digest` y `http_digest_authorization`).
- green: n/a
- refactor: none
- commit: none (lead commits after review)

## Cycle 200: U160 (T128) 401 en GetSystemDateAndTime no impide seguir

- test: `onvif::tests::a_401_on_the_time_request_does_not_stop_the_inspection`
- red: `onvif.rs:1025:9: Err(CredentialsRejected)` (sin Digest no se aceptaba la camara de la prueba)
- green: cubierto por el ciclo 197. Retro-rojo del requisito "la hora no se reintenta" (mutante: la hora pasa por `post_with_digest`): `onvif.rs:1069:9: la hora no se reintenta: [("GetSystemDateAndTime", None), ("GetSystemDateAndTime", Some("Digest ...`
- refactor: none
- commit: none (lead commits after review)

## Cycle 201: A38 (T129) camara que exige HTTP Digest

- test: `us2_credentials::a_camera_that_demands_http_digest_is_added_with_the_right_password_and_never_leaks_it`, `us2_credentials::a_camera_that_demands_http_digest_rejects_a_wrong_password_with_the_usual_message`; `FakeCamera::with_http_digest` verifica la respuesta con MD5 (`md-5`, dev-dependency de nvr-tests) calculado aparte.
- red (retroactivo, la produccion ya estaba en verde por T128; mutante: `Some(header) => interpret_response(reply)` en `post_with_digest`): `us2_credentials.rs:135:5: assertion left == right failed left: Err(Camera(CredentialsRejected))`
- green: mutante revertido; test en verde.
- refactor: none
- commit: none (lead commits after review)

## Cycle 202: T130 mutacion de `onvif.rs`

- `cargo mutants -p nvr-domain --file crates/nvr-domain/src/onvif.rs`: 162 mutantes, 157 caught, 5 unviable, 0 missed, 0 timeout. No hizo falta ningun test nuevo.
- suite `cargo test --locked --workspace` en verde (118 dominio, 39 aceptacion, 17 integracion); lint limpio.
- commit: none (lead commits after review)

## Cycle 203: U162 (T131) camera_from_address: puerto por defecto, explicito y espacios

- test: `discovery::tests::an_address_becomes_a_camera_with_default_or_explicit_port_and_trimmed_spaces`
- red: `discovery.rs:281:62: called Result::unwrap() on an Err value: Invalid` (stub que siempre devolvia Invalid)
- green: parseo de `A.B.C.D[:puerto]`, URL sin `:80`, id `manual:` y nombre `Camara A.B.C.D`
- refactor: none
- commit: none (lead commits after review)

## Cycle 204: U163 (T131) entrada invalida

- test: `discovery::tests::text_that_is_not_an_ipv4_with_an_optional_valid_port_is_invalid`
- red: `discovery.rs:324:13: assertion left == right failed: "192.168.1.50:0" left: Ok(...) right: Err(Invalid)` (el resto de casos ya los cubria el parseo del ciclo 203)
- green: puerto 0 es invalido; bordes 255 / puerto 1 / 65535 aceptados, 256 / 65536 rechazados
- refactor: none
- commit: none (lead commits after review)

## Cycle 205: U164 (T131) fuera de la LAN

- test: `discovery::tests::public_loopback_and_unspecified_addresses_are_outside_the_lan`
- red: `discovery.rs:341:13: assertion left == right failed: 8.8.8.8 left: Ok(...) right: Err(OutsideLan)`
- green: `is_lan_address` antes de construir la camara; el formato se valida antes que la LAN
- refactor: none
- commit: none (lead commits after review)

## Cycle 206: U165 (T131) ya guardada

- test: `discovery::tests::an_address_already_saved_is_marked_by_id_or_by_host`
- red: `discovery.rs:361:9: assertion failed` (`already_saved` siempre false)
- green: marca por mismo `device_id` o mismo host de la URL de servicio guardada (nuevo `url_host`)
- refactor: none
- commit: none (lead commits after review)

## Cycle 207: U166 (T132) mensajes en español

- test: `messages::tests::address_errors_have_spanish_messages_with_a_suggested_action`, `messages::tests::the_no_cameras_message_mentions_adding_by_ip`
- red: `messages.rs:200:13: panicked` (stub vacio) y `messages.rs:216:9: panicked` (el aviso no mencionaba "Agregar por IP")
- green: `address_message` y la frase extra en `discovery_message(NoCameras)`
- refactor: none
- commit: none (lead commits after review)

## Cycle 208: U167 (T133) pantalla de busqueda

- test: `screens::search::tests::a_valid_address_is_picked_like_the_add_button_and_clears_the_message`, `an_invalid_or_public_address_shows_its_message_and_picks_nothing`, `an_address_already_saved_says_so_and_picks_nothing`
- red: `search.rs:397:43: called Option::unwrap/expect on None` (no se elegia nada); `assertion left == right failed left: None right: Some("La dirección no es válida...")`; `left: None right: Some("Esa cámara ya está agregada.")`
- green: `SearchScreen::submit_address` (decision pura, dibujo delgado: campo + boton "Agregar por IP"); `App::update` pasa `set_saved_services`. Bienvenida sin cambios (ya lleva a la busqueda).
- refactor: dos bloques `try_lock` de `app.rs` unidos
- commit: none (lead commits after review)

## Cycle 209: A39, A40 (T134) aceptacion

- test: `us1_discovery::a_camera_typed_by_ip_is_added_with_its_manual_id_and_derived_service_url`, `us1_discovery::an_invalid_or_public_address_is_rejected_in_spanish_and_nothing_goes_on_the_network`; `FakeCamera` registra ahora la URL (`urls`).
- red (retroactivo, produccion ya en verde; mutante: ruta `/onvif/device_servic`): `us1_discovery.rs:251:5: panicked` (A39); mutante `if false` en lugar de `is_lan_address`: `us1_discovery.rs:288:9: assertion left == right failed: 8.8.8.8 left: Ok(()) right: Err(OutsideLan)` (A40)
- green: mutantes revertidos
- refactor: none
- commit: none (lead commits after review)

## Cycle 210: T135 mutacion

- `cargo mutants -p nvr-domain` (`discovery.rs`, `messages.rs`): 67 mutantes, 58 caught, 7 unviable, 2 timeout (`percent_decode`, previos), 0 missed.
- `cargo mutants -p nvr-app` (`screens/search.rs`): 30 mutantes, 25 caught, 4 unviable, 1 missed: `SearchScreen::ui` -> `()` (dibujo egui puro).
- suite verde (124 dominio, 41 aceptacion, 38 app, 17 integracion); lint limpio.
- commit: none (lead commits after review)

## Cycle 211: U176 (T136) "ruta no existe" en StreamError y rtsp.rs

- test: `rtsp_decode::the_rtsp_source_reports_a_missing_path_as_not_found`, `the_rtsp_source_keeps_other_server_errors_as_unreachable`, `session::tests::a_missing_rtsp_path_in_a_live_session_is_no_signal_and_retries`
- red: `rtsp_decode.rs:341:5: panicked` (404 se reportaba como `Unreachable`); la variante `StreamError::NotFound` se agrego antes para compilar. Los otros dos tests nacen verdes (caracterizan: 503 sigue `Unreachable`; `NotFound` en sesion cae en la rama `_` = sin senal con espera).
- green: `open_error` mapea 401 → `CredentialsRejected`, 4xx restante → `NotFound`, lo demas → `Unreachable`
- refactor: none
- commit: none (lead commits after review)

## Cycle 212: U168-U173, U175 (T137) `probe_rtsp_paths`

- test: 10 tests en `probe::tests` (modulo nuevo `probe.rs`; `url_host` de discovery pasa a `pub(crate)`)
- red: U168 `probe.rs:94:71: called Result::unwrap() on an Err` (stub → `NoCompatibleStream`); tras el minimo para U168: U170 `probe.rs:157:71: unwrap on Err`; U171 `left: Err(NoCompatibleStream) right: Err(CredentialsRejected)`; U172 `left: Err(NoCompatibleStream) right: Err(Unreachable)`; U173 `left: ["rtsp://192.168.1.50:554/onvif1"] right: [6 URIs]`; U175 `probe.rs:261:87: unwrap on Err`. U169, el caso UnsupportedCodec y "Unreachable en fila posterior" no tuvieron rojo natural; retro-rojo del ultimo: mutante `if row == 0` → `if true`: `probe.rs:250:71: unwrap on Err`
- green: tabla `KNOWN_PATHS` (6 filas) y bucle con las condiciones de parada del contrato; el stream abierto se suelta en el acto
- refactor: none
- commit: none (lead commits after review)

## Cycle 213: U174 (T138) plan B en `add_camera` y `update_credentials`

- test: `store::tests::add_camera_falls_back_to_known_rtsp_paths_when_onvif_is_unreachable_or_not_soap`, `add_camera_does_not_probe_rtsp_when_onvif_rejects_the_credentials`, `update_credentials_also_falls_back_to_rtsp_and_keeps_the_saved_streams`
- refactor previo (en verde): `Env` gana `video: &dyn VideoSource` (cambio de firma en los constructores de tests de store, us1, us2, us4 y credentials.rs; `Services.video` en la app con `RetinaVideoSource`)
- red: `store.rs:1045:13: left: Err(Camera(Unreachable)) right: Ok(())`; `store.rs:1082:9` igual para update_credentials. (El doble de "no SOAP" devolvia texto sin etiquetas, que ONVIF no trata como `ProtocolError`; se uso `<a></b>`.) El caso de 401 nace verde.
- green: `inspect_or_probe` (ONVIF; solo `Unreachable`/`ProtocolError` activan `probe_rtsp_paths`); `refresh_address` no cambia
- refactor: none
- commit: none (lead commits after review)

## Cycle 214: A41, A42 (T139) aceptacion

- test: `us1_discovery::a_yoosee_without_onvif_is_added_by_ip_using_its_known_rtsp_paths_on_port_554`, `a_yoosee_with_a_wrong_password_is_rejected_after_a_single_open_and_nothing_is_saved`, `a_camera_with_onvif_but_no_compatible_stream_never_triggers_the_rtsp_plan_b`; dobles nuevos `FakeRtsp` (ruta → destino, cuenta aperturas) y `NoOnvif`
- red (retroactivo, produccion ya en verde): mutante `if false` en la guarda de `inspect_or_probe`: `us1_discovery.rs:352:5: left: Err(Camera(Unreachable)) right: Ok(())` (A41); mutante `Err(_) =>` (plan B ante cualquier error): `us1_discovery.rs:392:5: left: Ok(()) right: Err(Camera(NoCompatibleStream))`. A42 nace verde (la regla ya estaba en `probe_rtsp_paths`, cubierta por U171).
- green: mutantes revertidos
- refactor: none
- commit: none (lead commits after review)

## Cycle 215: T140 mutacion

- `cargo mutants -p nvr-domain --file probe.rs`: 3 mutantes (1 caught, 2 unviable); las guardas de `match` no generan mutantes: retro-rojo manual (ciclos 212 y 214). `-F inspect_or_probe` en `store.rs`: 1 mutante, unviable.
- `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/rtsp.rs`: 61 mutantes, 56 caught, 4 unviable, 1 timeout (`avc_to_annex_b` `+=`→`*=`, previo), 0 missed.
- suite verde (38 app, 138 dominio, 17 infra, 19 integracion, 44 aceptacion); lint limpio.
- commit: none (lead commits after review)

## Cycle 216: U177, U178 (T141) una pagina web no es ONVIF (revision del lead)

- test: `onvif::tests::a_non_success_status_other_than_401_is_a_protocol_error` (404/500/300 vs 200/299), `onvif::tests::device_info_without_its_response_element_is_a_protocol_error`
- red: `onvif.rs:512:9: left: Ok("<html><body><h1>404 Not Found</h1></body></html>") right: Err(ProtocolError)`; `onvif.rs:531:9: left: Ok(DeviceInfo { model: "", serial: "" }) right: Err(ProtocolError)`
- green: `interpret_response` trata todo estado fuera de 2xx (salvo 401/NotAuthorized) como `ProtocolError`; `parse_device_info` exige `GetDeviceInformationResponse`. Asi un servidor web sin ONVIF activa el plan B (FR-021) en vez de terminar en `NoCompatibleStream`.
- correccion de dobles (no de aserciones): los dobles de camara de `onvif.rs` y `store.rs` respondian a `GetDeviceInformation` con `<r>…</r>`, algo que ninguna camara ONVIF real envia; ahora envuelven en `GetDeviceInformationResponse`. Sin ese cambio fallaban 11 tests por la nueva regla, que es la correcta segun ONVIF.
- mutacion: `-F 'interpret_response|parse_device_info'`: 7 mutantes, 6 caught, 1 unviable, 0 missed. Suite verde (258), lint limpio.
- commit: con la fase 12

## Cycle 217: U179 (T142) icono de la app

- test: `icon::tests::the_window_icon_is_a_64px_rgba_image_with_a_transparent_corner_and_an_opaque_center`
- red: `error[E0425]: cannot find function \`window_icon\` in this scope`
- green: `crates/nvr-app/src/icon.rs` (`window_icon` con el RGBA de 64 px incrustado) conectado en `ViewportBuilder::with_icon`; `crates/nvr-app/build.rs` incrusta `assets/kuki.ico` como recurso del `.exe` con `windres` de mingw (sin dependencias nuevas; build.rs no tiene comportamiento probado: se verifica la seccion `.rsrc` con `objdump -h`). Iconos generados con `scripts/make-icon.sh` desde `assets/logo/mascota/kuki-mascota-v3.svg` (provisional hasta el logo final).
- suite verde (259), lint limpio, build release OK (+80 KB).
- commit: este

## Cycle 218: U179 (T142) icono de la app, corrección

- contexto: dos sesiones trabajaron en paralelo sobre el mismo árbol. El commit 555960e quedó con un `icon.rs` que
  tenía solo los tests (fase roja de la otra sesión) y sin `window_icon`; el test del ciclo 217
  (`the_window_icon_is_a_64px_rgba_image_with_a_transparent_corner_and_an_opaque_center`) no llegó al commit. Ese
  commit no compila los tests de `nvr-app`.
- tests: `icon::tests::window_icon_is_a_square_rgba_image`, `icon::tests::window_icon_has_transparent_corner_and_opaque_center`
- red: `error[E0425]: cannot find function \`window_icon\` in this scope` (visto antes del commit 555960e)
- green: `window_icon` decodifica el PNG incrustado `crates/nvr-app/assets/kuki-window.png` con
  `eframe::icon_data::from_png_bytes` (ya dependencia de eframe, sin crates nuevos). Íconos finales generados con
  `assets/logo/build_icons.py`: el `.ico` usa una versión simplificada de la mascota en 16/24/32 px y la completa
  en 48–256 px; se quitan `kuki-64.rgba`, `kuki-256.png` y `scripts/make-icon.sh`.
- commit: este
