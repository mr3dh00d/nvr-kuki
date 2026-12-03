//! Dobles en memoria de los puertos del dominio (solo límites externos).
#![allow(dead_code)]

use md5::Digest as _;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::net::Ipv4Addr;
use std::rc::Rc;
use std::time::{Duration, Instant};

use nvr_domain::camera::{Codec, Credentials, RtspUri};
use nvr_domain::onvif::password_digest;
use nvr_domain::ports::{
    AccessUnit, Clock, ConfigStorage, DecodeError, DecoderFactory, DiscoveryTransport, Frame,
    FrameDecoder, HttpResponse, IoError, NetError, RawReply, Rng, SecretError, SecretProtector,
    SoapTransport, StreamError, VideoSource, VideoStream,
};

/// Red de descubrimiento con respuestas predefinidas por interfaz.
pub struct FakeDiscovery {
    pub interfaces: Vec<Ipv4Addr>,
    pub replies: Vec<(Ipv4Addr, Vec<RawReply>)>,
    pub error: Option<NetError>,
    pub probes_sent: RefCell<Vec<(Ipv4Addr, String)>>,
}

impl DiscoveryTransport for FakeDiscovery {
    fn probe(
        &self,
        iface: Ipv4Addr,
        message: &str,
        _deadline: Duration,
    ) -> Result<Vec<RawReply>, NetError> {
        self.probes_sent
            .borrow_mut()
            .push((iface, message.to_string()));
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        Ok(self
            .replies
            .iter()
            .filter(|(i, _)| *i == iface)
            .flat_map(|(_, r)| r.clone())
            .collect())
    }

    fn local_interfaces(&self) -> Vec<Ipv4Addr> {
        self.interfaces.clone()
    }
}

/// SOAP con respuestas en cola; registra cada solicitud.
pub struct FakeSoap {
    pub responses: RefCell<VecDeque<Result<HttpResponse, NetError>>>,
    pub requests: RefCell<Vec<(String, String)>>,
}

impl SoapTransport for FakeSoap {
    fn post(
        &self,
        url: &str,
        body: &str,
        _auth: Option<&str>,
        _timeout: Duration,
    ) -> Result<HttpResponse, NetError> {
        self.requests
            .borrow_mut()
            .push((url.to_string(), body.to_string()));
        self.responses
            .borrow_mut()
            .pop_front()
            .unwrap_or(Err(NetError::Unreachable))
    }
}

/// Cómo se comporta la cámara falsa en el momento actual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedMode {
    /// Entrega una unidad de acceso en cada lectura.
    Live,
    /// Conectada pero sin enviar datos: cada lectura agota su plazo y avanza el reloj.
    Stalled,
    /// Apagada: abrir el stream falla.
    Down,
}

/// Estado compartido de una cámara falsa; la prueba cambia el modo mientras las sesiones corren.
pub struct FeedState {
    pub mode: Cell<FeedMode>,
    pub clock: Rc<FakeClock>,
    pub opened: RefCell<Vec<String>>,
    pub open_error: RefCell<Option<StreamError>>,
}

/// Fuente de video de una cámara falsa: `VideoSource` sobre un `FeedState`.
pub struct FakeFeed(pub Rc<FeedState>);

impl FakeFeed {
    pub fn new(clock: &Rc<FakeClock>) -> Self {
        FakeFeed(Rc::new(FeedState {
            mode: Cell::new(FeedMode::Live),
            clock: Rc::clone(clock),
            opened: RefCell::new(Vec::new()),
            open_error: RefCell::new(None),
        }))
    }

    pub fn set_mode(&self, mode: FeedMode) {
        self.0.mode.set(mode);
    }

    pub fn opened(&self) -> Vec<String> {
        self.0.opened.borrow().clone()
    }
}

struct FeedStream(Rc<FeedState>);

