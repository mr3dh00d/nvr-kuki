---

description: "Lista de tareas de la feature 001: descubrimiento de cámaras y vista en vivo"
---

# Tasks: Descubrimiento de cámaras y vista en vivo

**Input**: documentos de diseño en `specs/001-camaras-descubrimiento-vista-vivo/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: OBLIGATORIOS. La constitución (principio V) exige TDD: cada test se escribe antes de su implementación
y se ve fallar (rojo) por la razón correcta antes de escribir código de producción. La falla se registra en
`specs/001-camaras-descubrimiento-vista-vivo/tdd/cycle-log.md`. Todos los comandos corren con
`docker compose run --rm dev …` (constitución VI).

**Organization**: tareas agrupadas por historia de usuario. Rutas según `plan.md` (workspace de tres crates más
el crate de pruebas `tests/`).

## Format: `[ID] [P?] [Story] Descripción`

- **[P]**: se puede hacer en paralelo (archivos distintos, sin dependencias pendientes)
- **[Story]**: historia de usuario a la que pertenece (US1, US2, US3, US4)

## Path Conventions

- Dominio puro: `crates/nvr-domain/src/`
- Adaptadores: `crates/nvr-infra/src/`
- UI y `main`: `crates/nvr-app/src/`
- Pruebas transversales: `tests/` es un crate del workspace (`nvr-tests`) con `acceptance/`, `integration/` y `fixtures/`
- Pruebas unitarias del dominio: módulo `#[cfg(test)]` dentro de cada archivo de `crates/nvr-domain/src/`

---

## Phase 1: Setup (infraestructura compartida)

**Purpose**: entorno Docker, toolchain fijado y verificación de compatibilidad con Windows 7 antes de escribir lógica.

- [ ] T001 Spike de compatibilidad bloqueante (research R1, R2, R4, R5, R8; quickstart sección B): crear `Dockerfile` (rust:1.77.2 + mingw-w64 + g++-mingw-w64 + nasm), `compose.yaml` (servicios `dev` y `build`, código montado como volumen, caché de cargo en volumen), `rust-toolchain.toml` (1.77.2, target `x86_64-pc-windows-gnu`) y un crate desechable `spike/` que use eframe+glow, retina+tokio, openh264 estático y DPAPI; fijar las versiones con MSRV ≤ 1.77 que compilen; probar el `.exe` en Windows 7 SP1 (nativo y con `opengl32.dll` de Mesa); registrar versiones elegidas, ruta gráfica que funciona y consumo medido en `specs/001-camaras-descubrimiento-vista-vivo/research.md`. Si falla, aplicar el plan B de R1 y actualizar `plan.md`
- [ ] T002 Crear el workspace en `Cargo.toml` (miembros `crates/nvr-domain`, `crates/nvr-infra`, `crates/nvr-app`, `tests`) con las versiones fijadas en T001, generar y versionar `Cargo.lock`, y borrar `spike/`
- [x] T003 [P] Crear el crate puro `crates/nvr-domain/Cargo.toml` y `crates/nvr-domain/src/lib.rs` (solo `quick-xml`, `sha1`, `base64`, `serde`/`serde_json`; sin egui, tokio ni red)
- [x] T004 [P] Crear el crate `crates/nvr-infra/Cargo.toml` y `crates/nvr-infra/src/lib.rs` (depende de `nvr-domain`, `ureq`, `retina`, `tokio`, `openh264`, `windows-sys` con `cfg(windows)`, `log`)
- [x] T005 [P] Crear el crate `crates/nvr-app/Cargo.toml` y `crates/nvr-app/src/main.rs` (binario `nvr-kuki`, `eframe` glow, ventana vacía con título en español)
- [x] T006 [P] Crear el crate de pruebas `tests/Cargo.toml` (`nvr-tests`, con `[[test]]` para `acceptance` e `integration`) y las carpetas `tests/acceptance/`, `tests/integration/`, `tests/fixtures/`
- [x] T007 [P] Configurar `rustfmt.toml` y `clippy` (`-D warnings`) y un servicio o alias de lint en `compose.yaml`
- [x] T008 Instalar `cargo-mutants` en la imagen del `Dockerfile` (versión compatible con 1.77 o toolchain aparte solo para la herramienta, research R8) y verificar `docker compose run --rm dev cargo test --locked --workspace` en verde con cero tests
- [x] T009 Ejecutar `/speckit-tdd-setup` para registrar en `.specify/memory/tdd-profile.md` los comandos verificados (test único, suite, mutación) con `docker compose run --rm dev …`

**Checkpoint**: Docker compila y testea el workspace vacío; el `.exe` del spike arrancó en Windows 7.

---

## Phase 2: Foundational (prerrequisitos bloqueantes)

**Purpose**: tipos y puertos del dominio que usan todas las historias.

**⚠️ CRITICAL**: ninguna historia empieza antes de terminar esta fase.

- [X] T010 Test unitario (rojo) de que `Password` muestra `***` en `Debug` y `Display` y de que `Credentials` no expone la contraseña al formatearse, en `crates/nvr-domain/src/camera.rs` (data-model.md `Credentials.password`; FR-008) [U1] [U2] [U3]
- [X] T011 Implementar `Password` y `Credentials` en `crates/nvr-domain/src/camera.rs` (data-model.md `Credentials.username`, `Credentials.password`) [U1] [U2] [U3] [U4] [U5]
- [X] T012 [P] Test unitario (rojo) + implementación del newtype `DeviceId` y de `RtspUri` en `crates/nvr-domain/src/camera.rs`, incluido que `RtspUri` rechaza usuario/contraseña incrustados (contracts/config-file.md; data-model.md `DiscoveredCamera.device_id`, `StreamSelection.grid_uri`, `StreamSelection.full_uri`) [U6] [U7]
- [X] T013 [P] Test unitario (rojo) + implementación de `is_lan_address(Ipv4Addr)` para `10/8`, `172.16/12`, `192.168/16`, `169.254/16` en `crates/nvr-domain/src/discovery.rs` (contracts/onvif-usage.md §1; FR-002) [U11] [U12] [U13] [U14]
- [x] T014 Definir los traits de `contracts/domain-ports.md` (`DiscoveryTransport`, `SoapTransport`, `VideoSource`, `VideoStream`, `FrameDecoder`, `SecretProtector`, `ConfigStorage`, `Clock`, `Rng`) y sus tipos de error en `crates/nvr-domain/src/ports.rs`
- [x] T015 [P] Crear los dobles en memoria de los puertos (red, reloj, rng determinista, protector reversible, almacenamiento en memoria) en `tests/acceptance/doubles.rs`
- [X] T016 [P] Crear el mapeo de errores de dominio a mensajes en español sin jerga (`CredentialsRejected`, `Unreachable`, `ProtocolError`, `NoCompatibleStream`, red caída) con su test unitario primero, en `crates/nvr-domain/src/messages.rs` (contracts/onvif-usage.md §2; FR-016) [U85]

