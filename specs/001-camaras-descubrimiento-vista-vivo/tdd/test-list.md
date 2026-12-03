---
feature: 001-camaras-descubrimiento-vista-vivo
loop: outside-in
profile: .specify/memory/tdd-profile.md
spec_criteria: 18
planned_at: bc0926e
updated_at: 0b62a08 # + T121-T125 (segunda remediacion, sin commit aun)
suite_baseline: green
---

# Test List: Descubrimiento de cámaras y vista en vivo

**Convención de trazas**: `US1.2` = historia 1, escenario de aceptación 2 de `spec.md`. `EC-n` = n-ésimo punto de
la sección *Edge Cases* de `spec.md` (EC-1 cambio de IP, EC-2 nombres repetidos, EC-3 red caída, EC-4 dispositivos
no compatibles, EC-5 muchas cámaras, EC-6 contraseña con caracteres especiales, EC-7 archivo dañado, EC-8 cerrar
durante la búsqueda). `FR-nnn` y `SC-nnn` son los de `spec.md`. `INV:` marca una invariante registrada aquí con su
razón.

**Punto de entrada de las pruebas de aceptación**: los casos de uso de `nvr-domain`
(`contracts/domain-ports.md`) y, para lo que solo existe en pantalla, el estado de las pantallas de `nvr-app`
(sin renderizar). egui 0.28 no tiene arnés de pruebas de UI (`egui_kittest` llega en 0.29, que exige Rust 1.79), así
que el render real se valida con el quickstart. Las filas marcadas *(estado de pantalla)* son más débiles que un
end-to-end y lo dicen.

## Outer loop: acceptance behaviors

Tests en `tests/acceptance/` (`cargo test -p nvr-tests --test acceptance`).

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| A1  | Con tres cámaras respondiendo (una por dos interfaces), la búsqueda devuelve tres cámaras, cada una una vez, con nombre e IP | US1.1, FR-001, FR-003 | example | DONE | `us1_discovery::three_cameras_listed_once` |
| A2  | Sin respuestas, la búsqueda termina como "sin cámaras" con un mensaje en español que sugiere revisar encendido y red | US1.2, FR-004 | example | DONE | `us1_discovery::no_replies_ends_as_no_cameras_with_advice` |
| A3  | Durante la búsqueda se reporta progreso por cada intento enviado | US1.3, FR-004 | example | DONE | `us1_discovery::progress_is_reported_for_each_attempt` |
| A4  | Cancelar la búsqueda la termina como cancelada sin enviar más sondeos | US1.3, FR-004 | example | DONE | `us1_discovery::cancel_ends_cancelled_without_more_probes` |
| A5  | Una cámara ya guardada aparece marcada como ya agregada y no se duplica | US1.4 | example | DONE | `us1_discovery::saved_camera_is_marked_and_not_duplicated` |
| A6  | Con credenciales correctas, `add_camera` deja la cámara guardada con sus streams grid y full | US2.1, FR-006 | example | DONE | `us2_credentials::correct_credentials_save_the_camera_with_grid_and_full_streams` |
| A7  | Con credenciales rechazadas, `add_camera` informa "Usuario o contraseña incorrectos", no guarda nada y la misma cámara descubierta se puede reintentar | US2.2, FR-006 | example | DONE | `us2_credentials::rejected_credentials_say_so_save_nothing_and_allow_a_retry` |
| A8  | Tras guardar, un almacén nuevo cargado desde el mismo archivo contiene la cámara con credenciales utilizables | US2.3, FR-007 | example | DONE | `us2_credentials::a_reloaded_store_has_the_camera_with_usable_credentials` |
| A9  | `update_credentials` con una contraseña validada reemplaza la anterior en el archivo | US2.4, FR-009 | example | DONE | `us2_credentials::update_credentials_replaces_the_old_password_in_the_file` |
| A10 | `remove_camera` elimina la cámara y su contraseña protegida del archivo | US2.5, FR-009 | example | DONE | `us2_credentials::remove_camera_deletes_it_and_its_protected_password_from_the_file` |
| A11 | El campo de contraseña empieza oculto y se puede alternar a visible *(estado de pantalla)* | US2.6, FR-008 | example | DONE | `screens::credentials::tests::the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it` (T111: fusiona A11/U89/U90) |
| A12 | Con cuatro cámaras guardadas y funcionando, la vista en vivo tiene cuatro sesiones en `Live` entregando cuadros | US3.1, FR-010, FR-011 | example | DONE | `us3_live_view::four_saved_cameras_have_four_live_sessions_delivering_frames` |
| A13 | Si una cámara deja de enviar datos, su sesión pasa a `NoSignal` y las otras siguen entregando cuadros | US3.2, FR-011, FR-012 | example | DONE | `us3_live_view::a_camera_silent_for_ten_seconds_goes_no_signal_while_the_others_keep_delivering` |
| A14 | Una cámara sin señal que vuelve está otra vez en `Live` antes de 30 s de reloj simulado, sin acción del usuario | US3.3, FR-013, SC-005 | example | DONE | `us3_live_view::a_camera_that_comes_back_reconnects_by_itself_in_under_30_seconds` |
| A15 | Al cambiar el tamaño de la ventana, la cuadrícula recalculada mantiene recuadros 16:9 dentro de la ventana | US3.4, FR-010 | example | DONE | `us3_live_view::the_grid_maximizes_the_cell_area_and_keeps_16_9_for_any_window_size` |
| A16 | Sin cámaras guardadas, la pantalla inicial es la bienvenida | US3.5, FR-015 | example | DONE | `us3_live_view::without_saved_cameras_the_initial_screen_is_the_welcome` |
| A17 | Ampliar una cámara con señal cambia su sesión al stream full, y volver restaura el grid | US3.6, FR-014 | example | DONE | `us3_live_view::zooming_a_live_camera_switches_to_the_full_stream_and_going_back_restores_the_grid` |
| A18 | Con cámaras guardadas, la pantalla inicial es la vista en vivo | US4.1, FR-015 | example | DONE (test-after) | `us4_non_technical::with_saved_cameras_the_initial_screen_is_the_live_view` |
| A19 | Todo mensaje de error visible está en español, dice qué hacer y no contiene códigos, XML ni la contraseña | US4.2, FR-016, SC-006 | example | DONE (test-after) | `us4_non_technical::every_visible_message_is_spanish_says_what_to_do_and_has_no_jargon_or_password` |
| A20 | Una cámara guardada que responde desde otra IP actualiza su dirección sin duplicarse ni pedir credenciales | EC-1 | example | DONE | `us2_credentials::a_camera_that_changed_ip_is_updated_by_device_id_without_duplicating_or_asking_again` |
| A21 | Dos cámaras con el mismo nombre aparecen ambas, distinguibles por su IP | EC-2, FR-003 | example | DONE | `us1_discovery::same_name_cameras_are_both_listed_and_tell_apart_by_ip` |
| A22 | Sin red local, la búsqueda termina con el aviso de red no disponible en vez de esperar sin mensaje | EC-3 | example | DONE | `us1_discovery::network_down_gives_a_message_instead_of_silence` |
| A23 | Un dispositivo sin perfiles H.264 se rechaza al agregar con "no ofrece video en formato compatible" | EC-4, FR-006 | example | DONE | `us2_credentials::a_device_without_h264_profiles_is_rejected_as_incompatible` |
| A24 | Si la decodificación no alcanza el presupuesto, la sesión baja el fps objetivo e informa la reducción | EC-5, FR-018 | example | DONE | `us3_live_view::decoding_over_the_budget_lowers_the_fps_of_that_session_only_and_reports_it` |
| A25 | Una contraseña con acentos y símbolos se valida y se guarda correctamente | EC-6 | example | DONE | `us2_credentials::a_password_with_accents_and_symbols_is_validated_and_saved` |
| A26 | Con el archivo de configuración dañado, la app arranca con lista vacía, un aviso en español y una copia `.bak` | EC-7 | example | DONE | `us4_non_technical::a_corrupt_config_file_starts_empty_with_a_spanish_warning_and_a_backup`, `notices::tests::load_warnings_become_spanish_notices_until_dismissed` |
| A27 | Cerrar la app con una búsqueda en curso la cancela y libera el hilo de búsqueda | EC-8 | example | DONE | `screens::search::tests::dropping_the_worker_cancels_the_search_and_ends_its_thread` |
| A28 | Ni el archivo guardado ni los registros capturados contienen la contraseña en claro | FR-007, FR-008, SC-007 | example | DONE | `us2_credentials::neither_the_file_nor_anything_printable_contains_the_plain_password` |
| A29 | Agregar una cámara solo envía solicitudes autenticadas con las credenciales que ingresó el usuario | FR-005 | example | DONE | `us2_credentials::only_authenticated_requests_with_the_users_credentials_are_sent` |
| A30 | Las respuestas de descubrimiento con IP de origen o servicio fuera de la LAN no aparecen en la lista | FR-002 | example | DONE | `us1_discovery::replies_outside_the_lan_or_malformed_are_discarded` |
| A31 | `rename_camera` con un nombre válido queda persistido en el archivo | FR-009 | example | DONE | `us2_credentials::a_valid_rename_is_persisted_in_the_file` |
| A32 | Los transportes de red se niegan a enviar a una dirección fuera de la LAN | FR-019, FR-002 | example | DONE | `privacy::the_http_transport_refuses_a_destination_outside_the_lan_before_connecting`, `privacy::the_rtsp_source_refuses_a_destination_outside_the_lan_before_connecting`, `privacy::the_udp_transport_refuses_a_destination_outside_the_lan_before_sending` |
| A33 | Un códec que no es H.264 deja la cámara en `Unsupported`, sin reintentos, y las otras siguen en vivo (agregado en la fase US3: cubre T059) | EC-4 | example | DONE | `us3_live_view::a_camera_that_is_not_h264_is_unsupported_and_is_never_retried` |
| A34 | Un rechazo de credenciales deja la cámara en `AuthFailed`, sin reintentos, y las otras siguen en vivo (agregado en la fase US3: cubre T059) | FR-005 | example | DONE | `us3_live_view::rejected_credentials_leave_the_camera_auth_failed_and_are_never_retried` |
| A35 | La cámara número 17 se rechaza (máximo 16; agregado en T119: el test existía sin fila) | EC-5 | example | DONE (test-after) | `us2_credentials::the_seventeenth_camera_is_rejected` |
| A36 | Renombrar con un nombre inválido se rechaza y no cambia nada (agregado en T119: el test existía sin fila) | FR-009 | example | DONE (test-after) | `us2_credentials::renaming_with_an_invalid_name_is_rejected_and_changes_nothing` |
| A37 | El primer `UsernameToken` lleva un digest fijo calculado aparte (nonce y hora deterministas), de modo que un `password_digest` equivocado no pasa por usar el mismo código en el doble (agregado en T120) | FR-005 | characterization | DONE (characterization) | `us2_credentials::the_first_authenticated_request_carries_a_digest_computed_independently` |
| A38 | Una cámara que exige HTTP Digest (responde 401 con desafío `Digest` hasta recibir una respuesta correcta) se agrega con las credenciales correctas; con una contraseña equivocada da "Usuario o contraseña incorrectos" (Phase 10: muchas cámaras reales exigen HTTP Digest) | US2.1, US2.2, FR-006 | example | DONE | `us2_credentials::a_camera_that_demands_http_digest_is_added_with_the_right_password_and_never_leaks_it`, `us2_credentials::a_camera_that_demands_http_digest_rejects_a_wrong_password_with_the_usual_message` |
| A39 | Una cámara escrita por IP (`192.168.1.50:8080`) se agrega con credenciales correctas igual que una encontrada, con su `device_id` `manual:` y la URL de servicio derivada | US1.5, FR-020 | example | DONE | `us1_discovery::a_camera_typed_by_ip_is_added_with_its_manual_id_and_derived_service_url` |
| A40 | Una dirección inválida o pública escrita por el usuario se rechaza con mensaje en español y no se hace ninguna solicitud de red | US1.6, FR-020, FR-002 | example | DONE | `us1_discovery::an_invalid_or_public_address_is_rejected_in_spanish_and_nothing_goes_on_the_network` |
| A41 | Una cámara sin ONVIF con video en `/onvif1` y `/onvif2` (Yoosee) agregada por IP con credenciales correctas queda guardada con `full`=`/onvif1` y `grid`=`/onvif2` en el puerto 554 | US1.7, FR-021 | example | DONE | `us1_discovery::a_yoosee_without_onvif_is_added_by_ip_using_its_known_rtsp_paths_on_port_554` |
| A42 | La misma cámara con contraseña equivocada → "Usuario o contraseña incorrectos" tras una sola apertura rechazada, nada guardado | FR-021, FR-005 | example | DONE | `us1_discovery::a_yoosee_with_a_wrong_password_is_rejected_after_a_single_open_and_nothing_is_saved` |