impl VideoSource for FakeFeed {
    fn open(
        &self,
        uri: &RtspUri,
        _creds: &Credentials,
    ) -> Result<Box<dyn VideoStream>, StreamError> {
        self.0.opened.borrow_mut().push(uri.as_str().to_string());
        if let Some(error) = self.0.open_error.borrow().clone() {
            return Err(error);
        }
        if self.0.mode.get() == FeedMode::Down {
            return Err(StreamError::Unreachable);
        }
        Ok(Box::new(FeedStream(Rc::clone(&self.0))))
    }
}

impl VideoStream for FeedStream {
    fn codec(&self) -> Codec {
        Codec::H264
    }

    fn next_access_unit(&mut self, timeout: Duration) -> Result<AccessUnit, StreamError> {
        match self.0.mode.get() {
            FeedMode::Live => Ok(AccessUnit(vec![0, 0, 0, 1, 0x65])),
            FeedMode::Stalled => {
                self.0.clock.sleep(timeout);
                Err(StreamError::Timeout)
            }
            FeedMode::Down => Err(StreamError::Closed),
        }
    }
}

/// Cámara que no tiene servicio ONVIF: toda llamada SOAP se rechaza por la red.
pub struct NoOnvif;

impl SoapTransport for NoOnvif {
    fn post(
        &self,
        _url: &str,
        _body: &str,
        _soap_action: Option<&str>,
        _timeout: Duration,
    ) -> Result<HttpResponse, NetError> {
        Err(NetError::Unreachable)
    }
}

/// Cámara sin ONVIF que solo habla RTSP: exige usuario y contraseña, y cada ruta tiene un destino
/// (H.264, otro códec o ninguna). Cuenta las aperturas; no conoce la lógica de sondeo.
pub struct FakeRtsp {
    pub username: String,
    pub password: String,
    /// Falso: el puerto 554 está cerrado.
    pub port_open: bool,
    /// Rutas con video H.264.
    pub h264_paths: Vec<String>,
    /// Rutas con video H.265.
    pub h265_paths: Vec<String>,
    /// Rutas con video en otro códec.
    pub other_codec_paths: Vec<String>,
    /// URI de cada apertura, en orden.
    pub opens: RefCell<Vec<String>>,
}

impl FakeRtsp {
    /// Ninguna ruta existe (y las credenciales no importan).
    pub fn none() -> Self {
        FakeRtsp::with_video_on("admin", "clave-Secreta", &[])
    }

    pub fn with_video_on(username: &str, password: &str, paths: &[&str]) -> Self {
        FakeRtsp {
            username: username.to_string(),
            password: password.to_string(),
            port_open: true,
            h264_paths: paths.iter().map(|p| p.to_string()).collect(),
            h265_paths: Vec::new(),
            other_codec_paths: Vec::new(),
            opens: RefCell::new(Vec::new()),
        }
    }
}

struct ClosedStream(Codec);

impl VideoStream for ClosedStream {
    fn codec(&self) -> Codec {
        self.0.clone()
    }

    fn next_access_unit(&mut self, _timeout: Duration) -> Result<AccessUnit, StreamError> {
        Err(StreamError::Closed)
    }
}

impl VideoSource for FakeRtsp {
    fn open(
        &self,
        uri: &RtspUri,
        creds: &Credentials,
    ) -> Result<Box<dyn VideoStream>, StreamError> {
        self.opens.borrow_mut().push(uri.as_str().to_string());
        if !self.port_open {
            return Err(StreamError::Unreachable);
        }
        if creds.username() != self.username || creds.password().expose() != self.password {
            return Err(StreamError::CredentialsRejected);
        }
        let rest = uri.as_str().split_once("://").unwrap().1;
        let path = &rest[rest.find('/').unwrap()..];
        if self.other_codec_paths.iter().any(|p| p == path) {
            return Err(StreamError::UnsupportedCodec);
        }
        if self.h264_paths.iter().any(|p| p == path) {
            return Ok(Box::new(ClosedStream(Codec::H264)));
        }
        if self.h265_paths.iter().any(|p| p == path) {
            return Ok(Box::new(ClosedStream(Codec::H265)));
        }
        Err(StreamError::NotFound)
    }
}