**Checkpoint**: tipos base, puertos y dobles listos; las historias pueden empezar.

---

## Phase 3: User Story 1 - Encontrar las cámaras de la casa (Priority: P1) 🎯 MVP

**Goal**: con un botón, buscar cámaras ONVIF en la LAN y listarlas sin duplicados, con progreso y cancelación.

**Independent Test**: con el transporte de descubrimiento simulado (o cámaras reales), `discover_cameras` y la
pantalla de búsqueda listan cada cámara una sola vez; sin cámaras se ve el aviso con "Reintentar".

### Tests for User Story 1 ⚠️ (escribir primero y ver en rojo)

- [X] T017 [P] [US1] Test de aceptación 1.1: tres cámaras responden (una de ellas por dos interfaces) y `discover_cameras` devuelve tres, una vez cada una, en `tests/acceptance/us1_discovery.rs` [A1]
- [X] T018 [P] [US1] Test de aceptación 1.2: sin respuestas, el resultado es "sin cámaras" y el mensaje en español sugiere revisar encendido y red, en `tests/acceptance/us1_discovery.rs` [A2]
- [X] T019 [P] [US1] Test de aceptación 1.3: la búsqueda informa progreso y se puede cancelar con un token, terminando sin resultados parciales colgados, en `tests/acceptance/us1_discovery.rs` [A3] [A4]
- [X] T020 [P] [US1] Test de aceptación 1.4: una cámara ya guardada aparece con `already_saved = true` y no se duplica, en `tests/acceptance/us1_discovery.rs` [A5]
- [X] T021 [P] [US1] Test de aceptación de casos límite: respuestas con IP o `XAddrs` fuera de la LAN se descartan (FR-002), XML mal formado no aborta la búsqueda, red caída da mensaje en vez de espera muda, en `tests/acceptance/us1_discovery.rs` [A30] [A22]
- [X] T083 [P] [US1] Test de aceptación EC-2: dos cámaras con el mismo nombre y distinto `device_id` aparecen ambas, distinguibles por IP, en `tests/acceptance/us1_discovery.rs` [A21]
- [X] T084 [P] [US1] Test de aceptación EC-8 (estado de pantalla): cerrar la app con una búsqueda en curso la cancela y el hilo de búsqueda termina, en `crates/nvr-app/src/screens/search.rs` [A27]
- [X] T022 [P] [US1] Test de integración: `UdpDiscoveryTransport` contra un respondedor WS-Discovery falso sobre loopback, en `tests/integration/discovery_udp.rs` [U91]

### Implementation for User Story 1

- [x] T023 [P] [US1] Fixtures de `ProbeMatches` (válido, con nombre en scopes, sin nombre, mal formado, IP pública) en `tests/fixtures/onvif/probe_matches_*.xml`
- [X] T024 [US1] Test unitario + construcción del mensaje `Probe` (`dn:NetworkVideoTransmitter`, `MessageID` UUID desde `Rng`) en `crates/nvr-domain/src/discovery.rs` (contracts/onvif-usage.md §1) [U15] [U16]
- [X] T025 [US1] Test unitario + parseo de `ProbeMatches` a `DiscoveredCamera` en `crates/nvr-domain/src/discovery.rs` (data-model.md `DiscoveredCamera.device_id`, `DiscoveredCamera.display_name`, `DiscoveredCamera.address`) [U17] [U18] [U19] [U20]
- [X] T026 [US1] Test unitario + filtro LAN y deduplicación por `device_id` en `crates/nvr-domain/src/discovery.rs` (data-model.md `DiscoveredCamera.device_id`, `DiscoveredCamera.address`; FR-002, FR-003) [U21] [U22] [U23] [U24] [U25]
- [X] T027 [US1] Implementar el caso de uso `discover_cameras(transport, saved, progress, cancel)` con 3 intentos por interfaz y ventana de 5 s, marcando `already_saved`, en `crates/nvr-domain/src/discovery.rs` (data-model.md `DiscoveredCamera.already_saved`) [U26] [U27] [U28] [U29] [U30] [U31] [U32]
- [x] T028 [P] [US1] Implementar `UdpDiscoveryTransport` (multicast `239.255.255.250:3702` por cada interfaz IPv4 privada, `local_interfaces`) en `crates/nvr-infra/src/udp.rs` [U91] [U116]
- [x] T029 [US1] Pantalla de búsqueda: botón "Buscar cámaras", progreso, "Cancelar", lista con nombre e IP (las de nombre repetido se distinguen por IP), estado vacío con "Reintentar"; la búsqueda corre en un hilo aparte para no congelar la UI (FR-018), en `crates/nvr-app/src/screens/search.rs`
- [X] T030 [US1] Estructura de la app y navegación entre pantallas, con cancelación limpia de la búsqueda al cerrar, en `crates/nvr-app/src/app.rs` [A27]