## Inner loop: unit behaviors

Tests unitarios en `#[cfg(test)] mod tests` del mismo archivo; los de infraestructura en `tests/integration/`.

### `crates/nvr-domain/src/camera.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U1  | `Password` formateado con `Debug` muestra `***` | FR-008 | example | DONE | `camera::tests::password_debug_is_redacted` |
| U2  | `Password` formateado con `Display` muestra `***` | FR-008 | example | DONE | `camera::tests::password_display_is_redacted` |
| U3  | `Credentials` formateado con `Debug` incluye el usuario y no el texto de la contraseña | FR-008 | example | DONE | `camera::tests::credentials_debug_shows_user_but_not_password` |
| U4  | `Credentials` con usuario vacío se rechaza | FR-005 | example | DONE | `camera::tests::credentials_reject_empty_username` |
| U5  | `Credentials` acepta usuario Unicode y contraseña vacía | EC-6 | example | DONE | `camera::tests::credentials_accept_unicode_username_and_empty_password` |
| U6  | `RtspUri` rechaza una URI con usuario o contraseña incrustados | FR-008 | example | DONE | `camera::tests::rtsp_uri_rejects_embedded_credentials` |
| U7  | `RtspUri` acepta `rtsp://host:puerto/ruta` sin credenciales | FR-010 | example | DONE | `camera::tests::rtsp_uri_accepts_host_port_and_path_without_credentials` |
| U100 | `Password::expose` devuelve el texto original (agregado al matar un mutante de cargo-mutants) | FR-005 | example | DONE (test-after) | `camera::tests::password_expose_returns_original_text` |
| U8  | El nombre de una cámara guardada acepta 1 carácter y rechaza 0 | FR-009 | example | DONE | `camera::tests::name_accepts_one_character_and_rejects_empty` |
| U9  | El nombre acepta 60 caracteres y rechaza 61 | FR-009 | example | DONE | `camera::tests::name_accepts_sixty_characters_and_rejects_sixty_one` |
| U10 | El nombre con salto de línea se rechaza | FR-009 | example | DONE | `camera::tests::name_with_a_line_break_is_rejected` |

