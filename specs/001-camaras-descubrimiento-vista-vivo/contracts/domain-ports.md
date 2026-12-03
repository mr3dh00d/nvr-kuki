# Contrato: puertos del dominio

`nvr-domain` define estos traits; `nvr-infra` los implementa y los tests usan dobles en memoria. Son los
**únicos límites externos** que se pueden mockear (constitución V): red, reloj, aleatoriedad, sistema de archivos y
protección de secretos. La lógica del dominio nunca se mockea.

```rust
/// Red de descubrimiento (UDP multicast).
trait DiscoveryTransport {
    /// Envía un Probe por la interfaz dada y devuelve las respuestas crudas recibidas hasta `deadline`.
    fn probe(&self, iface: Ipv4Addr, message: &str, deadline: Duration) -> Result<Vec<RawReply>, NetError>;
    fn local_interfaces(&self) -> Vec<Ipv4Addr>;
}

/// Cliente HTTP para SOAP.
trait SoapTransport {
    /// `authorization`: valor de la cabecera `Authorization` (HTTP Digest), si el dominio ya recibió un desafío.
    /// `HttpResponse.www_authenticate`: la cabecera `WWW-Authenticate` de la respuesta, si vino.
    fn post(&self, url: &Url, body: &str, authorization: Option<&str>, timeout: Duration)
        -> Result<HttpResponse, NetError>;
}

/// Transmisión de video de una cámara (RTSP). Entrega unidades de acceso H.264.
trait VideoSource {
    fn open(&self, uri: &RtspUri, creds: &Credentials) -> Result<Box<dyn VideoStream>, StreamError>;
}
trait VideoStream {
    fn next_access_unit(&mut self, timeout: Duration) -> Result<AccessUnit, StreamError>;
}

/// Decodificador (el dominio solo ve cuadros RGBA).
trait FrameDecoder {
    fn decode(&mut self, unit: &AccessUnit) -> Result<Option<Frame>, DecodeError>;
    /// Decodifica sin convertir a RGBA (mantiene las dependencias H.264); lo usa la sesión para los
    /// cuadros que el fps objetivo reducido descarta (FR-018).
    fn decode_skipping(&mut self, unit: &AccessUnit) -> Result<(), DecodeError>;
}

/// Protección de contraseñas en reposo (DPAPI en Windows).
trait SecretProtector {
    fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, SecretError>;
    fn unprotect(&self, blob: &[u8]) -> Result<Vec<u8>, SecretError>;
}

/// Sistema de archivos para el almacén.
trait ConfigStorage {
    fn read(&self) -> Result<Option<String>, IoError>;
    fn write_atomic(&self, content: &str) -> Result<(), IoError>;
    fn quarantine_corrupt(&self) -> Result<(), IoError>;
}

trait Clock { fn now(&self) -> Instant; fn unix_secs(&self) -> i64; fn sleep(&self, d: Duration); }  // unix_secs: hora UTC para el `Created` del digest ONVIF
trait Rng   { fn next_u64(&mut self) -> u64; }   // UUID de MessageID, nonce y jitter: determinista en tests
```

## Casos de uso (punto de entrada de los tests de aceptación)

| Caso de uso | Cubre |
|---|---|
| `discover_cameras(transport, saved) -> Vec<DiscoveredCamera>` | US1, FR-001 a FR-004 |
| `Store::add_camera(discovered, credentials, &Env)` con `Env { soap, clock, rng, protector, storage }` | US2, FR-005 a FR-008 |
| `Store::update_credentials`, `Store::rename_camera`, `Store::remove_camera` | FR-009 |
| `initial_screen(&Store)` | FR-015 |
| `CameraSession::new(&SavedCamera)`, `step(&mut SessionEnv)`, `status()`, `set_zoomed(bool)`, `run(env, until)` (máquina de estados + reintentos; cada `step` espera como máximo 500 ms para poder cancelar el hilo) | US3, FR-011 a FR-014 |
| `grid_for(count, w, h)` | FR-010 |
| `load_store(storage, protector)` (incluye archivo dañado y descifrado fallido) | US4, spec casos límite |

La UI (`nvr-app`) solo consume estos casos de uso y estados; no contiene reglas.