/// Decodificador falso: cada unidad de acceso da un cuadro RGBA de 2x2.
pub struct FakeDecoder;

impl FrameDecoder for FakeDecoder {
    fn decode(&mut self, _unit: &AccessUnit) -> Result<Option<Frame>, DecodeError> {
        Ok(Some(Frame {
            width: 2,
            height: 2,
            rgba: vec![0x80; 16],
        }))
    }

    fn decode_skipping(&mut self, _unit: &AccessUnit) -> Result<(), DecodeError> {
        Ok(())
    }
}

/// Decodificador lento: cada cuadro consume `cost` del reloj simulado.
pub struct SlowDecoder {
    clock: Rc<FakeClock>,
    cost: Duration,
}

impl SlowDecoder {
    pub fn new(clock: &Rc<FakeClock>, cost: Duration) -> Self {
        SlowDecoder {
            clock: Rc::clone(clock),
            cost,
        }
    }
}

impl FrameDecoder for SlowDecoder {
    fn decode(&mut self, unit: &AccessUnit) -> Result<Option<Frame>, DecodeError> {
        self.clock.sleep(self.cost);
        FakeDecoder.decode(unit)
    }

    fn decode_skipping(&mut self, unit: &AccessUnit) -> Result<(), DecodeError> {
        self.clock.sleep(self.cost);
        FakeDecoder.decode_skipping(unit)
    }
}

/// Fábrica que entrega siempre el decodificador falso, sea cual sea el códec.
pub struct FakeDecoders;

impl DecoderFactory for FakeDecoders {
    fn decoder_for(&self, _codec: &Codec) -> Result<Box<dyn FrameDecoder>, DecodeError> {
        Ok(Box::new(FakeDecoder))
    }
}

/// Fábrica que entrega siempre el decodificador lento.
pub struct SlowDecoders {
    clock: Rc<FakeClock>,
    cost: Duration,
}

impl SlowDecoders {
    pub fn new(clock: &Rc<FakeClock>, cost: Duration) -> Self {
        SlowDecoders {
            clock: Rc::clone(clock),
            cost,
        }
    }
}

impl DecoderFactory for SlowDecoders {
    fn decoder_for(&self, _codec: &Codec) -> Result<Box<dyn FrameDecoder>, DecodeError> {
        Ok(Box::new(SlowDecoder::new(&self.clock, self.cost)))
    }
}

/// 2024-03-09T14:30:00Z.
pub const FAKE_UNIX_SECS: i64 = 1_709_994_600;

/// Reloj simulado: `sleep` solo avanza la hora simulada.
pub struct FakeClock {
    start: Instant,
    elapsed: Cell<Duration>,
    unix: i64,
}

impl FakeClock {
    pub fn new() -> Self {
        FakeClock {
            start: Instant::now(),
            elapsed: Cell::new(Duration::ZERO),
            unix: FAKE_UNIX_SECS,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.elapsed.get()
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.start + self.elapsed.get()
    }

    fn unix_secs(&self) -> i64 {
        self.unix + self.elapsed.get().as_secs() as i64
    }

    fn sleep(&self, d: Duration) {
        self.elapsed.set(self.elapsed.get() + d);
    }
}

/// Aleatoriedad determinista: contador desde una semilla.
pub struct FakeRng(pub u64);

impl Rng for FakeRng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }
}

/// Protector reversible (XOR con 0x5A) que se distingue del texto en claro.
pub struct FakeProtector;

impl SecretProtector for FakeProtector {
    fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, SecretError> {
        Ok(plain.iter().map(|b| b ^ 0x5A).collect())
    }

    fn unprotect(&self, blob: &[u8]) -> Result<Vec<u8>, SecretError> {
        Ok(blob.iter().map(|b| b ^ 0x5A).collect())
    }
}

/// Almacenamiento de configuración en memoria.
#[derive(Default)]
pub struct MemoryStorage {
    pub content: RefCell<Option<String>>,
    pub quarantined: Cell<bool>,
}

