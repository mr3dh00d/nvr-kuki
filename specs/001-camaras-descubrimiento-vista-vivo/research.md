# Research: Descubrimiento de cámaras y vista en vivo

**Feature**: `001-camaras-descubrimiento-vista-vivo` | **Fecha**: 2026-12-02

Cada decisión indica su nivel de confianza. Lo marcado **(verificar en T001)** no pude comprobarlo
sin un equipo con Windows 7 y se valida con el spike de compatibilidad antes de escribir lógica.

## R1. Toolchain compatible con Windows 7

- **Decision**: Rust **1.77.2** estable fijado (`rust-toolchain.toml`), target `x86_64-pc-windows-gnu`,
  compilado en Docker (Linux) con `mingw-w64`. Plan B documentado: nightly fijado por fecha con
  `x86_64-win7-windows-gnu` y `-Zbuild-std`.
- **Rationale**: Rust 1.77 es la última versión cuyo `std` soporta oficialmente Windows 7; desde 1.78 el
  `std` de los targets `*-pc-windows-*` usa APIs de Windows 10 ([anuncio oficial](https://blog.rust-lang.org/2024/02/26/Windows-7/)).
  Los targets `*-win7-windows-*` son de **nivel 3**: no vienen precompilados, se construyen con `build-std`
  y no se prueban en CI de Rust ([doc del target](https://doc.rust-lang.org/rustc/platform-support/win7-windows-gnu.html)).
  Una versión estable fija es más reproducible para una app que mantendrá una sola persona.
- **Alternatives**: nightly + target win7 (permite crates modernos, pero nivel 3 y nightly); MSVC (exige
  `cargo-xwin` y SDK de Microsoft en Docker, más pesado y con licencia más incómoda).
- **Consecuencia/riesgo**: con 1.77 no se puede usar cualquier crate actual: muchos exigen MSRV ≥ 1.80 o
  `edition 2024`. Se fijan versiones con `Cargo.lock` y `cargo build --locked`; cada dependencia se elige con
  MSRV ≤ 1.77. Si el árbol se vuelve inviable, se pasa al Plan B (decisión a registrar en el plan).
  **(verificar en T001)**: que el árbol completo compile con 1.77.2 y que el `.exe` arranque en Windows 7 SP1.

## R2. UI nativa: egui/eframe con backend glow (OpenGL)

- **Decision**: `eframe` + `egui` con renderer `glow`, versión con MSRV ≤ 1.77 (línea 0.28–0.29, **confirmar**).
- **Rationale**: pedido explícito del usuario (nativa, sin navegador) y constitución II. egui es inmediato,
  pequeño (un solo exe) y sin runtime. `egui_glow` ya detecta el contexto OpenGL 1.1 por software de
  Microsoft y lo trata como no soportado ([código](https://docs.rs/crate/egui_glow/0.34.2/source/src/painter.rs)),
  lo que confirma que **sin driver de GPU en Windows 7 el backend falla**.
- **Riesgo y mitigación (verificar en T001)**: equipos viejos sin driver OpenGL 2+ . Mitigación: distribuir
  junto al exe un `opengl32.dll` de Mesa (llvmpipe, render por CPU), que Windows carga primero por estar en
  la carpeta de la app; se activa con un acceso directo "Modo compatible". Qt hace algo equivalente con
  `opengl32sw.dll` ([doc Qt](https://doc.qt.io/qt-6/windows-graphics.html)). No encontré evidencia de que
  esto funcione con `eframe` en Windows 7, así que es una prueba obligatoria, no una promesa.
- **Alternatives**: `wgpu` (requiere DirectX 11/Vulkan; Windows 7 solo con Platform Update, frágil); Slint
  (descartado por el usuario a favor de egui); render por software puro de egui (menos maduro).

## R3. Descubrimiento ONVIF y llamadas SOAP: implementación propia mínima

- **Decision**: implementar en el dominio un cliente mínimo propio: WS-Discovery (`Probe` UDP multicast
  `239.255.255.250:3702`), y SOAP sobre HTTP para `GetDeviceInformation`, `GetProfiles`/`GetStreamUri`
  (Media) con autenticación `UsernameToken` con digest. XML con `quick-xml`; HTTP con `ureq` (bloqueante,
  sin TLS).
- **Rationale**: las librerías Rust de ONVIF que encontré son embrionarias (p. ej. `onvif-cam-rs` se describe
  como "barebones", con solo Discovery y Capabilities). El subconjunto necesario es pequeño, y mantenerlo
  como código puro sobre trait de red permite TDD completo y mutation testing (constitución V). Evita
  dependencias que quizá no compilen con 1.77.
- **Alternatives**: `onvif-cam-rs`/otros crates (inmaduros, riesgo de MSRV); usar `ffprobe`/ffmpeg (viola el
  espíritu de IV: ffmpeg no puede ser requisito).
- **Notas de protocolo**: probar `Probe` con tipo `dn:NetworkVideoTransmitter`; reintentar el envío 2–3 veces
  (UDP pierde paquetes); enviar por **cada interfaz IPv4 privada** del equipo, no solo la predeterminada;
  filtrar respuestas cuya IP de origen no sea de la LAN (FR-002); reloj de la cámara: el digest usa
  `Created` con hora UTC, y muchas cámaras rechazan si hay desvío, así que se lee primero
  `GetSystemDateAndTime` (sin autenticar) y se usa ese desfase.

## R4. Cliente RTSP

- **Decision**: crate `retina` (cliente RTSP de Moonfire NVR) con `tokio` de 2 hilos de trabajo.
  **(verificar en T001)**: que la versión elegida compile con 1.77.2 y en Win7 (tokio/mio en Windows 7 usan
  `afd`/IOCP; mio 0.8 funciona en Win7).
- **Rationale**: soporte probado en producción para cámaras ONVIF/RTSP 1.0, entrega las unidades de acceso
  H.264 ya ensambladas ([README](https://docs.rs/crate/retina/latest)). Solo RTSP 1.0, sin SRTP: suficiente
  para cámaras domésticas en LAN.
- **Alternatives**: `rtsp-rtp-rs` (muy temprano); implementar RTSP/RTP a mano (mucho trabajo y
  riesgo); `gstreamer` (runtime pesado, viola I).
- **Transporte**: TCP interleaved por defecto (atraviesa mejor routers/firewalls, evita pérdida UDP); UDP
  no se usa en v1.

## R5. Decodificación de video

- **Decision**: `openh264` (Cisco OpenH264, BSD) compilado **desde fuente y enlazado estático** en la imagen
  Docker con mingw (`openh264-sys2`, necesita `nasm` y compilador C++). Solo **H.264** en v1; H.265 y
  MJPEG quedan fuera.
- **Rationale**: ningún decodificador H.264 en Rust puro es suficientemente maduro; ffmpeg está prohibido como
  requisito. La documentación de `openh264` indica compilación cruzada con `CXX` y lista `x86_64-pc-windows-gnu`
  entre las plataformas probadas ([docs](https://docs.rs/crate/openh264/0.9.3/source/README.md)). Enlazado
  estático = un solo ejecutable (I). Decodificar para mostrar **no es transcodificar** (IV): no se
  recodifica ni se guarda nada.
- **Riesgo (verificar en T001)**: que la versión con MSRV ≤ 1.77 compile con mingw y no use APIs > Win7.
  Alternativa de respaldo: Media Foundation (decodificador H.264 incluido en Win7, salvo ediciones "N"):
  requeriría un adaptador `windows-sys` y no es multiplataforma para tests.
- **Rendimiento**: decodificación en software, un hilo por cámara, siempre sobre el **sub-stream** (≈640×360,
  ≤15 fps) en la cuadrícula; el stream principal solo al ampliar una cámara. 8 cámaras a 640×360×15 fps ≈
  ~43 MPix/s, razonable en un CPU de doble núcleo de hace ~10 años **(a medir en T001/quickstart)**.
- **Cámaras solo H.265**: se muestran como "formato no compatible" con instrucciones para cambiar el
  sub-stream a H.264 en la cámara (la mayoría lo permite).

## R6. Entrega de cuadros a la UI

- **Decision**: un hilo de decodificación por cámara publica en un buzón de "último cuadro" (se descarta el
  anterior si la UI no lo consumió). La UI sube el cuadro como textura (`egui::TextureHandle`) solo cuando hay uno
  nuevo y pide repintado con `ctx.request_repaint()`.
- **Rationale**: evita colas que crecen y latencia acumulada en equipos lentos (FR-018); si la UI no
  alcanza, se pierden cuadros, no responsividad.
- **Conversión de color**: YUV→RGBA en el hilo de decodificación (no en el de la UI).
- **Degradación**: si el tiempo medio de decodificación supera el presupuesto, se baja el fps objetivo de la
  cuadrícula y se informa en la UI (FR-018).

## R7. Almacenamiento y secretos

- **Decision**: archivo `cameras.json` en `%APPDATA%\nvr-kuki\`, escritura atómica (archivo temporal +
  `rename`). Contraseñas cifradas con **DPAPI** (`CryptProtectData`, `windows-sys`, disponible desde Windows
  2000) y guardadas en base64 dentro del JSON.
- **Rationale**: DPAPI ata el secreto al usuario de Windows, no hay clave que administrar y funciona en Win7
  (constitución III). JSON es legible, depurable y suficiente para ≤16 cámaras.
- **Limitación honesta**: DPAPI protege frente a otros usuarios del equipo y frente a copiar el archivo a otro
  equipo, **no** frente a otro programa corriendo como el mismo usuario. Aceptable para uso doméstico.
- **Testabilidad**: el dominio define el trait `SecretProtector`; los tests usan un doble de prueba; el adaptador
  DPAPI se compila solo con `cfg(windows)` y se valida con el quickstart en Windows (o Wine, opcional).
- **Archivo dañado**: se renombra a `cameras.json.bak-<fecha>`, se arranca vacío y se informa (spec,
  casos límite).
- **Alternatives**: SQLite (innecesario, y compila C); Credential Manager de Windows (API más compleja, menos
  portable); cifrado propio con clave maestra (inventar criptografía).

## R7b. Registros (logs)

- **Decision**: `log` + escritor a archivo propio con rotación simple (máx. 1 MB × 3), en `%APPDATA%\nvr-kuki\logs`.
  Los tipos `Password` y `Credentials` implementan `Debug`/`Display` redactados (`***`) para que ni un
  `{:?}` accidental filtre secretos (constitución III, FR-008). URLs RTSP se registran **sin** credenciales.

## R8. Pruebas, mutación y Docker

- **Decision**: `cargo test` (Rust 1.77.2) dentro de Docker; `cargo-mutants` sobre el crate `nvr-domain`
  (objetivo ≥ 80 %); cámaras simuladas con **dobles de red** en memoria para dominio, y un **servidor ONVIF/RTSP
  falso** en el contenedor (hilo TCP/UDP local) para pruebas de integración de la capa de infraestructura.
  Compilación cruzada con `docker compose run --rm build`.
- **Rationale**: constitución V y VI. No hay cámaras reales en CI; el simulador cubre el protocolo y el cuadro
  H.264 de prueba (un clip corto generado una vez y versionado como fixture).
- **Pendiente (verificar en T001)**: la versión de `cargo-mutants` compatible con 1.77 (se instala con
  `--locked`, posiblemente una versión anterior). Si no es posible, se instala con un toolchain más nuevo solo
  para la herramienta, separado del toolchain de compilación del producto.

## R9. Estructura del workspace

- **Decision**: workspace de Cargo con tres crates: `nvr-domain` (puro), `nvr-infra` (red, RTSP, decodificación,
  DPAPI, archivos) y `nvr-app` (egui y `main`). El dominio no depende de egui, tokio ni de la red.
- **Rationale**: constitución V (dominio puro) y permite medir mutación solo donde importa.

## Resultados del spike T001 (2026-12-02)

**Compilación (verificado en Docker)**: el árbol completo compila y enlaza con Rust 1.77.2, tanto en Linux como
en cruzado a `x86_64-pc-windows-gnu`. El `.exe` del spike pesa 4,1 MB (opt-level `s`, LTO, strip).

- Versiones fijadas (MSRV ≤ 1.77): eframe/egui/egui_glow 0.28.1 (`default-features=false`, `glow` +
  `default_fonts`), retina 0.4.11, tokio 1.53.3, **openh264 0.5.0** (la línea 0.6 exige Rust ≥ 1.82 o edition
  2024), quick-xml 0.36.2, ureq 2.12.1 sin TLS, sha1 0.10.7, serde 1.0.229, serde_json 1.0.154, log 0.4.35,
  windows-sys 0.52.0. En Linux se fija `wayland-scanner` 0.31.8 (las versiones nuevas exigen Rust 1.79).
- `Cargo.lock` se genera con un cargo estable y `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`
  (`rust-version = "1.77"`), porque cargo 1.77 no tiene resolver consciente de MSRV. Se repite al agregar dependencias.
- libstdc++ y winpthread quedan estáticos: el `Dockerfile` usa mingw posix y quita los import libs dinámicos.
- Tamaño del exe de la app: 4,8 MB (`dist/nvr-kuki.exe`, 4.807.168 bytes, release con LTO; objetivo ≲ 15 MB).
- Imports del `.exe`: solo DLLs del sistema (advapi32, bcrypt, crypt32, dwmapi, gdi32, imm32, kernel32, msvcrt,
  ntdll, ole32, opengl32, shell32, shlwapi, user32, uxtheme, ws2_32). Sin `api-ms-win-*` ni funciones de Windows 8+
  (revisados ProcessPrng, WaitOnAddress, GetSystemTimePreciseAsFileTime, CreateFile2, SetThreadDescription).

**Pendiente (requiere Windows 7 SP1 real o VM)**: ventana egui con OpenGL nativo, modo compatible con Mesa
`opengl32.dll`, DPAPI en ejecución, runtime de retina/tokio y consumo de CPU al decodificar.