- [X] T089 [US1] Confirmar en verde el test de aceptación de US1.1 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A1]
- [X] T090 [US1] Confirmar en verde el test de aceptación de US1.2 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A2]
- [X] T091 [US1] Confirmar en verde el test de aceptación de US1.3 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A3]
- [X] T092 [US1] Confirmar en verde el test de aceptación de US1.3 (cancelar) con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A4]
- [X] T093 [US1] Confirmar en verde el test de aceptación de US1.4 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A5]

**Checkpoint**: la búsqueda funciona sola y se puede probar con el respondedor falso o con cámaras reales.

---

## Phase 4: User Story 2 - Ingresar usuario y contraseña de cada cámara (Priority: P1)

**Goal**: pedir y validar credenciales contra la cámara, guardarla con la contraseña cifrada y permitir renombrar,
cambiar credenciales y eliminar.

**Independent Test**: con `SoapTransport` simulado, credenciales correctas guardan la cámara; incorrectas muestran
el aviso y no guardan; tras recargar el almacén la cámara sigue y no hay contraseñas en claro.

### Tests for User Story 2 ⚠️ (escribir primero y ver en rojo)

- [X] T031 [P] [US2] Test de aceptación 2.1: `add_camera` con credenciales correctas guarda la cámara con `grid_uri`/`full_uri` y códec, en `tests/acceptance/us2_credentials.rs` [A6]
- [X] T032 [P] [US2] Test de aceptación 2.2: HTTP 401 / `ter:NotAuthorized` da "Usuario o contraseña incorrectos", no guarda y permite reintentar con la misma `DiscoveredCamera`, en `tests/acceptance/us2_credentials.rs` [A7]
- [X] T033 [P] [US2] Test de aceptación 2.3: guardar, crear un almacén nuevo con `load_store` sobre el mismo almacenamiento y verificar que la cámara está y no pide credenciales, en `tests/acceptance/us2_credentials.rs` [A8]
- [X] T034 [P] [US2] Test de aceptación 2.4: `update_credentials` valida y reemplaza la contraseña anterior, en `tests/acceptance/us2_credentials.rs` [A9]
- [X] T035 [P] [US2] Test de aceptación 2.5: `remove_camera` borra la cámara y su contraseña protegida del archivo, en `tests/acceptance/us2_credentials.rs` [A10]
- [X] T036 [P] [US2] Test de aceptación de seguridad: el JSON escrito y los logs capturados no contienen la contraseña en claro, y nunca se llama a la cámara con credenciales que el usuario no ingresó (SC-007, FR-005, FR-008), en `tests/acceptance/us2_credentials.rs` [A28] [A29]
- [X] T037 [P] [US2] Test de aceptación de casos límite: contraseña con acentos y caracteres especiales funciona; cámara que cambió de IP se actualiza por `device_id` sin duplicarse; límite de 16 cámaras; renombrar con nombre inválido se rechaza, en `tests/acceptance/us2_credentials.rs` [A25] [A20]
- [X] T085 [P] [US2] Test de aceptación FR-009: `rename_camera` con nombre válido queda persistido en el archivo, en `tests/acceptance/us2_credentials.rs` [A31]
- [X] T086 [P] [US2] Test de aceptación EC-4: agregar un dispositivo sin perfiles H.264 se rechaza con "no ofrece video en formato compatible", en `tests/acceptance/us2_credentials.rs` [A23]
- [X] T087 [P] [US2] Test de aceptación US2.6 (estado de pantalla): el campo de contraseña empieza oculto y se alterna con "Mostrar", en `crates/nvr-app/src/screens/credentials.rs` [A11]
- [X] T038 [P] [US2] Test de integración: `HttpSoapTransport` contra un servidor SOAP falso en loopback (401, tiempo agotado, respuesta válida), en `tests/integration/soap_http.rs` [U92] [U93]
- [X] T039 [P] [US2] Test de integración: `FsConfigStorage` escribe de forma atómica y pone en cuarentena el archivo dañado como `cameras.json.bak-AAAAMMDD-HHMMSS`, en `tests/integration/fs_storage.rs` [U94] [U95]

### Implementation for User Story 2

