//! Cliente RTSP con `retina` sobre `tokio` de 2 hilos de trabajo: TCP interleaved, credenciales por
//! autenticación RTSP (Basic/Digest) y unidades de acceso H.264 en Annex-B para el decodificador.

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use nvr_domain::camera::{Codec, Credentials, RtspUri};
use nvr_domain::discovery::url_host_is_local;
use nvr_domain::h265_rtp::H265Depacketizer;
use nvr_domain::ports::{AccessUnit, StreamError, VideoSource, VideoStream};
use retina::client::{
    Demuxed, PacketItem, Playing, Session, SessionOptions, SetupOptions, TcpTransportOptions,
    Transport,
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
        let source = self.runtime.block_on(async {
            tokio::time::timeout(OPEN_TIMEOUT, start(uri.as_str(), options))
                .await
                .unwrap_or(Err(StreamError::Timeout))
        })?;
        Ok(Box::new(RetinaStream {
            runtime: Arc::clone(&self.runtime),
            source: Some(source),
        }))
    }
}

fn open_error(error: &retina::Error) -> StreamError {
    match error.status_code() {
        Some(401) => StreamError::CredentialsRejected,
        Some(400..=499) => StreamError::NotFound,
        _ => StreamError::Unreachable,
    }
}

/// Pista abierta: H.264 lo despaqueta `retina`; H.265 llega como RTP crudo para nuestro despaquetizador
/// (`retina` 0.4 no lo soporta).
enum Source {
    H264(Demuxed),
    H265 {
        session: Pin<Box<Session<Playing>>>,
        depacketizer: H265Depacketizer,
        ready: VecDeque<AccessUnit>,
    },
}

async fn start(uri: &str, options: SessionOptions) -> Result<Source, StreamError> {
    let url = uri.parse().map_err(|_| StreamError::Unreachable)?;
    let mut session = Session::describe(url, options)
        .await
        .map_err(|e| open_error(&e))?;
    let video = session
        .streams()
        .iter()
        .position(|s| s.media() == "video")
        .ok_or(StreamError::UnsupportedCodec)?;
    let h265 = match session.streams()[video].encoding_name() {
        "h264" => false,
        "h265" => true,
        _ => return Err(StreamError::UnsupportedCodec),
    };
    let setup = SetupOptions::default().transport(Transport::Tcp(TcpTransportOptions::default()));
    session
        .setup(video, setup)
        .await
        .map_err(|e| open_error(&e))?;
    let playing = session
        .play(retina::client::PlayOptions::default())
        .await
        .map_err(|e| open_error(&e))?;
    if h265 {
        return Ok(Source::H265 {
            session: Box::pin(playing),
            depacketizer: H265Depacketizer::new(),
            ready: VecDeque::new(),
        });
    }
    playing
        .demuxed()
        .map(Source::H264)
        .map_err(|e| open_error(&e))
}

struct RetinaStream {
    runtime: Arc<Runtime>,
    /// Siempre `Some` salvo durante `Drop`.
    source: Option<Source>,
}

impl Drop for RetinaStream {
    /// `retina` cierra la sesión con una tarea de `tokio`: hay que soltarla dentro del runtime.
    fn drop(&mut self) {
        let _guard = self.runtime.enter();
        drop(self.source.take());
    }
}

impl VideoStream for RetinaStream {
    fn codec(&self) -> Codec {
        match self.source {
            Some(Source::H265 { .. }) => Codec::H265,
            _ => Codec::H264,
        }
    }

    fn next_access_unit(&mut self, timeout: Duration) -> Result<AccessUnit, StreamError> {
        match self.source.as_mut().ok_or(StreamError::Closed)? {
            Source::H264(demuxed) => next_h264(&self.runtime, demuxed, timeout),
            Source::H265 {
                session,
                depacketizer,
                ready,
            } => next_h265(&self.runtime, session, depacketizer, ready, timeout),
        }
    }
}

fn next_h265(
    runtime: &Runtime,
    session: &mut Pin<Box<Session<Playing>>>,
    depacketizer: &mut H265Depacketizer,
    ready: &mut VecDeque<AccessUnit>,
    timeout: Duration,
) -> Result<AccessUnit, StreamError> {
    runtime.block_on(async {
        tokio::time::timeout(timeout, async {
            loop {
                if let Some(unit) = ready.pop_front() {
                    return Ok(unit);
                }
                match session.next().await {
                    Some(Ok(PacketItem::Rtp(packet))) => ready.extend(depacketizer.push(
                        packet.sequence_number(),
                        packet.timestamp().timestamp() as u32,
                        packet.mark(),
                        packet.payload(),
                    )),
                    Some(Ok(_)) => continue,
                    Some(Err(_)) | None => return Err(StreamError::Closed),
                }
            }
        })
        .await
        .unwrap_or(Err(StreamError::Timeout))
    })
}