### `crates/nvr-domain/src/discovery.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U11 | `is_lan_address` acepta los extremos de `10/8` y rechaza `9.255.255.255` y `11.0.0.0` | FR-002 | example | DONE | `discovery::tests::lan_accepts_10_8_edges_and_rejects_neighbors` |
| U12 | Acepta los extremos de `172.16/12` y rechaza `172.15.255.255` y `172.32.0.0` | FR-002 | example | DONE | `discovery::tests::lan_accepts_172_16_12_edges_and_rejects_neighbors` |
| U13 | Acepta los extremos de `192.168/16` y rechaza `192.167.255.255` y `192.169.0.0` | FR-002 | example | DONE | `discovery::tests::lan_accepts_192_168_16_edges_and_rejects_neighbors` |
| U14 | Acepta los extremos de `169.254/16` y rechaza `169.253.255.255` y `169.255.0.0` | FR-002 | example | DONE | `discovery::tests::lan_accepts_169_254_16_edges_and_rejects_neighbors` |
| U15 | El `Probe` pide el tipo `dn:NetworkVideoTransmitter` | FR-001 | example | DONE | `discovery::tests::probe_asks_for_network_video_transmitters` |
| U16 | Cada intento lleva un `MessageID` UUID distinto, tomado del `Rng` inyectado | FR-001 | example | DONE | `discovery::tests::each_probe_has_a_distinct_uuid_message_id_from_the_rng` |
| U17 | Un `ProbeMatch` da `device_id` desde `EndpointReference/Address` | FR-003 | example | DONE | `discovery::tests::reply_device_id_comes_from_the_endpoint_address` |
| U18 | El nombre sale del scope `onvif://www.onvif.org/name/…`, decodificado de URL | FR-003 | example | DONE | `discovery::tests::reply_name_comes_from_the_name_scope_url_decoded` |
| U19 | Sin scope de nombre, el nombre es `Cámara <ip>` | FR-003 | example | DONE | `discovery::tests::reply_without_name_scope_is_named_after_its_ip` |
| U20 | Con varios `XAddrs`, se toma el primero con IP privada | FR-002 | example | DONE | `discovery::tests::reply_service_is_the_first_xaddr_with_a_lan_ip` |
| U21 | Una respuesta cuyos `XAddrs` son todos públicos se descarta | FR-002 | example | DONE | `discovery::tests::reply_with_only_public_xaddrs_is_discarded` |
| U22 | Una respuesta cuya IP de origen es pública se descarta | FR-002 | example | DONE | `discovery::tests::reply_from_a_public_source_ip_is_discarded` |
| U23 | Una respuesta con XML mal formado se descarta y las demás se conservan | EC-4 | example | DONE | `discovery::tests::malformed_reply_is_discarded_and_the_others_are_kept` |
| U24 | Dos respuestas con el mismo `device_id` producen una sola cámara | FR-003 | example | DONE | `discovery::tests::replies_with_the_same_device_id_make_one_camera` |
| U25 | Dos cámaras con igual nombre y distinto `device_id` se conservan ambas | EC-2 | example | DONE (test-after) | `discovery::tests::same_name_with_different_device_id_keeps_both_cameras` |
| U26 | `already_saved` es `true` si el `device_id` está guardado y `false` si no | US1.4 | example | DONE | `discovery::tests::already_saved_is_true_only_for_saved_device_ids` |
| U27 | Se envían 3 sondeos por cada interfaz IPv4 privada | FR-001, SC-002 | example | DONE | `discovery::tests::three_probes_are_sent_on_each_private_interface` |
| U28 | Las interfaces locales no privadas no reciben sondeos | FR-002 | example | DONE | `discovery::tests::non_private_interfaces_get_no_probes` |
| U29 | Cancelar entre intentos detiene los sondeos restantes | FR-004 | example | DONE | `discovery::tests::cancelling_between_attempts_stops_the_remaining_probes` |
| U30 | Se emite un evento de progreso por cada intento | FR-004 | example | DONE | `discovery::tests::one_progress_event_is_emitted_per_probe_sent` |
| U31 | Sin interfaces privadas, el resultado es "red no disponible" | EC-3 | example | DONE | `discovery::tests::without_private_interfaces_the_network_is_unavailable` |
| U32 | Si todas las interfaces fallan al enviar, el resultado es "red no disponible" | EC-3 | example | DONE | `discovery::tests::when_every_interface_fails_to_send_the_network_is_unavailable` |
| U101 | Las ventanas de escucha de los intentos suman unos 5 s (agregado al matar mutantes) | FR-001, SC-002 | example | DONE (test-after) | `discovery::tests::listen_windows_of_the_attempts_add_up_to_about_five_seconds` |
| U102 | Sondeos entregados sin respuestas terminan como "sin cámaras", no como red caída (agregado al matar mutantes) | US1.2 | example | DONE (test-after) | `discovery::tests::delivered_probes_without_replies_end_as_no_cameras` |