- [x] T040 [P] [US2] Fixtures SOAP (`GetSystemDateAndTime`, `GetDeviceInformation`, `GetProfiles` con H.264 y H.265, `GetStreamUri`, fault `NotAuthorized`) en `tests/fixtures/onvif/*.xml`
- [X] T041 [US2] Test unitario + `UsernameToken` con `PasswordDigest = Base64(SHA1(Nonce + Created + Password))` y desfase de reloj, con vector conocido, en `crates/nvr-domain/src/onvif.rs` (contracts/onvif-usage.md §2; data-model.md `Credentials.password`) [U33] [U34] [U35] [U36]
- [X] T042 [US2] Test unitario + construcción de sobres SOAP y parseo de las cuatro respuestas y de los faults a errores de dominio en `crates/nvr-domain/src/onvif.rs` (contracts/onvif-usage.md §2) [U37] [U38] [U39] [U40] [U41]
- [X] T043 [US2] Test unitario + selección de perfiles (`grid` = H.264 de menor resolución, `full` = mayor; sin H.264 → `NoCompatibleStream`) en `crates/nvr-domain/src/onvif.rs` (data-model.md `StreamSelection.grid_uri`, `StreamSelection.full_uri`, `StreamSelection.codec`) [U42] [U43] [U44] [U45] [U46] [U47]
- [X] T044 [US2] Test unitario + `SavedCamera` con validación de nombre en `crates/nvr-domain/src/camera.rs` (data-model.md `SavedCamera.device_id`, `SavedCamera.name`, `SavedCamera.service_url`, `SavedCamera.credentials`, `SavedCamera.streams`) [U8] [U9] [U10]
- [X] T045 [US2] Test unitario + serialización del almacén según contracts/config-file.md (`version`, `password_protected`, campos desconocidos conservados, `device_id` duplicado gana el primero, versión mayor no se sobrescribe) en `crates/nvr-domain/src/store.rs` (data-model.md `SavedCamera.device_id`, `Credentials.password`) [U48] [U49] [U50] [U51] [U52]
- [X] T046 [US2] Implementar `load_store(storage, protector)` con archivo dañado (cuarentena, lista vacía, aviso) y contraseña que no se puede descifrar (cámara en `AuthFailed`) en `crates/nvr-domain/src/store.rs` [U53] [U54] [U55] [U56] [U57]
- [X] T047 [US2] Implementar los casos de uso `add_camera`, `update_credentials`, `rename_camera`, `remove_camera` con guardado atómico en cada cambio y límite de 16, en `crates/nvr-domain/src/store.rs` (data-model.md `SavedCamera.name`, `Credentials.username`) [U58] [U59] [U60] [U61] [U62]
- [x] T108 [US2] Test unitario + descubrir la URL del servicio Media con `GetCapabilities` y usarla en `GetProfiles`/`GetStreamUri`, con respaldo a la URL Device, en `crates/nvr-domain/src/onvif.rs` y `crates/nvr-domain/src/store.rs` (contracts/onvif-usage.md §2) [U114] [U115] [U117]
- [X] T048 [P] [US2] Implementar `HttpSoapTransport` con `ureq` (sin TLS, tiempo máximo 5 s) en `crates/nvr-infra/src/http.rs` [U92] [U93]
- [X] T049 [P] [US2] Implementar `FsConfigStorage` en `%APPDATA%\nvr-kuki\cameras.json` (`.tmp` + `rename`, cuarentena) en `crates/nvr-infra/src/fs.rs` [U94] [U95]
- [x] T050 [P] [US2] Implementar `DpapiProtector` (`CryptProtectData`/`CryptUnprotectData`, solo `cfg(windows)`) en `crates/nvr-infra/src/dpapi.rs`
- [X] T051 [P] [US2] Implementar el registro a archivo con rotación (1 MB × 3) en `%APPDATA%\nvr-kuki\logs` y quitar credenciales de URLs antes de registrar, con test unitario primero, en `crates/nvr-infra/src/logging.rs` (research R7b) [U98] [U99]
- [X] T052 [US2] Pantalla de credenciales: usuario, contraseña oculta con botón "Mostrar", validación en hilo aparte, mensaje de error y reintento sin volver a buscar; y acciones de renombrar, cambiar contraseña y eliminar, en `crates/nvr-app/src/screens/credentials.rs` [U89] [U90]

- [X] T094 [US2] Confirmar en verde el test de aceptación de US2.1 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A6]
- [X] T095 [US2] Confirmar en verde el test de aceptación de US2.2 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A7]
- [X] T096 [US2] Confirmar en verde el test de aceptación de US2.3 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A8]
- [X] T097 [US2] Confirmar en verde el test de aceptación de US2.4 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A9]
- [X] T098 [US2] Confirmar en verde el test de aceptación de US2.5 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A10]
- [X] T099 [US2] Confirmar en verde el test de aceptación de US2.6 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A11]

**Checkpoint**: se puede agregar y administrar cámaras; persisten entre sesiones con la contraseña cifrada.

---

## Phase 5: User Story 3 - Ver todas las cámaras en vivo en una cuadrícula (Priority: P1)

**Goal**: mostrar el video de todas las cámaras guardadas en una cuadrícula adaptable, con estado por cámara,
reconexión automática y ampliación.

**Independent Test**: con `VideoSource` y `FrameDecoder` simulados y reloj controlado, cada sesión pasa por
Conectando → Con señal → Sin señal → Conectando; el fallo de una no afecta a las otras; `grid_for` respeta 16:9.

### Tests for User Story 3 ⚠️ (escribir primero y ver en rojo)

- [X] T053 [P] [US3] Test de aceptación 3.1: cuatro cámaras guardadas producen cuatro sesiones `Live` con cuadros entregados al buzón, en `tests/acceptance/us3_live_view.rs` [A12]
- [X] T054 [P] [US3] Test de aceptación 3.2: una fuente deja de entregar datos 10 s → `NoSignal`, y las otras tres siguen entregando cuadros, en `tests/acceptance/us3_live_view.rs` [A13]
- [X] T055 [P] [US3] Test de aceptación 3.3: la cámara vuelve y la sesión reconecta sola en menos de 30 s de reloj simulado (SC-005), en `tests/acceptance/us3_live_view.rs` [A14]
- [X] T056 [P] [US3] Test de aceptación 3.4: `grid_for` con 1, 2, 4, 5, 8, 9 y 16 cámaras y varios tamaños de ventana maximiza el área y mantiene 16:9, en `tests/acceptance/us3_live_view.rs` [A15]
- [X] T057 [P] [US3] Test de aceptación 3.5: sin cámaras guardadas, la pantalla inicial es la de bienvenida, en `tests/acceptance/us3_live_view.rs` [A16]
- [X] T058 [P] [US3] Test de aceptación 3.6: ampliar una cámara con señal cambia a `full_uri` y volver restaura `grid_uri`, en `tests/acceptance/us3_live_view.rs` [A17]
- [X] T059 [P] [US3] Test de aceptación de estados terminales: códec no H.264 → `Unsupported`; 401 → `AuthFailed` sin reintentos automáticos, en `tests/acceptance/us3_live_view.rs` [U72] [U73]
- [X] T060 [P] [US3] Test de integración: `RetinaVideoSource` contra un servidor RTSP falso en loopback que sirve el clip H.264 de prueba, y `OpenH264Decoder` produce cuadros RGBA, en `tests/integration/rtsp_decode.rs` [U96] [U97]

### Implementation for User Story 3