impl ConfigStorage for MemoryStorage {
    fn read(&self) -> Result<Option<String>, IoError> {
        Ok(self.content.borrow().clone())
    }

    fn write_atomic(&self, content: &str) -> Result<(), IoError> {
        *self.content.borrow_mut() = Some(content.to_string());
        Ok(())
    }

    fn quarantine_corrupt(&self) -> Result<(), IoError> {
        self.quarantined.set(true);
        *self.content.borrow_mut() = None;
        Ok(())
    }
}

const SYSTEM_DATE_AND_TIME: &str = include_str!("../fixtures/onvif/get_system_date_and_time.xml");
const DEVICE_INFORMATION: &str = include_str!("../fixtures/onvif/get_device_information.xml");
const CAPABILITIES_MEDIA: &str = include_str!("../fixtures/onvif/get_capabilities_media.xml");
const PROFILES_H264_H265: &str = include_str!("../fixtures/onvif/get_profiles_h264_h265.xml");
pub const PROFILES_H265_ONLY: &str = include_str!("../fixtures/onvif/get_profiles_h265_only.xml");
pub const PROFILES_H265_MAIN_SUB: &str =
    include_str!("../fixtures/onvif/get_profiles_h265_main_sub.xml");
pub const PROFILES_JPEG_ONLY: &str = include_str!("../fixtures/onvif/get_profiles_jpeg_only.xml");
pub const PROFILES_EQUAL_RESOLUTION: &str =
    include_str!("../fixtures/onvif/get_profiles_equal_resolution.xml");
pub const PROFILES_H264_SUB_H265_MAIN: &str =
    include_str!("../fixtures/onvif/get_profiles_h264_sub_h265_main.xml");
const STREAM_URI_MAIN: &str = include_str!("../fixtures/onvif/get_stream_uri_main.xml");
const STREAM_URI_SUB: &str = include_str!("../fixtures/onvif/get_stream_uri_sub.xml");

/// Cámara ONVIF falsa: responde con los fixtures y exige `UsernameToken` válido salvo en
/// `GetSystemDateAndTime`. Registra cada solicitud.
pub struct FakeCamera {
    pub username: String,
    pub password: String,
    /// `GetProfilesResponse` que sirve la cámara; por omisión H.264 + H.265 de los fixtures.
    pub profiles: &'static str,
    pub requests: RefCell<Vec<String>>,
    /// URL de destino de cada solicitud, en el mismo orden que `requests`.
    pub urls: RefCell<Vec<String>>,
    /// Exige además HTTP Digest (RFC 2617, MD5, `qop=auth`) en toda solicitud salvo la hora.
    pub http_digest: bool,
    /// Cabecera `Authorization` de cada solicitud, en el mismo orden que `requests`.
    pub authorizations: RefCell<Vec<Option<String>>>,
}

const DIGEST_REALM: &str = "FakeCam";
const DIGEST_NONCE: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a0";

impl FakeCamera {
    pub fn new(username: &str, password: &str) -> Self {
        FakeCamera {
            username: username.to_string(),
            password: password.to_string(),
            profiles: PROFILES_H264_H265,
            requests: RefCell::new(Vec::new()),
            urls: RefCell::new(Vec::new()),
            http_digest: false,
            authorizations: RefCell::new(Vec::new()),
        }
    }

    pub fn with_http_digest(mut self) -> Self {
        self.http_digest = true;
        self
    }