### `crates/nvr-domain/src/onvif.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U33 | `PasswordDigest` coincide con un vector conocido de Nonce, Created y contraseña | FR-006 | example | DONE | `onvif::tests::digest_matches_the_known_ws_security_vector` |
| U34 | `Created` usa la hora del reloj inyectado más el desfase de la cámara | FR-006 | example | DONE | `onvif::tests::created_is_the_local_time_plus_the_camera_offset_in_utc` |
| U35 | Una contraseña con acentos se digiere como bytes UTF-8 | EC-6 | example | DONE (test-after) | `onvif::tests::a_password_with_accents_is_digested_as_utf8_bytes` |
| U36 | `GetSystemDateAndTime` en UTC se convierte en el desfase respecto del reloj local | FR-006 | example | DONE | `onvif::tests::camera_utc_time_becomes_the_offset_from_the_local_clock` |
| U37 | `GetDeviceInformation` da modelo y número de serie | FR-003 | example | DONE | `onvif::tests::device_information_gives_model_and_serial_number` |
| U38 | HTTP 401 se interpreta como `CredentialsRejected` | FR-006 | example | DONE | `onvif::tests::http_401_is_credentials_rejected` |
| U39 | Un fault `ter:NotAuthorized` con HTTP 400 o 500 se interpreta como `CredentialsRejected` | FR-006 | example | DONE | `onvif::tests::a_not_authorized_fault_with_http_400_or_500_is_credentials_rejected` |
| U40 | Tiempo agotado o conexión rechazada se interpreta como `Unreachable` | FR-016 | example | DONE | `onvif::tests::timeout_or_refused_connection_is_unreachable` |
| U41 | Una respuesta con XML inválido se interpreta como `ProtocolError` | FR-016 | example | DONE | `onvif::tests::a_reply_with_invalid_xml_is_a_protocol_error` |
| U42 | `GetProfiles` da resolución y códec por perfil | FR-010 | example | DONE | `onvif::tests::profiles_give_resolution_and_codec_for_each_profile` |
| U43 | `grid` es el perfil H.264 de menor resolución y `full` el de mayor | FR-010 | example | DONE | `onvif::tests::grid_is_the_smallest_h264_profile_and_full_the_largest` |
| U44 | Con un solo perfil H.264, `grid` y `full` son el mismo | FR-010 | example | DONE (test-after) | `onvif::tests::with_a_single_h264_profile_grid_and_full_are_the_same` |
| U45 | Los perfiles que no son H.264 se ignoran al elegir | EC-4 | example | DONE | `onvif::tests::profiles_that_are_not_h264_are_ignored_when_choosing` |
| U46 | Sin perfiles H.264 el resultado es `NoCompatibleStream` | EC-4 | example | DONE (test-after) | `onvif::tests::without_h264_profiles_there_is_no_compatible_stream` |
| U47 | La URI de `GetStreamUri` se guarda sin usuario ni contraseña aunque la cámara los incluya | FR-008 | example | DONE | `onvif::tests::the_stream_uri_is_kept_without_user_or_password_even_if_the_camera_sends_them` |
| U104 | `inspect_camera` pide la hora sin autenticar y luego hace llamadas con `UsernameToken` (sin la contraseña en el sobre) y devuelve los streams grid y full (agregado en la fase US2: cubre T042) | FR-005, FR-006 | example | DONE | `onvif::tests::inspecting_a_camera_returns_its_grid_and_full_streams_with_authenticated_requests` |
| U106 | Los perfiles de `GetProfiles` con sangria o saltos de línea se leen igual que compactos (agregado al fallar A6 con los fixtures) | FR-010 | example | DONE | `onvif::tests::indented_profiles_parse_like_compact_ones` |
| U110 | Las conversiones fecha <-> segundos Unix son correctas en años bisiestos y bordes de mes (agregado al matar mutantes) | FR-006 | example | DONE (test-after) | `onvif::tests::dates_convert_both_ways_across_leap_years_and_month_edges` |
| U111 | El usuario y la contraseña se quitan solo de la autoridad de la URI (agregado al matar mutantes) | FR-008 | example | DONE (test-after) | `onvif::tests::userinfo_is_stripped_only_from_the_authority` |
| U112 | Cada solicitud autenticada lleva un nonce distinto de 16 bytes (agregado al matar mutantes) | FR-006 | example | DONE (test-after) | `onvif::tests::each_authenticated_request_carries_a_fresh_16_byte_nonce` |
| U113 | El tamaño de un perfil es su cantidad de píxeles, no la suma de sus lados (agregado al matar mutantes) | FR-010 | example | DONE (test-after) | `onvif::tests::profile_size_is_the_pixel_count_not_a_sum_of_sides` |
| U114 | `GetCapabilities` da la URL del servicio Media, y `GetProfiles`/`GetStreamUri` se envían a esa URL (agregado en revisión: muchas cámaras exponen Media en otra ruta) | FR-006, FR-010 | example | DONE | `onvif::tests::media_calls_go_to_the_media_xaddr_from_get_capabilities` |
| U115 | Sin `XAddr` de Media en `GetCapabilities`, las llamadas de Media usan la URL del servicio Device | FR-010 | example | DONE (test-after) | `onvif::tests::without_a_media_xaddr_media_calls_use_the_device_url` |
| U116 | `local_interfaces` devuelve solo las interfaces IPv4 privadas del equipo, enumeradas con `if-addrs` (T028) | FR-001, FR-002 | example | DONE | `discovery::tests::only_private_ipv4_addresses_are_kept_from_an_interface_list` (filtro puro); T114: `udp::tests::only_the_lan_addresses_of_the_enumerated_interfaces_are_returned`, `udp::tests::no_interfaces_or_only_public_ones_give_an_empty_list`, `udp::tests::the_real_enumeration_returns_exactly_the_private_addresses_of_this_machine`, `udp::tests::the_transport_reports_exactly_the_interfaces_it_was_built_with` |
| U117 | Un `XAddr` de Media fuera de la LAN se ignora y las llamadas de Media usan la URL del servicio Device | FR-002, FR-010 | example | DONE | `onvif::tests::a_media_xaddr_outside_the_lan_is_ignored_in_favor_of_the_device_url` |

### `crates/nvr-domain/src/store.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U48 | Al guardar se escribe `version: 1` y `password_protected` en base64 del blob del protector | FR-007 | example | DONE | `store::tests::saving_writes_version_1_and_the_password_as_base64_of_the_protected_blob` |
| U49 | El JSON guardado no contiene el texto de la contraseña | FR-007, SC-007 | example | DONE (test-after) | `store::tests::the_saved_json_contains_neither_the_plain_password_nor_its_plain_base64` |
| U50 | Guardar y volver a cargar devuelve las mismas cámaras | FR-007 | example | DONE | `store::tests::saving_and_loading_again_returns_the_same_cameras` |
| U51 | Los campos desconocidos de una cámara se conservan al guardar | INV: compatibilidad hacia adelante (contracts/config-file.md) | example | DONE | `store::tests::unknown_camera_fields_are_kept_when_saving` |
| U52 | Un `device_id` duplicado al leer conserva el primero y emite un aviso | FR-003 | example | DONE | `store::tests::a_duplicate_device_id_keeps_the_first_and_warns` |
| U53 | Una `version` mayor a la conocida carga vacío y el almacén se niega a sobrescribir el archivo | EC-7 | example | DONE | `store::tests::a_newer_file_version_loads_empty_and_the_store_refuses_to_overwrite_it` |
| U54 | JSON inválido pone el archivo en cuarentena, carga vacío y emite un aviso | EC-7 | example | DONE | `store::tests::invalid_json_is_quarantined_loads_empty_and_warns` |
| U55 | Un error de lectura se trata igual que un archivo dañado | EC-7 | example | DONE | `store::tests::a_read_error_is_treated_like_a_corrupt_file` |
| U56 | Sin archivo, carga vacío y sin aviso | FR-015 | example | DONE (test-after) | `store::tests::without_a_file_the_store_loads_empty_with_no_warning` |
| U57 | Una contraseña que no se puede descifrar deja esa cámara en `AuthFailed` y carga las demás | EC-7, US2.3 | example | DONE | `store::tests::an_undecryptable_password_leaves_that_camera_auth_failed_and_loads_the_rest` |
| U58 | Con 15 cámaras se puede agregar la 16.ª y con 16 se rechaza la 17.ª | INV: límite de 16 cámaras (spec, Assumptions) | example | DONE | `store::tests::with_15_cameras_the_16th_can_be_added_and_the_17th_is_rejected` |
| U59 | Agregar un `device_id` ya guardado actualiza su dirección en vez de duplicarlo | EC-1 | example | DONE | `store::tests::adding_a_saved_device_id_updates_its_address_instead_of_duplicating` |
| U60 | Cada cambio (agregar, renombrar, actualizar, eliminar) hace exactamente una escritura atómica | FR-007 | example | DONE | `store::tests::every_change_makes_exactly_one_atomic_write` |
| U61 | Renombrar con un nombre inválido deja el almacén y el archivo sin cambios | FR-009 | example | DONE (test-after) | `store::tests::renaming_with_an_invalid_name_leaves_the_store_and_the_file_unchanged` |
| U62 | Credenciales nuevas rechazadas por la cámara dejan la contraseña anterior | US2.4 | example | DONE (test-after) | `store::tests::new_credentials_rejected_by_the_camera_keep_the_previous_password` |
| U105 | Una cámara guardada vista en otra dirección actualiza su URL y streams con las credenciales guardadas, sin pedirlas (agregado: A20 pide no preguntar credenciales; U59 solo cubre el alta repetida) | EC-1 | example | DONE | `store::tests::a_saved_camera_seen_at_a_new_address_is_refreshed_with_its_stored_credentials` |
| U63 | `initial_screen` es la vista en vivo con al menos una cámara y la bienvenida con cero | FR-015 | example | DONE | `store::tests::the_initial_screen_is_live_view_with_a_camera_and_welcome_with_none` |

