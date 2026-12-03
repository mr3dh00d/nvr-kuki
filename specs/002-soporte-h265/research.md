# Research: Soporte de cámaras con video H.265

## R1. Recibir H.265 con `retina` 0.4.11

- **Decision**: para pistas `h265`, hacer `setup` + `play` y consumir `Session<Playing>` como `Stream` de
  `PacketItem::Rtp` (paquetes crudos), sin `demuxed()`. El payload RTP pasa al despaquetizador propio (R2).
- **Rationale**: en `retina` 0.4.11 `Depacketizer::new` solo conoce H.264/JPEG/audio, pero el depacketizer de cada
  pista se guarda como `Result<_, String>`: una pista desconocida igual admite SETUP/PLAY y el stream de la sesión
  entrega `PacketItem::Rtp` (verificado en `client/mod.rs`, `impl Stream for Session<Playing>`). `retina` ya parsea
  SDPs H.265 (test `dahua_h265_pcma`).
- **Alternatives**: parchear `retina` (fork que mantener); otro cliente RTSP (reescribe el adaptador de v1).
- **Riesgo**: `retina` no expone el `fmtp` de pistas desconocidas (`sprop-vps/sps/pps`). Se asume que la cámara envía
  VPS/SPS/PPS en banda antes de cada IDR (habitual). El prototipo lo comprueba con la Yoosee real; si no los envía,
  se lee el SDP del DESCRIBE por otra vía (tarea de seguimiento).

## R2. Despaquetizado RFC 7798

- **Decision**: módulo puro `nvr-domain/src/h265_rtp.rs`. Soporta NAL única (tipos 0–47), Aggregation Packet (48) y
  Fragmentation Unit (49) sin DONL (`sprop-max-don-diff` = 0, el caso de cámaras). PACI (50) y paquetes desconocidos
  se descartan. Una unidad de acceso se cierra con el bit marker RTP o con cambio de timestamp. Salida Annex-B
  (`00 00 00 01` + NAL). FU perdida (salto de número de secuencia o FU sin inicio) → se descarta esa unidad y se
  espera la siguiente (FR-009).
- **Rationale**: lógica pura y determinista, ideal para TDD y mutación; mismo formato Annex-B que ya consume el
  decodificador H.264.
- **Alternatives**: crate externo de despaquetizado H.265 compatible con Rust 1.77: no hay uno mantenido.

## R3. Decodificación con libde265

- **Decision**: vendorizar la última versión estable de libde265 1.0.x desde el repositorio oficial
  (`strukturag/libde265`) en `third_party/libde265/`, con su `COPYING`. Crate `crates/libde265-sys` con `build.rs`
  que compila los `.cc` de `libde265/` (sin encoder, sin herramientas, sin SDL) con `cc` (`cpp(true)`), un
  `config.h`/`de265-version.h` mínimos generados por el build, y los archivos `x86/*.cc` con `-msse4.1` (libde265
  elige SSE en tiempo de ejecución por `cpuid`). FFI mínima: `de265_new_decoder`, `de265_push_data`/`de265_push_NAL`,
  `de265_flush_data`, `de265_decode`, `de265_get_next_picture`, `de265_get_image_plane`, `de265_get_image_width/height`,
  `de265_get_chroma_format`, `de265_free_decoder`, `de265_release_next_picture`. Sin `de265_start_worker_threads`.
- **Rationale**: decisión del usuario (libde265 frente a ffmpeg); compilar con `cc` evita CMake en el build y no agrega
  paquetes a `Cargo.lock`. libstdc++ ya se enlaza estática (v1).
- **Alternatives**: ffmpeg (rechazado por el usuario); crates `libde265-sys` de crates.io (no verificados con MSRV
  1.77 ni con mingw; vendorizar da control).
- **Conversión**: YUV 4:2:0 de 8 bits → RGBA (BT.601, rango limitado, como cámaras de vigilancia), función pura con
  test. Otros formatos de croma o profundidad → `DecodeError` (la sesión lo trata como datos dañados).