- [x] T061 [P] [US3] Generar una vez y versionar el clip H.264 corto de prueba en `tests/fixtures/video/clip_640x360.h264`
- [X] T062 [US3] Test unitario + máquina de estados `CameraStatus` (transiciones de data-model.md) en `crates/nvr-domain/src/session.rs` [U64] [U65] [U66] [U67]
- [X] T063 [US3] Test unitario + espera exponencial con tope (1, 2, 4 … 15 s) y jitter desde `Rng` en `crates/nvr-domain/src/session.rs` [U68] [U69] [U70] [U71]
- [X] T064 [US3] Implementar `CameraSession::run(source, decoder, clock, rng, sink)` con tiempo de espera de 10 s sin datos y selección de stream grid/full, en `crates/nvr-domain/src/session.rs` (data-model.md `StreamSelection.grid_uri`, `StreamSelection.full_uri`, `StreamSelection.codec`) [U72] [U73] [U74] [U75]
- [X] T065 [US3] Implementar `grid_for(count, w, h, aspect)` en `crates/nvr-domain/src/layout.rs` [U78] [U79] [U80] [U81] [U82] [U83] [U84]
- [X] T066 [P] [US3] Implementar `RetinaVideoSource`/`VideoStream` con `retina` sobre `tokio` de 2 hilos, TCP interleaved y credenciales por autenticación RTSP, en `crates/nvr-infra/src/rtsp.rs` [U96]
- [X] T067 [P] [US3] Implementar `OpenH264Decoder` con conversión YUV→RGBA en el hilo de decodificación en `crates/nvr-infra/src/h264.rs` [U97]
- [X] T068 [P] [US3] Test unitario + buzón de último cuadro (descarta el anterior si no se consumió) en `crates/nvr-app/src/frames.rs` (research R6) [U86] [U87] [U88]
- [x] T069 [US3] Pantalla de cuadrícula: un hilo por sesión, textura solo con cuadro nuevo, nombre y estado por recuadro ("Conectando…", "Sin señal", "Formato no compatible", "Revisar contraseña"), clic para ampliar y volver, en `crates/nvr-app/src/screens/grid.rs`
- [x] T070 [US3] Pantalla de bienvenida que guía a "Buscar cámaras" en `crates/nvr-app/src/screens/welcome.rs`

- [X] T100 [US3] Confirmar en verde el test de aceptación de US3.1 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A12]
- [X] T101 [US3] Confirmar en verde el test de aceptación de US3.2 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A13]
- [X] T102 [US3] Confirmar en verde el test de aceptación de US3.3 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A14]
- [X] T103 [US3] Confirmar en verde el test de aceptación de US3.4 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A15]
- [X] T104 [US3] Confirmar en verde el test de aceptación de US3.5 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A16]
- [X] T105 [US3] Confirmar en verde el test de aceptación de US3.6 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A17]

**Checkpoint**: las tres historias P1 funcionan; el producto ya cumple su propósito.

---

## Phase 6: User Story 4 - Usar la aplicación sin conocimientos técnicos (Priority: P2)

**Goal**: abrir directo en la vista en vivo si hay cámaras y mostrar todos los mensajes en español claro.

**Independent Test**: con un almacén que tiene cámaras, el arranque decide la vista en vivo; todos los mensajes de
error del dominio pasan la revisión de texto (español, sin códigos ni contraseñas).

### Tests for User Story 4 ⚠️ (escribir primero y ver en rojo)

- [X] T071 [P] [US4] Test de aceptación 4.1: `initial_screen(load_store(...))` devuelve la vista en vivo si hay cámaras y la bienvenida si no, en `tests/acceptance/us4_non_technical.rs` [A18]
- [X] T072 [P] [US4] Test de aceptación 4.2 / SC-006: recorre todas las variantes de error y verifica que el mensaje está en español, indica qué hacer y no contiene códigos HTTP, nombres de excepciones, XML ni la contraseña, en `tests/acceptance/us4_non_technical.rs` [A19]
- [X] T073 [P] [US4] Test de aceptación de caso límite: archivo de configuración dañado → arranca igual, lista vacía, aviso en español y copia `.bak`, en `tests/acceptance/us4_non_technical.rs` [A26]

### Implementation for User Story 4

- [X] T074 [US4] Implementar `initial_screen` en `crates/nvr-domain/src/store.rs` y usarlo en el arranque de `crates/nvr-app/src/app.rs` (FR-015) [U63] [A18] [A16]
- [X] T075 [US4] Completar en `crates/nvr-domain/src/messages.rs` los textos que falten según T072 y mostrar el aviso de archivo dañado en `crates/nvr-app/src/app.rs` [U85] [A19] [A26]

- [X] T106 [US4] Confirmar en verde el test de aceptación de US4.1 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A18]
- [X] T107 [US4] Confirmar en verde el test de aceptación de US4.2 con la suite completa antes de cerrar la historia, en `tests/acceptance/` [A19]

**Checkpoint**: todas las historias funcionan de forma independiente.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: rendimiento, mutación, empaquetado y validación en Windows.