### `crates/nvr-domain/src/session.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U64 | `Connecting` pasa a `Live` con el primer cuadro decodificado | FR-011 | example | DONE | `session::tests::connecting_becomes_live_with_the_first_decoded_frame` |
| U65 | `Live` sigue en `Live` a los 9,9 s sin datos y pasa a `NoSignal` a los 10 s | FR-011 | example | DONE | `session::tests::live_stays_live_at_9_9_seconds_without_data_and_goes_no_signal_at_10` |
| U66 | Un fallo al abrir el stream pasa de `Connecting` a `NoSignal` | FR-011 | example | DONE | `session::tests::a_failure_opening_the_stream_goes_from_connecting_to_no_signal` |
| U67 | `NoSignal` vuelve a `Connecting` al cumplirse la espera | FR-013 | example | DONE | `session::tests::no_signal_goes_back_to_connecting_when_the_wait_is_over` |
| U68 | Las esperas sucesivas son 1, 2, 4 y 8 s | FR-013 | example | DONE | `session::tests::successive_waits_are_1_2_4_and_8_seconds` |
| U69 | La espera tope es 15 s: tras 8 s viene 15 y luego 15 | FR-013, SC-005 | example | DONE | `session::tests::the_wait_is_capped_at_15_seconds` |
| U70 | El jitter del `Rng` suma entre 0 y 1 s a cada espera | FR-013, SC-005 | example | DONE | `session::tests::the_rng_jitter_adds_between_0_and_1_second_to_each_wait` |
| U71 | Al llegar a `Live` la siguiente espera vuelve a 1 s | FR-013 | example | DONE | `session::tests::reaching_live_resets_the_next_wait_to_one_second` |
| U72 | Un códec que no es H.264 deja la sesión en `Unsupported` y no reintenta | EC-4 | example | DONE | `session::tests::a_codec_that_is_not_h264_leaves_the_session_unsupported_without_retrying` |
| U73 | Un rechazo de credenciales deja la sesión en `AuthFailed` y no reintenta | FR-005 | example | DONE | `session::tests::rejected_credentials_leave_the_session_auth_failed_without_retrying` |
| U74 | Por defecto la sesión abre `grid_uri` y en modo ampliado `full_uri` | FR-014 | example | DONE | `session::tests::by_default_the_session_opens_the_grid_uri` y `session::tests::zooming_reopens_the_stream_with_the_full_uri_and_unzooming_restores_the_grid` |
| U75 | Cada cuadro decodificado se entrega al sink | FR-010 | example | DONE | `session::tests::every_decoded_frame_is_delivered_to_the_sink` |
| U76 | Con decodificación promedio por encima del presupuesto, el fps objetivo baja y se reporta | FR-018 | example | DONE | `session::tests::a_moving_average_of_8_decodes_over_the_budget_lowers_the_target_fps` |
| U77 | Con decodificación promedio por debajo del presupuesto, el fps objetivo no cambia | FR-018 | example | DONE (test-after) | `session::tests::decoding_within_the_budget_never_changes_the_target_fps`, `session::tests::each_step_down_is_judged_against_its_own_budget_and_5_fps_is_the_floor` |
| U118 | Un stream que se cierra o falla mientras está `Live` pasa a `NoSignal` de inmediato, no a los 10 s (agregado en la fase US3) | FR-011 | example | DONE | `session::tests::a_stream_that_closes_while_live_goes_no_signal_at_once` |
| U119 | Una cámara guardada cuyo códec no es H.264 arranca en `Unsupported` y nunca abre el stream (agregado: T064 `StreamSelection.codec`) | EC-4 | example | DONE | `session::tests::a_saved_camera_that_is_not_h264_starts_unsupported_and_never_opens_a_stream` |
| U120 | Una cámara guardada con la contraseña sin descifrar (`auth_failed`) arranca en `AuthFailed` y nunca abre el stream (agregado: une U57 con la sesión) | FR-005, EC-7 | example | DONE | `session::tests::a_saved_camera_with_an_undecryptable_password_starts_auth_failed_and_never_opens` |
| U121 | `run` da pasos hasta que quien llama pide parar (agregado: T064 `CameraSession::run`) | FR-011 | example | DONE | `session::tests::run_keeps_stepping_until_the_caller_asks_to_stop` |
| U122 | `run` termina por sí sola cuando la sesión llega a un estado terminal (agregado) | FR-005, EC-4 | example | DONE | `session::tests::run_returns_by_itself_when_the_session_becomes_terminal` |

### `crates/nvr-domain/src/layout.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U78 | `grid_for` con 0 cámaras no da recuadros | FR-010 | example | DONE (test-after) | `layout::tests::zero_cameras_give_no_cells` |
| U79 | Con 1 cámara da 1×1 del mayor tamaño 16:9 que cabe | FR-010 | example | DONE | `layout::tests::one_camera_gets_the_biggest_16_9_cell_that_fits` |
| U80 | Con 4 cámaras en ventana 16:9 da 2×2 | FR-010 | example | DONE | `layout::tests::four_cameras_in_a_16_9_window_make_a_2_by_2_grid` |
| U81 | Con 5 cámaras en ventana 16:9 da 3×2 | FR-010 | example | DONE | `layout::tests::five_cameras_in_a_16_9_window_make_a_3_by_2_grid` |
| U82 | En una ventana alta y angosta prefiere más filas que columnas | US3.4 | example | DONE (test-after) | `layout::tests::a_tall_narrow_window_prefers_more_rows_than_columns` |
| U83 | Con 16 cámaras en ventana 16:9 da 4×4 | FR-010 | example | DONE (test-after) | `layout::tests::sixteen_cameras_in_a_16_9_window_make_a_4_by_4_grid` |
| U84 | Los recuadros siempre son 16:9 y caben en la ventana (muestreado en los tamaños anteriores) | US3.4 | example | DONE (test-after) | `layout::tests::cells_are_always_16_9_and_fit_inside_the_window` |
| U124 | Una cuadrícula con recuadros apenas más grandes gana a una más ancha, solo un empate lo gana la más ancha (agregado al matar un mutante de cargo-mutants; test-after) | FR-010 | example | DONE (test-after) | `layout::tests::a_grid_with_a_slightly_bigger_cell_beats_a_wider_one` |
| U125 | Una URL solo es local si su host es una IP de la LAN o loopback; nombres, IPv6, IP públicas y userinfo engañoso se rechazan (agregado en T077) | FR-019 | example | DONE | `discovery::tests::only_urls_to_a_lan_or_loopback_ip_are_local` |

### `crates/nvr-domain/src/messages.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U85 | Cada variante de error tiene un mensaje en español no vacío con una acción sugerida | FR-016 | example | DONE | `messages::tests::every_error_has_a_spanish_message_with_a_suggested_action` |
| U103 | `discovery_message` da mensaje solo para "sin cámaras" y "red no disponible" (agregado al matar mutantes; antes cubierto solo por A2/A22 en otro crate) | FR-016 | example | DONE (test-after) | `messages::tests::discovery_outcomes_have_messages_only_when_the_user_needs_one` |
| U109 | `store_message` da un mensaje en español con acción sugerida para cada fallo del almacén (agregado en la fase US2 para la pantalla de credenciales) | FR-016 | example | DONE | `messages::tests::store_errors_have_spanish_messages_with_a_suggested_action` |
| U127 | `warning_message` da un mensaje en español con acción sugerida para cada aviso de carga (agregado en T119: el test existía sin fila) | FR-016 | example | DONE (test-after) | `messages::tests::load_warnings_have_spanish_messages_with_a_suggested_action` |