## R4. Fixture H.265

- **Decision**: `tests/fixtures/video/clip_320x180.h265`, Annex-B, ~1 s, generado una sola vez:
  `docker run --rm -v "$PWD/tests/fixtures/video:/out" debian:bookworm sh -c 'apt-get update -qq && apt-get install -y -qq ffmpeg >/dev/null && ffmpeg -f lavfi -i testsrc=size=320x180:rate=15 -t 1 -c:v libx265 -x265-params keyint=15:repeat-headers=1 -pix_fmt yuv420p /out/clip_320x180.h265'`.
  `repeat-headers=1` repite VPS/SPS/PPS antes de cada IDR, como las cámaras.
- **Rationale**: no hay codificador en el host; un contenedor desechable no ensucia la imagen de desarrollo.

## R5. Elección del decodificador

- **Decision**: `VideoStream::codec()` informa el códec real de la pista abierta; la sesión pide a un
  `DecoderFactory` el decodificador para ese códec en cada apertura. El `codec` guardado ya no bloquea la sesión
  salvo que sea `Unsupported`.
- **Rationale**: cubre el caso borde "la cámara cambió de códec" y deja intercambiable el decodificador H.265 si el
  prototipo obliga a cambiar de enfoque.

## R6. Prototipo antes de cablear (spec, Assumptions)

- **Decision**: `crates/nvr-infra/examples/h265_probe.rs` → `h265-probe.exe` (mismo build Docker). Uso:
  `h265-probe.exe rtsp://IP:554/onvif2 admin [segundos]` con la contraseña en la variable `NVR_PASS` (no en la línea
  de comandos). Abre con los adaptadores reales (`RetinaVideoSource` + decodificador H.265), decodifica con
  conversión a RGBA, y cada 5 s imprime códec, resolución, fps decodificados y % de CPU del proceso
  (`GetProcessTimes` en Windows, `/proc/self/stat` en Linux), y al final un resumen y los datos del equipo
  (CPU, núcleos). El agente en Windows lo corre con `/onvif2` y `/onvif1`.
- **Criterio**: `/onvif2` ≥ 10 fps y ≤ 50 % CPU → seguir. Si no, se replantea (p. ej. decodificar solo IDR en la
  cuadrícula, o ffmpeg) antes de publicar.
- **Riesgo aceptado**: el cableado del resto (sesión, perfiles, plan B) continúa mientras se mide, porque solo depende
  del puerto `FrameDecoder` y es necesario con cualquier decodificador.

- **Resultado (2026-12-03, T017)**: medido por el agente en el PC de la familia (AMD A10-9620P, 4 núcleos lógicos)
  contra la Yoosee 192.168.1.171. Ambos streams son H.265 (no hay H.264 en la cámara).

  | Stream | Resolución | fps | CPU del proceso |
  |---|---|---|---|
  | `/onvif2` (cuadrícula) | 640×360 | 13,7 promedio | 3,3 % promedio |
  | `/onvif1` (ampliada) | 1920×1080 | 9,0 promedio (14,3 estable; 3,6 en los primeros 5 s) | 12 % promedio, 19,1 % máx. |

  Cumple SC-002/SC-003 (`/onvif2` ≥ 10 fps, ≤ 50 % CPU) con margen. R1 confirmado: la cámara envía VPS/SPS/PPS en
  banda. El arranque lento del principal es la espera del primer IDR; la sesión ya muestra "Conectando" hasta el
  primer cuadro. Errores del prototipo reportados y corregidos: el último tramo no se imprimía ni contaba para el
  máximo; ahora acepta también `CAM_PASSWORD`.

## R7. Tamaño del ejecutable

- **Decision**: medir tras el build; objetivo total < 15 MB (SC-005). Estimado 6–7 MB.
- **Resultado (T020)**: `nvr-kuki.exe` 5 988 352 bytes (5,7 MiB; v1.0.1: 4,8 MB); `h265-probe.exe` 2,7 MB. Solo DLLs del sistema.
