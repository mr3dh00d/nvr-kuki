# Contrato: uso de ONVIF y RTSP

Subconjunto exacto del protocolo que la app implementa. Es el contrato contra el que se escriben los tests del
dominio y el servidor falso de las pruebas de integración.

## 1. Descubrimiento (WS-Discovery)

- **Envío**: UDP multicast a `239.255.255.250:3702`, por **cada** interfaz IPv4 privada del equipo, 3 intentos
  separados 500 ms, ventana de escucha total de 5 s (SC-002: < 15 s con margen).
- **Mensaje**: `Probe` con `Types = dn:NetworkVideoTransmitter`, `MessageID` = UUID nuevo por intento.
- **Respuesta aceptada**: `ProbeMatches` con `EndpointReference/Address` (→ `device_id`), `Scopes`
  (→ nombre, si hay `onvif://www.onvif.org/name/…`) y `XAddrs` (→ URL de servicio; se toma la primera con IP
  privada).
- **Rechazo**: respuestas con IP de origen o `XAddrs` fuera de rangos privados (`10/8`, `172.16/12`,
  `192.168/16`, `169.254/16`) → descartadas (FR-002). XML mal formado → descartado sin abortar la búsqueda.
- **Deduplicación**: por `device_id`.

## 1b. Cámara agregada por IP (FR-020)

- Entrada del usuario: `A.B.C.D` o `A.B.C.D:puerto` (puerto 1–65535, 80 si falta). Espacios alrededor se ignoran.
- La IPv4 MUST ser privada de la LAN (`is_lan_address`); si no, o si el texto no es válido, no se contacta nada.
- URL del servicio Device: `http://A.B.C.D[:puerto]/onvif/device_service` (sin `:80` explícito).
- `device_id` = `manual:A.B.C.D:puerto`; nombre mostrado `Cámara A.B.C.D`. Si esa IP ya está guardada (mismo
  `device_id` o misma dirección), se informa que ya está agregada.
- Desde ahí sigue el flujo normal (§2): credenciales, `inspect_camera`, guardar.

## 1c. Plan B sin ONVIF: rutas RTSP conocidas (FR-021)

- Se activa solo si la inspección ONVIF termina en `Unreachable` o `ProtocolError` (no hay servicio ONVIF o
  responde algo que no es SOAP). `CredentialsRejected` y `NoCompatibleStream` de ONVIF **no** activan el plan B.
- Host: el de `service_url`; puerto RTSP **554** siempre (el puerto escrito por el usuario es el de ONVIF).
  `url_host_is_local` sigue aplicando.
- Rutas, en este orden (principal → reducida):

| Fabricante | Principal (`full`) | Reducida (`grid`) |
|---|---|---|
| Yoosee | `/onvif1` | `/onvif2` |
| Hikvision | `/Streaming/Channels/101` | `/Streaming/Channels/102` |
| Dahua | `/cam/realmonitor?channel=1&subtype=0` | `/cam/realmonitor?channel=1&subtype=1` |
| Reolink | `/h264Preview_01_main` | `/h264Preview_01_sub` |
| TP-Link Tapo | `/stream1` | `/stream2` |
| Genéricas (HiSilicon/XMeye) | `/11` | `/12` |

- Por cada fila se abre la principal con `VideoSource::open` y las credenciales del usuario:
  - Abre con H.264 → se abre la reducida; si abre, `grid` = reducida, si no `grid` = principal. Fin: éxito.
  - `CredentialsRejected` → se detiene todo → `CredentialsRejected` (nunca se prueba otra contraseña).
  - `UnsupportedCodec` → se detiene → `NoCompatibleStream`.
  - `Unreachable` en la primera ruta (puerto 554 cerrado) → se detiene → `Unreachable`.
  - La ruta no existe (p. ej. RTSP 404) → siguiente fila.
- Si ninguna fila sirve → `NoCompatibleStream`. Máximo 12 aperturas en total.
- El resultado es una `StreamSelection` normal (se persiste igual que con ONVIF).

## 2. Servicios SOAP (HTTP, sin TLS, tiempo máximo 5 s por llamada)

| Orden | Servicio | Operación | Autenticación | Uso |
|---|---|---|---|---|
| 1 | Device | `GetSystemDateAndTime` | No | Desfase de reloj para el digest |
| 2 | Device | `GetDeviceInformation` | `UsernameToken` | **Valida credenciales** (FR-006); da modelo/serial |
| 2b | Device | `GetCapabilities` (categoría Media) | `UsernameToken` | URL del servicio Media (`XAddr`); si falta, se usa la URL del servicio Device |
| 3 | Media | `GetProfiles` | `UsernameToken` | Perfiles con resolución y códec |
| 4 | Media | `GetStreamUri` | `UsernameToken` | URI RTSP por perfil (`RTP-Unicast`, `RTSP`) |

- **UsernameToken**: `PasswordDigest = Base64(SHA1(Nonce + Created + Password))`, `Created` con el desfase del paso 1.
- **HTTP Digest** (RFC 7616/2617): muchas cámaras (p. ej. Hikvision, Dahua) exigen autenticación HTTP además o en
  lugar de WS-Security. Si una llamada responde HTTP 401 con un desafío `WWW-Authenticate: Digest`, se repite
  **una sola vez** con la cabecera `Authorization: Digest` calculada con las credenciales del usuario (y el mismo
  `UsernameToken`). Si el reintento vuelve a dar 401 → `CredentialsRejected`. Un 401 sin desafío Digest (o solo
  `Basic`) → `CredentialsRejected` sin reintento: HTTP Basic no se usa porque enviaría la contraseña en claro.
  `GetSystemDateAndTime` puede responder 401 en algunas cámaras: se continúa con desfase 0.
- **Interpretación de errores** (mensajes de usuario en español, sin códigos técnicos):

| Situación | Resultado de dominio |
|---|---|
| HTTP 401 / `ter:NotAuthorized` | `CredentialsRejected` → "Usuario o contraseña incorrectos" |
| Tiempo agotado / conexión rechazada | `Unreachable` → "No se pudo conectar con la cámara" |
| XML o SOAP inválido | `ProtocolError` → "La cámara respondió algo inesperado" |
| Sin perfiles H.264 | `NoCompatibleStream` → "La cámara no ofrece video en formato compatible" |

- **Selección de perfiles**: `grid` = perfil H.264 de menor resolución; `full` = el de mayor. Perfiles sin H.264 se ignoran.
- Las contraseñas **nunca** se incluyen en logs ni en mensajes de error; solo los digests (UsernameToken y HTTP
  Digest) viajan por la red.

## 3. Transmisión RTSP

- Transporte TCP interleaved. Credenciales por autenticación RTSP (Basic/Digest), nunca incrustadas en la URL registrada.
- Se consumen unidades de acceso H.264 (SPS/PPS de `sprop-parameter-sets` o en banda) y se pasan al decodificador.
- **Tiempo de espera** sin datos: 10 s → `NoSignal`. Reintentos según la máquina de estados del modelo de datos.
- Códec distinto de H.264 → `Unsupported`.
