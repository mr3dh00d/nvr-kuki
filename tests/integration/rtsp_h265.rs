//! Integración: `RetinaVideoSource` con pistas H.265 (RTP según RFC 7798) y `De265Decoder`.

use std::io::{BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;

use nvr_domain::camera::{Codec, Credentials, RtspUri};
use nvr_domain::ports::{AccessUnit, FrameDecoder, StreamError, VideoSource};
use nvr_infra::h265::De265Decoder;
use nvr_infra::rtsp::RetinaVideoSource;

use super::rtsp_decode::{base64, nals, read_request, PASSWORD, READ_TIMEOUT, USER};

const CLIP: &[u8] = include_bytes!("../fixtures/video/clip_320x180.h265");
/// Payload máximo por paquete RTP antes de fragmentar en FU.
const MAX_PAYLOAD: usize = 1200;

fn credentials() -> Credentials {
    Credentials::new(USER, PASSWORD).unwrap()
}

fn write_rtp(writer: &mut TcpStream, seq: u16, ts: u32, marker: bool, payload: &[u8]) {
    let mut packet = vec![0x80, 96 | if marker { 0x80 } else { 0 }];
    packet.extend_from_slice(&seq.to_be_bytes());
    packet.extend_from_slice(&ts.to_be_bytes());
    packet.extend_from_slice(&0x1234_5678u32.to_be_bytes());
    packet.extend_from_slice(payload);
    let mut framed = vec![b'$', 0];
    framed.extend_from_slice(&(packet.len() as u16).to_be_bytes());
    framed.extend_from_slice(&packet);
    writer.write_all(&framed).unwrap();
}

/// NAL únicas, o FU si exceden `MAX_PAYLOAD`; marker en la última NAL de cada imagen (tipos 0-31).
fn send_clip(writer: &mut TcpStream, nals: &[&[u8]]) {
    let (mut seq, mut picture) = (0u16, 0u32);
    for nal in nals {
        let kind = (nal[0] >> 1) & 0x3f;
        let ends_picture = kind < 32;
        let ts = picture * 6_000;
        if nal.len() <= MAX_PAYLOAD {
            write_rtp(writer, seq, ts, ends_picture, nal);
            seq = seq.wrapping_add(1);
        } else {
            let chunks: Vec<&[u8]> = nal[2..].chunks(MAX_PAYLOAD - 3).collect();
            for (i, chunk) in chunks.iter().enumerate() {
                let (first, last) = (i == 0, i == chunks.len() - 1);
                let mut payload = vec![(nal[0] & 0x81) | (49 << 1), nal[1]];
                payload.push(u8::from(first) << 7 | u8::from(last) << 6 | kind);
                payload.extend_from_slice(chunk);
                write_rtp(writer, seq, ts, last && ends_picture, &payload);
                seq = seq.wrapping_add(1);
            }
        }
        if ends_picture {
            picture += 1;
        }
    }
    writer.flush().unwrap();
}

/// Servidor RTSP falso (auth Basic, TCP interleaved). `rtpmap` es la línea `a=rtpmap` del SDP;
/// con `send_h265` entrega el clip tras PLAY.
fn spawn_server(rtpmap: &'static str, send_h265: bool) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let base = format!("rtsp://{}/camera", listener.local_addr().unwrap());
    let url = base.clone();
    let handle = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(READ_TIMEOUT)).unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let expected = format!("Basic {}", base64(format!("{USER}:{PASSWORD}").as_bytes()));
        let nals = nals(CLIP);
        while let Some((request, headers)) = read_request(&mut reader) {
            let header = |name: &str| {
                headers
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, v)| v.clone())
            };
            let cseq = header("cseq").unwrap_or_default();
            let reply = |status: &str, extra: &str, body: &str| {
                format!(
                    "RTSP/1.0 {status}\r\nCSeq: {cseq}\r\n{extra}Content-Length: {}\r\n\r\n{body}",
                    body.len()
                )
            };
            if header("authorization").as_deref() != Some(expected.as_str()) {
                let challenge = "WWW-Authenticate: Basic realm=\"fake\"\r\n";
                writer
                    .write_all(reply("401 Unauthorized", challenge, "").as_bytes())
                    .unwrap();
                continue;
            }
            match request.split(' ').next().unwrap() {
                "DESCRIBE" => {
                    let sdp = format!(
                        "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=Fake\r\nt=0 0\r\n\
                         m=video 0 RTP/AVP 96\r\nc=IN IP4 0.0.0.0\r\n{rtpmap}\r\n\
                         a=control:trackID=0\r\n"
                    );
                    let extra =
                        format!("Content-Type: application/sdp\r\nContent-Base: {base}/\r\n");
                    writer
                        .write_all(reply("200 OK", &extra, &sdp).as_bytes())
                        .unwrap();
                }
                "SETUP" => {
                    let extra = "Transport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n\
                                 Session: 12345678;timeout=60\r\n";
                    writer
                        .write_all(reply("200 OK", extra, "").as_bytes())
                        .unwrap();
                }
                "PLAY" => {
                    writer
                        .write_all(reply("200 OK", "Session: 12345678\r\n", "").as_bytes())
                        .unwrap();
                    if send_h265 {
                        send_clip(&mut writer, &nals);
                    }
                }
                _ => {
                    writer
                        .write_all(reply("200 OK", "", "").as_bytes())
                        .unwrap();
                }
            }
        }
    });
    (url, handle)
}

#[test]
fn an_h265_track_opens_reports_h265_and_decodes_with_libde265() {
    let (url, server) = spawn_server("a=rtpmap:96 H265/90000", true);
    let source = RetinaVideoSource::new();

    let mut stream = source
        .open(&RtspUri::parse(&url).unwrap(), &credentials())
        .expect("abre la pista H.265");
    assert_eq!(stream.codec(), Codec::H265);
    let units: Vec<AccessUnit> = (0..10)
        .map(|_| stream.next_access_unit(READ_TIMEOUT).unwrap())
        .collect();

    assert_eq!(
        &units[0].0[..5],
        &[0, 0, 0, 1, 0x40],
        "el primero empieza con el VPS"
    );
    let mut decoder = De265Decoder::new().unwrap();
    let frames: Vec<_> = units
        .iter()
        .filter_map(|unit| decoder.decode(unit).unwrap())
        .collect();
    assert!(!frames.is_empty(), "se esperaba al menos un cuadro");
    assert!(frames.iter().all(|f| (f.width, f.height) == (320, 180)));
    drop(stream);
    drop(source);
    let _ = server.join();
}

#[test]
fn a_track_that_is_neither_h264_nor_h265_is_unsupported() {
    let (url, server) = spawn_server("a=rtpmap:96 VP8/90000", false);
    let source = RetinaVideoSource::new();

    let result = source.open(&RtspUri::parse(&url).unwrap(), &credentials());

    assert!(matches!(result, Err(StreamError::UnsupportedCodec)));
    drop(source);
    let _ = server.join();
}