### `crates/nvr-app/src/frames.rs`

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U86 | El buzón entrega solo el último cuadro publicado | FR-018 | example | DONE | `frames::tests::the_mailbox_delivers_only_the_last_published_frame` |
| U87 | Tras tomar el cuadro, el buzón queda vacío hasta el siguiente | FR-018 | example | DONE (test-after) | `frames::tests::after_taking_the_frame_the_mailbox_is_empty_until_the_next_one` |
| U88 | Publicar sobre un cuadro no consumido lo reemplaza sin bloquear | FR-018 | example | DONE | `frames::tests::publishing_over_an_unconsumed_frame_replaces_it_without_blocking` |

### `crates/nvr-app/src/screens/grid.rs` *(estado de pantalla)*

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U123 | Cada estado sin video tiene su texto en español ("Conectando…", "Sin señal", "Formato no compatible", "Revisar contraseña") y `Live` no tiene texto (agregado en la fase US3) | FR-016 | example | DONE | `screens::grid::tests::each_status_without_video_has_its_spanish_label` |

### `crates/nvr-app/src/screens/credentials.rs` *(estado de pantalla)*

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U89 | El campo de contraseña empieza oculto | US2.6 | example | DONE | `screens::credentials::tests::the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it` (fusionado con A11 en T111) |
| U90 | Alternar "Mostrar" hace visible la contraseña y alternar de nuevo la oculta | US2.6 | example | DONE (test-after) | `screens::credentials::tests::the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it` (fusionado con A11 en T111) |

### `crates/nvr-infra` (tests en `tests/integration/`)