- [x] T088 Test de aceptación EC-5/FR-018: con decodificación por encima del presupuesto la sesión baja el fps e informa la reducción, en `tests/acceptance/us3_live_view.rs` [A24]
- [x] T076 Test unitario + degradación de carga: si el tiempo medio de decodificación supera el presupuesto, bajar el fps objetivo e informar en la UI (FR-018, research R6) en `crates/nvr-domain/src/session.rs` y `crates/nvr-app/src/screens/grid.rs` [U76] [U77]
- [x] T109 Test unitario + aplicar el fps objetivo: descartar antes de la conversión YUV→RGBA y del sink los cuadros que llegan antes del intervalo 1/fps, en `crates/nvr-domain/src/session.rs` y `crates/nvr-infra/src/h264.rs` [U126]
- [x] T077 [P] Verificar que no hay tráfico a internet ni telemetría: revisión de dependencias y test de que los transportes solo aceptan destinos LAN (FR-019) en `tests/acceptance/privacy.rs` [A32]
- [x] T078 Ejecutar `docker compose run --rm dev cargo mutants -p nvr-domain` y agregar tests hasta alcanzar ≥ 80 % (constitución V)
- [x] T079 [P] Servicio `build` de `compose.yaml` que genera `target/x86_64-pc-windows-gnu/release/nvr-kuki.exe` en release con LTO, y medir el tamaño (objetivo ≲ 15 MB) y registrarlo en `specs/001-camaras-descubrimiento-vista-vivo/research.md`
- [ ] T080 [P] Acceso directo "Modo compatible" con `opengl32.dll` de Mesa y paquete de distribución, según el resultado de T001, en `dist/`
- [x] T081 Ejecutar `/speckit-tdd-verify` y resolver sus tareas de remediación
- [ ] T082 Validar en Windows 7 SP1, 8 y 10 con cámaras reales los escenarios 1–10 de `specs/001-camaras-descubrimiento-vista-vivo/quickstart.md` y registrar CPU/RAM con 8 cámaras (SC-001 a SC-008)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 es bloqueante para todo: si Windows 7 no funciona con este stack, el plan cambia.
- **Foundational (Phase 2)**: depende de Setup; bloquea todas las historias.
- **US1 (Phase 3)**: depende de Foundational.
- **US2 (Phase 4)**: depende de Foundational y usa `DiscoveredCamera` de US1 (T025). Sus tests de aceptación construyen la `DiscoveredCamera` a mano, así que se pueden escribir en paralelo con US1.
- **US3 (Phase 5)**: depende de Foundational y de `SavedCamera`/`load_store` (T044–T046). Los tests usan un almacén en memoria precargado, así que no necesita la UI de US1/US2.
- **US4 (Phase 6)**: depende de `load_store` (US2) y de las pantallas de bienvenida y cuadrícula (US3).
- **Polish (Phase 7)**: después de las historias deseadas.

### Within Each User Story

- Cada test se escribe y se ve fallar por la razón correcta antes de su implementación; la falla se registra en `tdd/cycle-log.md`.
- Las tareas "Test unitario + implementación" son un ciclo rojo-verde-refactor cada una: primero el test en rojo, luego el código mínimo.
- Dominio antes que infraestructura; infraestructura antes que UI.
- Nunca se hace commit en rojo.

### Parallel Opportunities

- Setup: T003–T007 en paralelo tras T002.
- Foundational: T012, T013, T015 y T016 en paralelo tras T011.
- En cada historia, todos los tests de aceptación e integración marcados [P] se escriben en paralelo (mismo archivo de aceptación: coordinar o hacerlos en secuencia si hay un solo agente).
- Adaptadores de infraestructura (T028, T048–T051, T066, T067) en paralelo entre sí: archivos distintos, solo dependen de `ports.rs`.

---

## Parallel Example: User Story 2

```bash
# Tests de integración (archivos distintos):
Task: "Test de integración HttpSoapTransport en tests/integration/soap_http.rs"
Task: "Test de integración FsConfigStorage en tests/integration/fs_storage.rs"

# Adaptadores, una vez definidos los puertos:
Task: "HttpSoapTransport en crates/nvr-infra/src/http.rs"
Task: "FsConfigStorage en crates/nvr-infra/src/fs.rs"
Task: "DpapiProtector en crates/nvr-infra/src/dpapi.rs"
Task: "Logging con redacción en crates/nvr-infra/src/logging.rs"
```

---

## Implementation Strategy

### MVP

El valor mínimo útil exige las tres historias P1 juntas (encontrar → credenciales → ver). El orden recomendado es:

1. Phase 1 completa, con T001 aprobado en Windows 7.
2. Phase 2.
3. US1 → validar la búsqueda con el respondedor falso y una cámara real.
4. US2 → validar agregar/persistir.
5. US3 → **primer entregable al suegro** (MVP).
6. US4 y Polish.

### Incremental Delivery

- Tras US1: demo interna de la búsqueda.
- Tras US3: primer `.exe` para probar en el equipo real.
- Tras US4 y Polish: versión 1 cerrada con quickstart validado.

---

## Notes

- [P] = archivos distintos, sin dependencias pendientes.
- Los mocks son solo dobles de los puertos de `contracts/domain-ports.md`; la lógica del dominio nunca se mockea.
- Ningún test se edita para que pase; si un test está mal, se corrige explícitamente y se explica en el cycle log.
- Commits en Conventional Commits, siempre en verde.

---

## Phase 8: TDD remediation (de `/speckit-tdd-verify`, informe en `tdd/verification.md`, auditado en 74f0394)

**Veredicto FAIL: la funcionalidad no está terminada hasta que se cierren T110-T116** (hallazgos HIGH F1-F7). T117-T120 son MED/LOW. Cada tarea sigue el ciclo rojo-verde: registrar el rojo en `tdd/cycle-log.md` antes del cambio de producción. Mutación de adaptadores y pantallas: `docker compose run --rm dev cargo mutants -p <crate> [--test-workspace=true] --file <archivo> --output /tmp` y no debe quedar `MISSED` en las líneas citadas.