fn next_h264(
    runtime: &Runtime,
    demuxed: &mut Demuxed,
    timeout: Duration,
) -> Result<AccessUnit, StreamError> {
    let frame = runtime.block_on(async {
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

#[cfg(test)]
mod tests {
    use super::*;

    const SPS_A: [u8; 3] = [0x67, 0x42, 0x00];
    const SPS_B: [u8; 5] = [0x67, 0x4d, 0x40, 0x1f, 0x96];
    const PPS: [u8; 3] = [0x68, 0xce, 0x3c];
    const PPS_B: [u8; 4] = [0x68, 0xee, 0x3c, 0x80];

    /// `AVCDecoderConfigurationRecord` con los SPS y PPS dados. Los 3 bits altos del contador de
    /// SPS van en 1, como en la norma (0xE0 | n).
    fn avcc(sps: &[&[u8]], pps: &[&[u8]]) -> Vec<u8> {
        let mut out = vec![1, 0x42, 0x00, 0x1f, 0xff, 0xe0 | sps.len() as u8];
        for set in sps {
            out.extend_from_slice(&(set.len() as u16).to_be_bytes());
            out.extend_from_slice(set);
        }
        out.push(pps.len() as u8);
        for set in pps {
            out.extend_from_slice(&(set.len() as u16).to_be_bytes());
            out.extend_from_slice(set);
        }
        out
    }

    #[test]
    fn an_avcc_with_one_sps_and_one_pps_yields_both_in_order() {
        let sets = avcc_parameter_sets(&avcc(&[&SPS_A], &[&PPS]));

        assert_eq!(sets, Some(vec![SPS_A.to_vec(), PPS.to_vec()]));
    }

    #[test]
    fn an_avcc_with_two_sps_yields_both_before_the_pps() {
        let sets = avcc_parameter_sets(&avcc(&[&SPS_A, &SPS_B], &[&PPS]));

        assert_eq!(
            sets,
            Some(vec![SPS_A.to_vec(), SPS_B.to_vec(), PPS.to_vec()])
        );
    }

    #[test]
    fn an_avcc_with_two_pps_yields_both_after_the_sps() {
        let sets = avcc_parameter_sets(&avcc(&[&SPS_A], &[&PPS, &PPS_B]));

        assert_eq!(
            sets,
            Some(vec![SPS_A.to_vec(), PPS.to_vec(), PPS_B.to_vec()])
        );
    }

    #[test]
    fn an_avcc_without_parameter_sets_yields_an_empty_list() {
        assert_eq!(avcc_parameter_sets(&avcc(&[], &[])), Some(Vec::new()));
    }

    #[test]
    fn a_truncated_avcc_yields_none_at_every_cut_point() {
        let full = avcc(&[&SPS_A, &SPS_B], &[&PPS]);

        for cut in 0..full.len() {
            assert_eq!(avcc_parameter_sets(&full[..cut]), None, "cortado en {cut}");
        }
    }

    #[test]
    fn annex_b_puts_each_parameter_set_and_each_nal_behind_a_start_code() {
        let frame = [&[0, 0, 0, 2, 0x65, 0x88][..], &[0, 0, 0, 1, 0x41][..]].concat();

        let out = avc_to_annex_b(Some(vec![SPS_A.to_vec(), PPS.to_vec()]), &frame);

        let expected = [
            &[0, 0, 0, 1, 0x67, 0x42, 0x00][..],
            &[0, 0, 0, 1, 0x68, 0xce, 0x3c][..],
            &[0, 0, 0, 1, 0x65, 0x88][..],
            &[0, 0, 0, 1, 0x41][..],
        ]
        .concat();
        assert_eq!(out, Some(expected));
    }

    #[test]
    fn a_frame_whose_nal_length_overruns_the_data_is_rejected() {
        assert_eq!(avc_to_annex_b(None, &[0, 0, 0, 9, 0x65]), None);
        assert_eq!(avc_to_annex_b(None, &[0, 0, 0]), None);
    }
}