| id  | behavior | traces | kind | state | test |
| --- | --- | --- | --- | --- | --- |
| U91 | `UdpDiscoveryTransport` recibe el `ProbeMatch` de un respondedor falso en loopback | FR-001 | example | DONE | `discovery_udp::udp_transport_receives_the_probe_match_from_a_fake_responder` |
| U92 | `HttpSoapTransport` devuelve el estado 401 del servidor falso | FR-006 | example | DONE | `soap_http::http_transport_returns_the_401_status_of_the_fake_server` |
| U93 | `HttpSoapTransport` devuelve tiempo agotado cuando el servidor no responde | FR-016 | example | DONE (test-after) | `soap_http::http_transport_times_out_when_the_server_does_not_answer` |
| U107 | `HttpSoapTransport` devuelve estado y cuerpo de una respuesta 200 válida (agregado: T038 pide el caso de respuesta válida) | FR-006 | example | DONE (test-after) | `soap_http::http_transport_returns_status_and_body_of_a_valid_response` |
| U94 | `FsConfigStorage::write_atomic` deja el contenido nuevo y ningún `.tmp` | FR-007 | example | DONE | `fs_storage::write_atomic_leaves_the_new_content_and_no_tmp_file` |
| U95 | `FsConfigStorage::quarantine_corrupt` renombra a `cameras.json.bak-AAAAMMDD-HHMMSS` | EC-7 | example | DONE | `fs_storage::quarantine_renames_the_file_with_a_utc_timestamp` |
| U96 | `RetinaVideoSource` entrega unidades de acceso H.264 desde un servidor RTSP falso | FR-010 | example | DONE (test-after) | `rtsp_decode::the_rtsp_source_delivers_the_access_units_of_the_fake_server`, `rtsp_decode::the_rtsp_source_reports_rejected_credentials` |
| U97 | `OpenH264Decoder` produce un cuadro RGBA de 640×360 desde el clip de prueba | FR-010 | example | DONE | `rtsp_decode::the_decoder_turns_the_test_clip_into_an_rgba_frame_of_640_by_360` |
| U98 | El registro reemplaza usuario y contraseña de una URL RTSP por `***` | FR-008 | example | DONE | `logging::tests::user_and_password_of_an_rtsp_url_are_replaced_by_stars` |
| U99 | El registro rota al superar 1 MB y conserva como máximo 3 archivos | INV: logs acotados (research R7b) | example | DONE | `log_rotation::log_rotates_past_the_limit_and_keeps_at_most_three_files` |
| U108 | `RotatingFile::append` nunca escribe credenciales de URLs (agregado: une U98 con el archivo) | FR-008 | example | DONE | `log_rotation::appended_lines_never_contain_url_credentials` |
| U126 | Con fps objetivo reducido, solo se convierten a RGBA y se entregan al sink los cuadros que respetan el intervalo 1/fps; los demás se decodifican (dependencias H.264) pero se descartan (agregado en revisión: reportar el fps no reducía la carga) | FR-018, EC-5 | example | DONE | `session::tests::at_a_reduced_fps_a_frame_before_the_interval_is_decoded_but_not_converted_or_delivered`, `rtsp_decode::skipping_decodes_keeps_the_inter_frame_references_so_the_last_frame_is_identical` |
| U128 | A 15 fps (sin reducir) se entrega todo cuadro aunque llegue antes del intervalo (agregado en T119: caracterización de U126) | FR-018, EC-5 | characterization | DONE | `session::tests::at_15_fps_every_frame_is_delivered_even_if_it_comes_before_the_interval` |
| U129 | `avcc_parameter_sets` da SPS y PPS en orden de un avcC con 1 SPS y 1 PPS (T113) | FR-010 | characterization | DONE (characterization) | `rtsp::tests::an_avcc_with_one_sps_and_one_pps_yields_both_in_order` |
| U130 | Con 2 SPS salen los dos antes del PPS; el contador de SPS usa solo los 5 bits bajos (T113) | FR-010 | characterization | DONE (characterization) | `rtsp::tests::an_avcc_with_two_sps_yields_both_before_the_pps` |
| U131 | Con 2 PPS salen los dos después del SPS (T113) | FR-010 | characterization | DONE (characterization) | `rtsp::tests::an_avcc_with_two_pps_yields_both_after_the_sps` |
| U132 | Un avcC sin SPS ni PPS da una lista vacía (T113) | FR-010 | characterization | DONE (characterization) | `rtsp::tests::an_avcc_without_parameter_sets_yields_an_empty_list` |
| U133 | Un avcC truncado en cualquier punto da `None` (T113) | FR-010 | characterization | DONE (characterization) | `rtsp::tests::a_truncated_avcc_yields_none_at_every_cut_point` |
| U134 | `avc_to_annex_b` pone cada SPS/PPS y cada NAL detrás de un código de inicio (T113) | FR-010 | characterization | DONE (characterization) | `rtsp::tests::annex_b_puts_each_parameter_set_and_each_nal_behind_a_start_code` |
| U135 | Un cuadro cuya longitud de NAL excede los datos se rechaza (T113) | FR-010 | characterization | DONE (characterization) | `rtsp::tests::a_frame_whose_nal_length_overruns_the_data_is_rejected` |
| U136 | Con SPS/PPS anunciados solo en el SDP (no por RTP) el video se decodifica igual: el adaptador los antepone al IDR (T113) | FR-010, US3.1 | characterization | DONE (characterization) | `rtsp_decode::parameter_sets_announced_only_in_the_sdp_still_give_decodable_video` |
| U137 | La URL de una línea de registro termina en el espacio y un `@` posterior no se toca (T115) | FR-008 | characterization | DONE (characterization) | `logging::tests::a_url_without_a_path_ends_at_the_whitespace_and_later_at_signs_are_untouched` |
| U138 | Una `/` justo tras la autoridad la termina y la ruta no se toca (T115) | FR-008 | characterization | DONE (characterization) | `logging::tests::a_slash_right_after_the_authority_ends_it_and_the_path_is_untouched` |
| U139 | La rotación ocurre con 101 bytes y no con 100 (borde exacto) (T115) | INV: logs acotados | characterization | DONE (characterization) | `log_rotation::a_line_that_fills_the_file_exactly_does_not_rotate_but_one_byte_more_does` |
| U140 | Líneas que caben no rotan y un archivo vacío no se rota por una línea larga (T115) | INV: logs acotados | characterization | DONE (characterization) | `log_rotation::small_lines_that_fit_never_rotate_and_an_empty_file_is_not_rotated_for_a_long_line` |
| U141 | `FileLogger::log` escribe una línea con hora, nivel y mensaje redactado (T115) | FR-008 | characterization | DONE (characterization) | `logging::tests::the_file_logger_writes_a_timestamped_redacted_line_per_record` |
| U142 | `FileLogger::enabled` admite hasta `Info` y no `Debug` ni `Trace` (T115) | FR-008 | characterization | DONE (characterization) | `logging::tests::the_file_logger_is_enabled_up_to_info_and_not_for_debug_or_trace` |
| U143 | `FileLogger::init` instala el registro global: las líneas `info!` llegan redactadas al archivo, las `debug!` no, y no se instala dos veces (T115) | FR-008 | characterization | DONE (characterization) | `logging::tests::the_installed_logger_writes_info_lines_redacted_and_skips_debug_ones` |
| U144 | El ampliado marca solo el recuadro elegido y volver limpia todas las banderas (T118) | US3.6 | characterization | DONE (characterization) | `grid::tests::zooming_flags_only_the_chosen_tile_and_going_back_clears_every_flag` |
| U145 | Soltar un recuadro pide parar el hilo de su sesión (T118) | US3.6, EC-5 | characterization | DONE (characterization) | `grid::tests::dropping_a_tile_asks_its_session_thread_to_stop` |
| U146 | El hilo publica el estado solo si cambió y la bandera de carga siempre sigue a la sesión (T118) | FR-018, US3.2 | characterization | DONE (characterization) | `grid::tests::a_new_state_is_published_once_and_the_load_flag_always_follows_the_session` |
| U147 | Solo un clic sobre un recuadro en vivo cuenta (T118) | US3.6 | characterization | DONE (characterization) | `grid::tests::only_a_click_on_a_live_tile_counts` |
| U148 | Un cuadro publicado se vuelve textura y se consume (T118) | US3.1 | characterization | DONE (characterization) | `grid::tests::a_published_frame_becomes_a_texture_once_and_is_consumed` |
| U149 | Geometría: 2x2 con separación, cuadrícula centrada en un área desplazada, un recuadro solo, cámara ampliada centrada y proporción 16:9 (T118) | US3.4 | characterization | DONE (characterization) | `grid::tests::four_tiles_fill_a_two_by_two_grid_with_a_gap_between_them; the_grid_is_centered_in_an_offset_area_and_a_lone_tile_is_not_stretched; the_zoomed_camera_is_one_cell_centered_in_the_area; the_tile_aspect_is_sixteen_by_nine` |
| U150 | `SearchWorker::progress/outcome` exponen el último avance y el resultado; sin interfaces no hay avance (T118) | US1.3, EC-1 | characterization | DONE (characterization) | `search::tests::a_finished_worker_exposes_its_outcome_and_its_last_progress; a_search_without_interfaces_ends_with_no_progress_and_the_network_down_outcome` |
| U151 | Fracción de la barra, etiqueta del botón, fila de cámara y quién puede agregarse (T118) | US1.2, US1.3 | characterization | DONE (characterization) | `search::tests::the_progress_bar_fraction_is_sent_over_total_and_empty_without_progress; the_search_button_offers_retry_only_after_a_result; a_camera_row_names_it_and_marks_the_saved_ones_and_only_new_ones_can_be_added` |
| U152 | Estado de `SearchScreen`: guardadas, cámara elegida entregada una vez, iniciar limpia el resultado, recoger y cancelar (T118) | US1.3, US1.4 | characterization | DONE (characterization) | `search::tests::saved_ids_are_remembered_and_the_picked_camera_is_handed_out_once; starting_a_search_clears_the_previous_result_and_collecting_stores_the_new_one; collecting_with_no_search_or_an_unfinished_one_changes_nothing; cancelling_drops_the_worker_and_leaves_the_cancelled_outcome` |
| U153 | Transiciones de `CredentialsScreen`: abrir, terminar bien o mal, trabajo en hilo, enviar sin usuario, enviar alta y cambio de contraseña (T118) | US2.2, US2.4 | characterization | DONE (characterization) | `credentials::tests::a_fresh_screen_has_no_form_and_beginning_an_add_opens_a_clean_one; opening_a_form_resets_the_fields_and_the_error; a_finished_job_closes_the_form_and_a_failed_one_keeps_it_with_the_spanish_message; polling_an_unfinished_job_changes_nothing; a_job_runs_off_the_ui_thread_and_its_result_is_collected_by_poll; submitting_without_a_username_shows_the_message_and_starts_nothing; submitting_an_add_validates_against_the_camera_and_reports_its_failure; submitting_a_password_change_targets_the_saved_camera_and_renaming_submits_nothing` |
| U154 | El botón "Agregar" solo se dibuja para cámaras nuevas y devuelve si se pulsó (T124) | US1.4 | example | DONE (test-after) | `search::tests::the_add_button_is_drawn_only_for_new_cameras_and_reports_the_click` |
| U155 | Cancelar cierra el formulario; si no, sigue abierto sobre el mismo destino (T124) | US2.2, US1.3 | example | DONE (test-after) | `credentials::tests::cancelling_closes_the_form_and_otherwise_it_stays_open_on_the_same_target` |
| U156 | La respuesta HTTP Digest para un desafío dado coincide con un vector conocido (RFC 2617 "Mufasa", `qop=auth`) y la contraseña no aparece en la cabecera | FR-006, FR-008 | example | DONE | `onvif::tests::http_digest_response_matches_the_rfc_2617_vector_and_hides_the_password` |
| U157 | `inspect_camera`: un 401 con desafío `WWW-Authenticate: Digest` se repite una vez con `Authorization: Digest` y la cámara se acepta | FR-006 | example | DONE | `onvif::tests::a_401_with_a_digest_challenge_is_retried_once_with_authorization_and_accepted` |
| U158 | `inspect_camera`: si el reintento con Digest vuelve a dar 401 → `CredentialsRejected`, con exactamente dos solicitudes (sin fuerza bruta) | FR-005, FR-006 | example | DONE | `onvif::tests::if_the_retry_with_digest_is_also_a_401_the_camera_is_rejected_after_exactly_two_requests` |
| U159 | `inspect_camera`: un 401 sin desafío o con solo `Basic` → `CredentialsRejected` sin reintento (Basic enviaría la contraseña en claro) | FR-008 | example | DONE | `onvif::tests::a_401_without_a_challenge_or_with_only_basic_is_rejected_without_retry` |
| U160 | `inspect_camera`: `GetSystemDateAndTime` respondido con 401 no impide seguir (desfase 0) | FR-006 | example | DONE | `onvif::tests::a_401_on_the_time_request_does_not_stop_the_inspection` |
| U161 | `HttpSoapTransport` envía la cabecera `Authorization` recibida y devuelve el `WWW-Authenticate` de un 401 (servidor falso en loopback) | FR-006 | example | DONE | `soap_http::http_transport_sends_the_authorization_header_and_returns_the_www_authenticate_of_a_401`, `soap_http::http_transport_sends_no_authorization_header_when_none_is_given` |
| U162 | `camera_from_address`: `A.B.C.D` → puerto 80 y URL sin puerto; `A.B.C.D:8080` → URL con `:8080`; espacios alrededor se ignoran | FR-020 | example | DONE | `discovery::tests::an_address_becomes_a_camera_with_default_or_explicit_port_and_trimmed_spaces` |
| U163 | `camera_from_address` rechaza texto inválido (vacío, letras, octeto > 255, puerto 0, puerto > 65535, puerto no numérico) con un error de entrada inválida | FR-020 | example | DONE | `discovery::tests::text_that_is_not_an_ipv4_with_an_optional_valid_port_is_invalid` |
| U164 | `camera_from_address` rechaza IP pública y loopback con un error "fuera de la red local" (ambos lados del borde: `192.168.1.1` sí, `8.8.8.8` no) | FR-020, FR-002 | example | DONE | `discovery::tests::public_loopback_and_unspecified_addresses_are_outside_the_lan` |
| U165 | Una IP ya guardada se marca como ya agregada | FR-020, US1.4 | example | DONE | `discovery::tests::an_address_already_saved_is_marked_by_id_or_by_host` |
| U166 | Los errores de la entrada por IP tienen mensaje en español con acción sugerida, y el aviso de "no se encontraron cámaras" menciona agregar por IP | FR-016, FR-020 | example | DONE | `messages::tests::address_errors_have_spanish_messages_with_a_suggested_action, messages::tests::the_no_cameras_message_mentions_adding_by_ip` |
| U167 | Pantalla de búsqueda: enviar una IP válida entrega la cámara a la pantalla de credenciales (igual que "Agregar"); una inválida muestra el mensaje y no entrega nada *(estado de pantalla)* | US1.5, US1.6 | example | DONE | `screens::search::tests::a_valid_address_is_picked_like_the_add_button_and_clears_the_message, an_invalid_or_public_address_shows_its_message_and_picks_nothing, an_address_already_saved_says_so_and_picks_nothing` |
| U168 | `probe_rtsp_paths`: la primera fila cuya principal abre gana; reducida que abre → `grid` reducida | FR-021 | example | DONE | `probe::tests::the_first_row_whose_main_path_opens_wins_and_a_reduced_path_that_opens_is_the_grid` |
| U169 | `probe_rtsp_paths`: principal abre pero reducida no → `grid` = `full` = principal | FR-021 | example | DONE | `probe::tests::a_main_path_that_opens_with_a_reduced_one_that_does_not_uses_the_main_for_both` |
| U170 | `probe_rtsp_paths`: ruta inexistente pasa a la siguiente fila, en el orden del contrato | FR-021 | example | DONE | `probe::tests::a_missing_path_moves_on_to_the_next_row_in_contract_order`, `an_unreachable_later_path_just_moves_on_to_the_next_row` |
| U171 | `probe_rtsp_paths`: `CredentialsRejected` detiene todo con exactamente esa apertura | FR-021, FR-005 | example | DONE | `probe::tests::rejected_credentials_stop_everything_after_exactly_that_open`, `rejected_credentials_on_a_later_row_also_stop_the_probe` |
| U172 | `probe_rtsp_paths`: `UnsupportedCodec` → `NoCompatibleStream`; `Unreachable` en la primera → `Unreachable` sin más aperturas | FR-021 | example | DONE | `probe::tests::an_unsupported_codec_stops_with_no_compatible_stream`, `an_unreachable_first_path_stops_with_unreachable_and_no_more_opens` |
| U173 | `probe_rtsp_paths`: ninguna sirve → `NoCompatibleStream` con 6 aperturas (≤ 12) | FR-021 | example | DONE | `probe::tests::when_no_row_serves_the_result_is_no_compatible_stream_after_six_opens` |
| U174 | El plan B se activa con ONVIF `Unreachable`/`ProtocolError` y no con `CredentialsRejected`/`NoCompatibleStream` (en `add_camera` y `update_credentials`) | FR-021 | example | DONE | `store::tests::add_camera_falls_back_to_known_rtsp_paths_when_onvif_is_unreachable_or_not_soap`, `add_camera_does_not_probe_rtsp_when_onvif_rejects_the_credentials`, `update_credentials_also_falls_back_to_rtsp_and_keeps_the_saved_streams`; `us1_discovery::a_camera_with_onvif_but_no_compatible_stream_never_triggers_the_rtsp_plan_b` |
| U175 | Las URIs del plan B usan el host de `service_url` y el puerto 554 aunque el usuario haya escrito otro puerto | FR-021 | example | DONE | `probe::tests::the_uris_use_the_service_host_and_port_554_whatever_port_the_user_typed` |
| U176 | El adaptador RTSP distingue "ruta no existe" (404) de `Unreachable` | FR-021 | example | DONE | `rtsp_decode::the_rtsp_source_reports_a_missing_path_as_not_found`, `the_rtsp_source_keeps_other_server_errors_as_unreachable` |
| U177 | `interpret_response`: un estado fuera de 2xx (salvo 401) es `ProtocolError`, en ambos bordes (299 ok, 300 error) | FR-021 | example | DONE | `onvif::tests::a_non_success_status_other_than_401_is_a_protocol_error` |
| U178 | `parse_device_info` sin `GetDeviceInformationResponse` (p. ej. una pagina web) es `ProtocolError` | FR-021, FR-006 | example | DONE | `onvif::tests::device_info_without_its_response_element_is_a_protocol_error` |
| U179 | El icono de ventana es una imagen RGBA de 64 px con esquina transparente y centro opaco | FR-016 (identidad de la app; sin criterio propio) | example | DONE | `icon::tests::window_icon_is_a_square_rgba_image`, `icon::tests::window_icon_has_transparent_corner_and_opaque_center` |