- [X] T110 [F2] Reforzar A27: tras `drop(worker)` el hilo debe haber terminado y el contador de sondeos no debe crecer (esperar con una condición, no con un sleep fijo); debe fallar con el mutante `Drop::drop -> ()`, en `crates/nvr-app/src/screens/search.rs:74,218`. Prueba: `cargo mutants -p nvr-app --file crates/nvr-app/src/screens/search.rs --output /tmp` sin `MISSED` en `:74`
- [X] T111 [F3] [F10] Hacer comprobable que la contraseña se oculta en pantalla: un único método puro (p. ej. `CredentialsForm::hide_password()`) que usa `form_ui` en `TextEdit::password(...)`, y un test que falle si se quita el `!` en `crates/nvr-app/src/screens/credentials.rs:195`; fusionar los tres tests redundantes A11/U89/U90 (`:292,304,309`) en uno que cubra el valor inicial y la alternancia. Prueba: `cargo mutants -p nvr-app --file crates/nvr-app/src/screens/credentials.rs --output /tmp` sin `MISSED` en `:181,195,207`
- [X] T112 [F4] Reescribir A29 sin `||`: para cada solicitud autenticada, `Username` igual al usuario ingresado y `PasswordDigest` igual a `password_digest(nonce, created, contraseña ingresada)`; usar un usuario distinto de `admin` para que un intento con credenciales por defecto falle el test, en `tests/acceptance/us2_credentials.rs:194-215`. Prueba: `docker compose run --rm dev cargo test --locked -p nvr-tests --test acceptance only_authenticated` y un mutante deliberado que envíe una solicitud extra con `admin`/otra contraseña debe hacerlo fallar
- [X] T113 [F5] Verificar el camino de SPS/PPS fuera de banda: test unitario de `avcc_parameter_sets` con un avcC conocido (1 SPS + 1 PPS; 2 SPS; truncado da `None`) y un caso del servidor RTSP falso cuyo primer cuadro NO trae SPS/PPS en banda y solo vienen en el SDP, en `crates/nvr-infra/src/rtsp.rs:152-166` y `tests/integration/rtsp_decode.rs`. Prueba: `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/rtsp.rs --output /tmp` sin `MISSED` en `avcc_parameter_sets`
- [X] T114 [F6] Probar la enumeración real de interfaces: `UdpDiscoveryTransport::local_interfaces` devuelve exactamente la lista de `new`, y un punto de inyección para `local_lan_interfaces` (p. ej. `local_lan_interfaces_from(enumerador)`) con tests que verifiquen que solo salen direcciones de la LAN y que una lista vacía/privada se refleja; completar la fila U116 de `test-list.md`, en `crates/nvr-infra/src/udp.rs:18,83`. Prueba: `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/udp.rs --output /tmp` sin `MISSED`
- [X] T115 [F7] Reforzar el registro (FR-008): `redact_urls` con una URL seguida de espacio y texto posterior con `@`, y con `/` justo tras la autoridad; rotación exactamente en el borde (`size + len == max` no rota, `+1` rota); `FileLogger` con un archivo temporal que pruebe que `log` escribe la línea redactada (separar `init` de la construcción para no instalar el logger global), en `crates/nvr-infra/src/logging.rs:14,57,96,106,110` y `tests/integration/log_rotation.rs`. Prueba: `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/logging.rs --output /tmp` sin `MISSED`
- [x] T116 [F1] Los 30 comportamientos `TEST_AFTER` del informe: para cada uno registrar en `tdd/cycle-log.md` un rojo retroactivo (revertir la lógica a un marcador o aplicar un mutante, mostrar el test que falla, restaurar y confirmar la suite en verde) bajo el título "Retroactive red", y marcar su fila en `test-list.md` como `DONE (test-after)`. Los de `nvr-domain` ya quedaron cubiertos por la mutación completa (0 `MISSED`); faltan los de adaptadores y pantallas (U93, U96, U107, U87, U90, A18, A19). Todo comportamiento nuevo de T110-T115 debe llevar su rojo antes del código. Prueba: `/speckit-tdd-verify` ya no reporta `TEST_AFTER` sin rojo retroactivo registrado
- [ ] T117 [F9] Prueba de ida y vuelta de DPAPI solo para Windows (`#[cfg(windows)]` en `tests/integration/dpapi.rs`: `protect` luego `unprotect` devuelve el original y el blob no contiene el texto plano), ejecutada en el equipo Windows de T082 y registrada en `research.md`. Prueba: `cargo test -p nvr-tests --test integration dpapi` en Windows
- [x] T118 [F8] Extraer lo que es lógica y no dibujo en las pantallas y probarlo: qué recuadro recibe la bandera de ampliado (`GridScreen::set_zoom`, `grid.rs:245`), la parada de hilos en `Tile::drop` (`:171`) y la geometría de recuadros (`:219-230`) en funciones puras con tests. Prueba: `cargo mutants -p nvr-app --file crates/nvr-app/src/screens/grid.rs --output /tmp` sin `MISSED` fuera de `ui`/`draw`
- [X] T119 [F14] Completar `tdd/test-list.md`: nombres de test en las filas U114, U115, U116, U117 y U126; filas para `the_seventeenth_camera_is_rejected`, `renaming_with_an_invalid_name_is_rejected_and_changes_nothing`, `load_warnings_have_spanish_messages_with_a_suggested_action` y `at_15_fps_every_frame_is_delivered_even_if_it_comes_before_the_interval`; actualizar `planned_at`/`updated_at`. Prueba: cada nombre listado existe (`grep -rn "fn <nombre>" crates tests`)
- [X] T120 [F15] [F11] Constantes compartidas para `JARGON`/`ACTION_VERBS` entre `crates/nvr-domain/src/messages.rs:123-124` y `tests/acceptance/us4_non_technical.rs:73-74`, nombre para el conteo `5 + 12 + 2 + 4` (`:134`), y hacer que `FakeCamera` compare contra un digest fijo conocido además de `password_digest` (`tests/acceptance/doubles.rs:314`). Prueba: `docker compose run --rm dev cargo test --locked --workspace` en verde

---

## Phase 9: TDD remediation (segunda auditoría, `tdd/verification.md`, auditado en 77e9982)

**Veredicto FAIL: la funcionalidad no está terminada hasta que se cierren T121 y T122.** T117 (DPAPI, solo Windows) sigue abierta por diseño y limita el veredicto a `PASS_WITH_GAPS` como máximo. T123-T125 son MED/LOW. Cada tarea sigue el ciclo rojo-verde y registra el rojo en `tdd/cycle-log.md`.

