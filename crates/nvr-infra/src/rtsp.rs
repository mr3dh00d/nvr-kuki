//! Cliente RTSP con `retina` sobre `tokio` de 2 hilos de trabajo: TCP interleaved, credenciales por
//! autenticación RTSP (Basic/Digest) y unidades de acceso H.264 en Annex-B para el decodificador.

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use nvr_domain::camera::{Credentials, RtspUri};
use nvr_domain::discovery::url_host_is_local;
use nvr_domain::ports::{AccessUnit, StreamError, VideoSource, VideoStream};
use retina::client::{
    Demuxed, Session, SessionOptions, SetupOptions, TcpTransportOptions, Transport,
};
use retina::codec::{CodecItem, ParametersRef};
use tokio::runtime::Runtime;

/// Plazo para abrir el stream (DESCRIBE, SETUP y PLAY).
const OPEN_TIMEOUT: Duration = Duration::from_secs(8);

const START_CODE: [u8; 4] = [0, 0, 0, 1];

/// Fuente de video RTSP real. Clonarla comparte el mismo runtime de `tokio` (2 hilos de trabajo).
#[derive(Clone)]
pub struct RetinaVideoSource {
    runtime: Arc<Runtime>,
}

impl RetinaVideoSource {
    pub fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("no se pudo crear el runtime de tokio");
        RetinaVideoSource {
            runtime: Arc::new(runtime),
        }
    }
}

impl Default for RetinaVideoSource {
    fn default() -> Self {
        RetinaVideoSource::new()
    }
}

impl VideoSource for RetinaVideoSource {
    fn open(
        &self,
        uri: &RtspUri,
        creds: &Credentials,
    ) -> Result<Box<dyn VideoStream>, StreamError> {
        if !url_host_is_local(uri.as_str()) {
            return Err(StreamError::OutsideLan);
        }
        let options = SessionOptions::default().creds(Some(retina::client::Credentials {
            username: creds.username().to_string(),
            password: creds.password().expose().to_string(),
        }));
        let demuxed = self.runtime.block_on(async {
            tokio::time::timeout(OPEN_TIMEOUT, start(uri.as_str(), options))
                .await
                .unwrap_or(Err(StreamError::Timeout))
        })?;
        Ok(Box::new(RetinaStream {
            runtime: Arc::clone(&self.runtime),
            demuxed: Some(demuxed),
        }))
    }
}

fn open_error(error: &retina::Error) -> StreamError {
    if error.status_code() == Some(401) {
        StreamError::CredentialsRejected
    } else {
        StreamError::Unreachable
    }
}

async fn start(uri: &str, options: SessionOptions) -> Result<Demuxed, StreamError> {
    let url = uri.parse().map_err(|_| StreamError::Unreachable)?;
    let mut session = Session::describe(url, options)
        .await
        .map_err(|e| open_error(&e))?;
    let video = session
        .streams()
        .iter()
        .position(|s| s.media() == "video")
        .ok_or(StreamError::UnsupportedCodec)?;
    if session.streams()[video].encoding_name() != "h264" {
        return Err(StreamError::UnsupportedCodec);
    }
    let setup = SetupOptions::default().transport(Transport::Tcp(TcpTransportOptions::default()));
    session
        .setup(video, setup)
        .await
        .map_err(|e| open_error(&e))?;
    let playing = session
        .play(retina::client::PlayOptions::default())
        .await
        .map_err(|e| open_error(&e))?;
    playing.demuxed().map_err(|e| open_error(&e))
}

struct RetinaStream {
    runtime: Arc<Runtime>,
    /// Siempre `Some` salvo durante `Drop`.
    demuxed: Option<Demuxed>,
}

impl Drop for RetinaStream {
    /// `retina` cierra la sesión con una tarea de `tokio`: hay que soltarla dentro del runtime.
    fn drop(&mut self) {
        let _guard = self.runtime.enter();
        drop(self.demuxed.take());
    }
}

impl VideoStream for RetinaStream {
    fn next_access_unit(&mut self, timeout: Duration) -> Result<AccessUnit, StreamError> {
        let demuxed = self.demuxed.as_mut().ok_or(StreamError::Closed)?;
        let frame = self.runtime.block_on(async {
            tokio::time::timeout(timeout, async {
                loop {
                    match demuxed.next().await {
                        Some(Ok(CodecItem::VideoFrame(frame))) => return Ok(frame),
                        Some(Ok(_)) => continue,
                        Some(Err(_)) | None => return Err(StreamError::Closed),
                    }
                }
            })
            .await
            .unwrap_or(Err(StreamError::Timeout))
        })?;
        let parameters = match demuxed.streams()[frame.stream_id()].parameters() {
            Some(ParametersRef::Video(video)) => Some(video.extra_data().to_vec()),
            _ => None,
        };
        let params = if frame.is_random_access_point() {
            parameters.as_deref().and_then(avcc_parameter_sets)
        } else {
            None
        };
        avc_to_annex_b(params, frame.data())
            .map(AccessUnit)
            .ok_or(StreamError::Closed)
    }
}

/// SPS y PPS de un `AVCDecoderConfigurationRecord` (avcC), cada uno sin código de inicio.
pub fn avcc_parameter_sets(avcc: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut sets = Vec::new();
    let mut pos = 5;
    let sps_count = usize::from(*avcc.get(pos)? & 0x1f);
    pos += 1;
    for _ in 0..sps_count {
        let len = usize::from(u16::from_be_bytes([*avcc.get(pos)?, *avcc.get(pos + 1)?]));
        sets.push(avcc.get(pos + 2..pos + 2 + len)?.to_vec());
        pos += 2 + len;
    }
    let pps_count = usize::from(*avcc.get(pos)?);
    pos += 1;
    for _ in 0..pps_count {
        let len = usize::from(u16::from_be_bytes([*avcc.get(pos)?, *avcc.get(pos + 1)?]));
        sets.push(avcc.get(pos + 2..pos + 2 + len)?.to_vec());
        pos += 2 + len;
    }
    Some(sets)
}

/// Pasa un cuadro con NAL precedidas por su longitud (4 bytes) a Annex-B, con `params` (SPS/PPS)
/// por delante si se dan.
pub fn avc_to_annex_b(params: Option<Vec<Vec<u8>>>, frame: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(frame.len() + 64);
    for set in params.unwrap_or_default() {
        out.extend_from_slice(&START_CODE);
        out.extend_from_slice(&set);
    }
    let mut pos = 0;
    while pos < frame.len() {
        let len = u32::from_be_bytes(frame.get(pos..pos + 4)?.try_into().ok()?) as usize;
        out.extend_from_slice(&START_CODE);
        out.extend_from_slice(frame.get(pos + 4..pos + 4 + len)?);
        pos += 4 + len;
    }
    Some(out)
}