## Invariants and edge cases still to place

- Ninguno pendiente: todos los casos límite tienen fila arriba.

## Out of scope

- Ejecución real de DPAPI (`CryptProtectData`): solo existe en Windows; se valida con el quickstart (escenario 6).
- Render de egui, tamaño de ventana real y pantalla completa: sin arnés de UI en egui 0.28; quickstart escenario 8.
- SC-001 (agregar la primera cámara en < 3 min) y SC-004 (fluidez con 8 cámaras): se miden a mano en el quickstart.
- SC-008 (instalación en Windows 7/8/10) y FR-017: spike T001 y quickstart, no un test automático.
- Grabación, reproducción, audio, PTZ, H.265 y MJPEG: fuera de v1 (spec, Assumptions; research R5).
- Property-based: no hay librería en el perfil; las invariantes se prueban con ejemplos en ambos bordes.

## Verification commands

Copiados de `.specify/memory/tdd-profile.md`:

- Single test: `docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" 2>&1); rc=$?; echo "$out" | grep -q "^test {name} \.\.\. " || { echo "TDD: ningun test coincide con {name}"; exit 3; }; echo "$out"; exit $rc'`
- Full suite: `docker compose run --rm dev cargo test --locked --workspace`
- Acceptance: `docker compose run --rm dev cargo test --locked -p nvr-tests --test acceptance`
- Mutation: `docker compose run --rm dev cargo mutants -p nvr-domain --file {files} --output /tmp`
- Lint: `docker compose run --rm lint`
- Coverage: ninguno (no instalado)