- [x] T121 [N1] Quitar la aserción condicional de `udp::tests::the_real_enumeration_returns_the_private_addresses_of_this_machine` (`crates/nvr-infra/src/udp.rs:129-150`): o afirmar sin `if` que el equipo de pruebas tiene una dirección privada y que `local_lan_interfaces()` la devuelve (fallando con un mensaje claro si no), o eliminar el test de interfaces reales y dejar solo los inyectados. Debe seguir matando `system_addresses -> vec![]`. Prueba: `cargo mutants -p nvr-infra --test-workspace=true --file crates/nvr-infra/src/udp.rs --output /tmp` sin `MISSED`, y el test no contiene `if` sobre el entorno
- [x] T122 [N2] A35, A36 y U127 no tienen rojo registrado (`the_seventeenth_camera_is_rejected` en `tests/acceptance/us2_credentials.rs:281`, `renaming_with_an_invalid_name_is_rejected_and_changes_nothing` en `:302`, `messages::tests::load_warnings_have_spanish_messages_with_a_suggested_action` en `crates/nvr-domain/src/messages.rs:221`): para cada uno registrar en `tdd/cycle-log.md` un rojo retroactivo (mutante mínimo en producción, falla vista, restaurar, suite en verde) y marcar su fila `DONE (test-after)`. Prueba: `/speckit-tdd-verify` ya no reporta `TEST_AFTER` sin rojo
- [x] T123 [N2] [N3] Corregir etiquetas de `tdd/test-list.md`: A37 y U129-U153 caracterizan código existente (cycle-log 152-157), pasar su tipo a `characterization` y estado `DONE (characterization)` o `DONE (test-after)`; actualizar `updated_at` al SHA vigente. Prueba: `grep -c "DONE (test-after)\|DONE (characterization)" tdd/test-list.md` cubre esas filas
- [x] T124 [F8b] Probar la lógica de flujo que quedó en el dibujo: la condición del botón "Agregar" (`crates/nvr-app/src/screens/search.rs:187`, `can_add(camera) && ui.button(..)`) y el valor de retorno de `form_ui` al pulsar "Cancelar" (`credentials.rs:177`), extrayendo la decisión a funciones puras con test. Prueba: `cargo mutants -p nvr-app --file crates/nvr-app/src/screens/search.rs --file crates/nvr-app/src/screens/credentials.rs --output /tmp` sin `MISSED` en `:187` ni en `form_ui -> bool`
- [x] T125 [N4] Sacar `ACTION_VERBS`/`JARGON` de la API pública de `nvr-domain` (`crates/nvr-domain/src/messages.rs:9-26`) a un módulo `#[cfg(any(test, feature = "test-support"))]` o al crate `nvr-tests`, y confirmar que el test de dominio no acepta más verbos que antes sin motivo (`Elimina`). Prueba: `docker compose run --rm dev cargo test --locked --workspace` y `docker compose run --rm lint` en verde

## Phase 10: Autenticación HTTP Digest en ONVIF (hueco encontrado en revisión: muchas cámaras exigen HTTP Digest además de WS-Security)

Contrato: `contracts/onvif-usage.md` §2 y `contracts/domain-ports.md` (`SoapTransport::post` con `authorization`, `HttpResponse.www_authenticate`).

- [x] T126 [U156] Test y luego cálculo de la respuesta HTTP Digest en `crates/nvr-domain/src/onvif.rs` (con `http-auth`, ya en el árbol vía `retina`)
- [x] T127 [U161] Test de integración y luego `SoapTransport::post` con `authorization` y `HttpResponse.www_authenticate` en `crates/nvr-domain/src/ports.rs` y `crates/nvr-infra/src/http.rs`
- [x] T128 [U157] [U158] [U159] [U160] Tests y luego reintento único con Digest en `inspect_camera` (`crates/nvr-domain/src/onvif.rs`)
- [x] T129 [US2] [A38] Test de aceptación con una cámara doble que exige HTTP Digest en `tests/acceptance/us2_credentials.rs` (el doble verifica el digest con MD5 calculado aparte, no con el código de producción)
- [x] T130 Mutación de `onvif.rs` sin `MISSED` nuevos, suite y lint en verde

## Phase 11: Agregar cámara por IP (FR-020, pedido del usuario: la búsqueda no encontraba su cámara)

Contrato: `contracts/onvif-usage.md` §1b.

- [x] T131 [U162] [U163] [U164] [U165] Tests y luego `camera_from_address` en `crates/nvr-domain/src/discovery.rs`
- [x] T132 [U166] Tests y luego mensajes en español en `crates/nvr-domain/src/messages.rs`
- [x] T133 [U167] Tests y luego campo "Agregar por IP" en `crates/nvr-app/src/screens/search.rs` (y la pantalla de bienvenida si corresponde)
- [x] T134 [US1] [A39] [A40] Tests de aceptación en `tests/acceptance/us1_discovery.rs`
- [x] T135 Mutación de `discovery.rs` y `messages.rs` sin `MISSED` nuevos, suite y lint en verde

## Phase 12: Plan B RTSP para cámaras sin ONVIF (FR-021, decisión del usuario 2026-12-03)

Contrato: `contracts/onvif-usage.md` §1c.

- [x] T136 [U176] Test y luego distinguir "ruta no existe" en `StreamError` (`crates/nvr-domain/src/ports.rs`) y en `crates/nvr-infra/src/rtsp.rs`
- [x] T137 [U168] [U169] [U170] [U171] [U172] [U173] [U175] Tests y luego `probe_rtsp_paths` en el dominio (módulo nuevo o `onvif.rs`)
- [x] T138 [U174] Tests y luego usar el plan B en `add_camera` y `update_credentials` (`crates/nvr-domain/src/store.rs`)
- [x] T139 [US1] [A41] [A42] Tests de aceptación en `tests/acceptance/us1_discovery.rs`
- [x] T140 Mutación de los archivos tocados sin `MISSED` nuevos, suite y lint en verde
- [x] T141 [U177] [U178] Una respuesta HTTP no 2xx o sin `GetDeviceInformationResponse` (servidor web sin ONVIF) es `ProtocolError`, para que active el plan B, en `crates/nvr-domain/src/onvif.rs`
- [x] T142 [U179] Icono de la app: ventana (`crates/nvr-app/src/icon.rs`) y `.exe` (`crates/nvr-app/build.rs` + `assets/kuki.ico`), generados con `assets/logo/build_icons.py` desde la mascota (`assets/logo/`)