    /// Verifica la respuesta Digest recalculando el MD5 aparte, sin código de producción.
    fn digest_is_valid(&self, authorization: Option<&str>) -> bool {
        let Some(fields) = authorization.and_then(|h| h.strip_prefix("Digest ")) else {
            return false;
        };
        let field = |name: &str| {
            fields.split(", ").find_map(|pair| {
                let (key, value) = pair.split_once('=')?;
                (key.trim() == name).then(|| value.trim_matches('"').to_string())
            })
        };
        let (Some(user), Some(realm), Some(nonce), Some(uri), Some(response)) = (
            field("username"),
            field("realm"),
            field("nonce"),
            field("uri"),
            field("response"),
        ) else {
            return false;
        };
        let (Some(nc), Some(cnonce), Some(qop)) = (field("nc"), field("cnonce"), field("qop"))
        else {
            return false;
        };
        let md5 = |text: String| format!("{:x}", md5::Md5::digest(text.as_bytes()));
        let ha1 = md5(format!("{}:{realm}:{}", self.username, self.password));
        let ha2 = md5(format!("POST:{uri}"));
        let expected = md5(format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}"));
        user == self.username
            && realm == DIGEST_REALM
            && nonce == DIGEST_NONCE
            && qop == "auth"
            && response == expected
    }

    fn authorized(&self, body: &str) -> bool {
        let Some(token) = wsse_token(body) else {
            return false;
        };
        token.username == self.username
            && token.digest == password_digest(&token.nonce, &token.created, &self.password)
    }
}

/// Campos del `UsernameToken` de una solicitud SOAP, tal como viajan.
pub struct WsseToken {
    pub username: String,
    pub digest: String,
    pub nonce: String,
    pub created: String,
}

/// Lee el `UsernameToken` de la solicitud; `None` si no trae cabecera de seguridad.
pub fn wsse_token(body: &str) -> Option<WsseToken> {
    let field = |open: &str, close: &str| {
        body.split_once(open)
            .and_then(|(_, rest)| rest.split_once(close))
            .map(|(value, _)| value.to_string())
    };
    Some(WsseToken {
        username: field("<wsse:Username>", "</wsse:Username>")?,
        digest: field(r#"#PasswordDigest">"#, "</wsse:Password>")?,
        nonce: field("<wsse:Nonce", "</wsse:Nonce>")
            .and_then(|n| n.split_once('>').map(|(_, v)| v.to_string()))?,
        created: field("<wsu:Created>", "</wsu:Created>")?,
    })
}

impl SoapTransport for FakeCamera {
    fn post(
        &self,
        url: &str,
        body: &str,
        auth: Option<&str>,
        _timeout: Duration,
    ) -> Result<HttpResponse, NetError> {
        self.urls.borrow_mut().push(url.to_string());
        self.requests.borrow_mut().push(body.to_string());
        self.authorizations
            .borrow_mut()
            .push(auth.map(str::to_string));
        let ok = |xml: &str| {
            Ok(HttpResponse {
                status: 200,
                body: xml.to_string(),
                www_authenticate: None,
            })
        };
        if body.contains("GetSystemDateAndTime") {
            return ok(SYSTEM_DATE_AND_TIME);
        }
        if self.http_digest && !self.digest_is_valid(auth) {
            return Ok(HttpResponse {
                status: 401,
                body: String::new(),
                www_authenticate: Some(format!(
                    r#"Digest realm="{DIGEST_REALM}", qop="auth", nonce="{DIGEST_NONCE}""#
                )),
            });
        }
        if self.http_digest && !self.digest_is_valid(auth) {
            return Ok(HttpResponse {
                status: 401,
                body: String::new(),
                www_authenticate: Some(format!(
                    r#"Digest realm="{DIGEST_REALM}", qop="auth", nonce="{DIGEST_NONCE}""#
                )),
            });
        }
        if !self.authorized(body) {
            return Ok(HttpResponse {
                status: 401,
                body: String::new(),
                www_authenticate: None,
            });
        }
        if body.contains("GetDeviceInformation") {
            ok(DEVICE_INFORMATION)
        } else if body.contains("GetCapabilities") {
            ok(CAPABILITIES_MEDIA)
        } else if body.contains("GetProfiles") {
            ok(self.profiles)
        } else if body.contains("GetStreamUri") && body.contains(">sub<") {
            ok(STREAM_URI_SUB)
        } else if body.contains("GetStreamUri") {
            ok(STREAM_URI_MAIN)
        } else {
            Err(NetError::Unreachable)
        }
    }
}
