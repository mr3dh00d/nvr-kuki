//! Puertos del dominio (contracts/domain-ports.md): los únicos límites externos.
//! `nvr-infra` los implementa y los tests usan dobles en memoria.

use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use crate::camera::{Codec, Credentials, RtspUri};

/// Respuesta cruda recibida por UDP durante el descubrimiento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawReply {
    pub source: Ipv4Addr,
    pub payload: String,
}

/// Respuesta HTTP de un POST SOAP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    /// Cabecera `WWW-Authenticate` de la respuesta, si vino (desafío HTTP Digest).
    pub www_authenticate: Option<String>,
}

/// Unidad de acceso H.264 sin decodificar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessUnit(pub Vec<u8>);

/// Cuadro RGBA decodificado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Fallos de red de bajo nivel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// No hay red local disponible.
    NetworkDown,
    /// Tiempo agotado o conexión rechazada.
    Unreachable,
    /// Destino fuera de la LAN (FR-019).
    OutsideLan,
}

/// Fallos al abrir o leer un flujo de video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamError {
    Unreachable,
    /// La ruta RTSP no existe en la cámara (p. ej. RTSP 404).
    NotFound,
    /// Destino fuera de la LAN (FR-019): ni se intenta conectar.
    OutsideLan,
    CredentialsRejected,
    Timeout,
    UnsupportedCodec,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoError;

/// Red de descubrimiento (UDP multicast).
pub trait DiscoveryTransport {
    fn probe(
        &self,
        iface: Ipv4Addr,
        message: &str,
        deadline: Duration,
    ) -> Result<Vec<RawReply>, NetError>;
    fn local_interfaces(&self) -> Vec<Ipv4Addr>;
}

/// Cliente HTTP para SOAP.
pub trait SoapTransport {
    /// `authorization`: valor de la cabecera `Authorization` (HTTP Digest), si el dominio ya recibió un desafío.
    fn post(
        &self,
        url: &str,
        body: &str,
        authorization: Option<&str>,
        timeout: Duration,
    ) -> Result<HttpResponse, NetError>;
}

/// Transmisión de video de una cámara (RTSP).
pub trait VideoSource {
    fn open(&self, uri: &RtspUri, creds: &Credentials)
        -> Result<Box<dyn VideoStream>, StreamError>;
}

pub trait VideoStream {
    /// Códec real de la pista RTSP abierta.
    fn codec(&self) -> Codec;

    fn next_access_unit(&mut self, timeout: Duration) -> Result<AccessUnit, StreamError>;
}

/// Decodificador: el dominio solo ve cuadros RGBA.
pub trait FrameDecoder {
    fn decode(&mut self, unit: &AccessUnit) -> Result<Option<Frame>, DecodeError>;

    /// Decodifica sin convertir a RGBA: mantiene las dependencias entre cuadros H.264 pero no
    /// entrega imagen (FR-018: cuadros descartados por el fps objetivo).
    fn decode_skipping(&mut self, unit: &AccessUnit) -> Result<(), DecodeError>;
}

/// Crea el decodificador adecuado para un códec (contracts/video-ports.md).
pub trait DecoderFactory {
    /// Error si no hay decodificador para el códec (p. ej. `Codec::Unsupported`).
    fn decoder_for(&self, codec: &Codec) -> Result<Box<dyn FrameDecoder>, DecodeError>;
}

/// Protección de contraseñas en reposo (DPAPI en Windows).
pub trait SecretProtector {
    fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, SecretError>;
    fn unprotect(&self, blob: &[u8]) -> Result<Vec<u8>, SecretError>;
}

/// Sistema de archivos para el almacén.
pub trait ConfigStorage {
    fn read(&self) -> Result<Option<String>, IoError>;
    fn write_atomic(&self, content: &str) -> Result<(), IoError>;
    fn quarantine_corrupt(&self) -> Result<(), IoError>;
}

pub trait Clock {
    fn now(&self) -> Instant;
    /// Hora de pared en segundos Unix (UTC); el digest de ONVIF necesita fecha real.
    fn unix_secs(&self) -> i64;
    fn sleep(&self, d: Duration);
}

/// UUID de MessageID, nonce y jitter: determinista en los tests.
pub trait Rng {
    fn next_u64(&mut self) -> u64;
}

/// Resultado de dominio al hablar con una cámara por ONVIF (contracts/onvif-usage.md §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraError {
    CredentialsRejected,
    Unreachable,
    ProtocolError,
    NoCompatibleStream,
    NetworkDown,
}
