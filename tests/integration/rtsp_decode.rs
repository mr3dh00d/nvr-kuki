//! Integración: `OpenH264Decoder` y `RetinaVideoSource` con el clip H.264 de prueba.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use nvr_domain::camera::{Credentials, RtspUri};
use nvr_domain::ports::{AccessUnit, FrameDecoder, StreamError, VideoSource};
use nvr_infra::h264::OpenH264Decoder;
use nvr_infra::rtsp::RetinaVideoSource;

const CLIP: &[u8] = include_bytes!("../fixtures/video/clip_640x360.h264");
const CLIP_WIDTH: u32 = 640;
const CLIP_HEIGHT: u32 = 360;

/// Parte el clip Annex-B en unidades de acceso: cada una termina en su NAL de imagen (tipo 1 o 5)
/// y arrastra delante los SPS/PPS que la preceden.
fn access_units(clip: &[u8]) -> Vec<Vec<u8>> {
    let starts: Vec<usize> = (0..clip.len().saturating_sub(3))
        .filter(|&i| clip[i..i + 3] == [0, 0, 1])
        .map(|i| if i > 0 && clip[i - 1] == 0 { i - 1 } else { i })
        .collect();
    let mut units = Vec::new();
    let mut current = Vec::new();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(clip.len());
        let nal = &clip[start..end];
        let header = nal.iter().position(|&b| b == 1).unwrap() + 1;
        current.extend_from_slice(nal);
        if matches!(nal[header] & 0x1f, 1 | 5) {
            units.push(std::mem::take(&mut current));
        }
    }
    units
}

#[test]
fn the_decoder_turns_the_test_clip_into_an_rgba_frame_of_640_by_360() {
    let units = access_units(CLIP);
    let mut decoder = OpenH264Decoder::new().unwrap();

    let frame = decoder
        .decode(&AccessUnit(units[0].clone()))
        .unwrap()
        .expect("el primer cuadro (SPS + PPS + IDR) se decodifica");

    assert_eq!((frame.width, frame.height), (CLIP_WIDTH, CLIP_HEIGHT));
    assert_eq!(frame.rgba.len(), (CLIP_WIDTH * CLIP_HEIGHT * 4) as usize);
    let pixel = |x: usize, y: usize| {
        let i = (y * CLIP_WIDTH as usize + x) * 4;
        &frame.rgba[i..i + 4]
    };
    let square = pixel(90, 180);
    assert!(
        square[0] > 180 && square[1] < 100 && square[2] < 100,
        "cuadrado rojo: {square:?}"
    );
    assert_eq!(square[3], 255);
}

pub(crate) const USER: &str = "admin";
pub(crate) const PASSWORD: &str = "clave-Secreta";
pub(crate) const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// NAL del clip sin su código de inicio.
pub(crate) fn nals(clip: &[u8]) -> Vec<&[u8]> {
    let starts: Vec<usize> = (0..clip.len().saturating_sub(3))
        .filter(|&i| clip[i..i + 3] == [0, 0, 1])
        .collect();
    starts
        .iter()
        .enumerate()
        .map(|(n, &start)| {
            let end = starts.get(n + 1).map_or(clip.len(), |&next| next);
            let mut nal = &clip[start + 3..end];
            while nal.last() == Some(&0) {
                nal = &nal[..nal.len() - 1];
            }
            nal
        })
        .collect()
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, &b)| acc | u32::from(b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
        }
        out.extend(std::iter::repeat('=').take(3 - chunk.len()));
    }
    out
}

/// Lee una solicitud RTSP: línea inicial y cabeceras.
pub(crate) fn read_request(
    reader: &mut BufReader<TcpStream>,
) -> Option<(String, Vec<(String, String)>)> {
    let mut first = String::new();
    if reader.read_line(&mut first).ok()? == 0 {
        return None;
    }
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
    }
    Some((first.trim_end().to_string(), headers))
}

/// Servidor RTSP falso: pide autenticación Basic, describe el clip por SDP y lo entrega por TCP
/// interleaved (un paquete RTP por NAL). Devuelve la URL (sin credenciales) y el hilo.
///
/// Con `in_band` en `false` el flujo RTP no lleva los SPS/PPS: solo viajan fuera de banda (en el
/// SDP, `sprop-parameter-sets`), como en las camaras que los anuncian solo ahi.
fn spawn_rtsp_server(in_band: bool) -> (String, thread::JoinHandle<()>) {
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
            let method = request.split(' ').next().unwrap();
            match method {
                "DESCRIBE" => {
                    let sdp = format!(
                        "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=Fake\r\nt=0 0\r\n\
                         m=video 0 RTP/AVP 96\r\nc=IN IP4 0.0.0.0\r\na=rtpmap:96 H264/90000\r\n\
                         a=fmtp:96 packetization-mode=1;profile-level-id={:02X}{:02X}{:02X};\
                         sprop-parameter-sets={},{}\r\na=control:trackID=0\r\n",
                        nals[0][1],
                        nals[0][2],
                        nals[0][3],
                        base64(nals[0]),
                        base64(nals[1]),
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
                    let extra = "Session: 12345678\r\n";
                    writer
                        .write_all(reply("200 OK", extra, "").as_bytes())
                        .unwrap();
                    send_clip(&mut writer, &nals, in_band);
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

/// Un paquete RTP interleaved por NAL; el marcador va en la última NAL de cada imagen.
fn send_clip(writer: &mut TcpStream, nals: &[&[u8]], in_band: bool) {
    let (mut seq, mut picture) = (0u16, 0u32);
    for nal in nals {
        let kind = nal[0] & 0x1f;
        if !in_band && matches!(kind, 7 | 8) {
            continue;
        }
        let ends_picture = matches!(kind, 1 | 5);
        let mut packet = vec![0x80, 96 | if ends_picture { 0x80 } else { 0 }];
        packet.extend_from_slice(&seq.to_be_bytes());
        packet.extend_from_slice(&(picture * 9_000).to_be_bytes());
        packet.extend_from_slice(&0x1234_5678u32.to_be_bytes());
        packet.extend_from_slice(nal);
        let mut framed = vec![b'$', 0];
        framed.extend_from_slice(&(packet.len() as u16).to_be_bytes());
        framed.extend_from_slice(&packet);
        writer.write_all(&framed).unwrap();
        seq += 1;
        if ends_picture {
            picture += 1;
        }
    }
    writer.flush().unwrap();
}

fn credentials() -> Credentials {
    Credentials::new(USER, PASSWORD).unwrap()
}

#[test]
fn the_rtsp_source_delivers_the_access_units_of_the_fake_server() {
    let (url, server) = spawn_rtsp_server(true);
    let source = RetinaVideoSource::new();

    let mut stream = source
        .open(&RtspUri::parse(&url).unwrap(), &credentials())
        .expect("abre el stream con las credenciales por autenticación RTSP");
    let units: Vec<AccessUnit> = (0..10)
        .map(|_| stream.next_access_unit(READ_TIMEOUT).unwrap())
        .collect();

    assert_eq!(units.len(), access_units(CLIP).len());
    assert_eq!(
        &units[0].0[..5],
        &[0, 0, 0, 1, 0x67],
        "el primero empieza con el SPS"
    );
    let mut decoder = OpenH264Decoder::new().unwrap();
    let frames = units
        .iter()
        .filter_map(|unit| decoder.decode(unit).unwrap())
        .count();
    assert_eq!(frames, 10);
    drop(stream);
    drop(source);
    let _ = server.join();
}

#[test]
fn parameter_sets_announced_only_in_the_sdp_still_give_decodable_video() {
    let (url, server) = spawn_rtsp_server(false);
    let source = RetinaVideoSource::new();

    let mut stream = source
        .open(&RtspUri::parse(&url).unwrap(), &credentials())
        .expect("abre el stream");
    let units: Vec<AccessUnit> = (0..10)
        .map(|_| stream.next_access_unit(READ_TIMEOUT).unwrap())
        .collect();

    // El servidor no mando SPS/PPS por RTP: los puso el adaptador desde el SDP, antes del IDR.
    let sps_and_pps_then_idr = [
        &[0, 0, 0, 1][..],
        nals(CLIP)[0],
        &[0, 0, 0, 1][..],
        nals(CLIP)[1],
        &[0, 0, 0, 1, 0x65][..],
    ]
    .concat();
    assert_eq!(
        &units[0].0[..sps_and_pps_then_idr.len()],
        sps_and_pps_then_idr
    );
    let mut decoder = OpenH264Decoder::new().unwrap();
    let frames = units
        .iter()
        .filter_map(|unit| decoder.decode(unit).unwrap())
        .count();
    assert_eq!(frames, 10);
    drop(stream);
    drop(source);
    let _ = server.join();
}

#[test]
fn the_rtsp_source_reports_rejected_credentials() {
    let (url, server) = spawn_rtsp_server(true);
    let source = RetinaVideoSource::new();
    let wrong = Credentials::new(USER, "otra-clave").unwrap();

    let result = source.open(&RtspUri::parse(&url).unwrap(), &wrong);

    assert!(matches!(result, Err(StreamError::CredentialsRejected)));
    drop(source);
    let _ = server.join();
}

/// Servidor RTSP falso que responde a todo con `status` (p. ej. `404 Not Found`).
fn spawn_status_server(status: &'static str) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let url = format!("rtsp://{}/no-existe", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(READ_TIMEOUT)).unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        while let Some((_, headers)) = read_request(&mut reader) {
            let cseq = headers
                .iter()
                .find(|(n, _)| n == "cseq")
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            let reply = format!("RTSP/1.0 {status}\r\nCSeq: {cseq}\r\nContent-Length: 0\r\n\r\n");
            writer.write_all(reply.as_bytes()).unwrap();
        }
    });
    (url, handle)
}

#[test]
fn the_rtsp_source_reports_a_missing_path_as_not_found() {
    let (url, server) = spawn_status_server("404 Not Found");
    let source = RetinaVideoSource::new();
    let creds = Credentials::new(USER, PASSWORD).unwrap();

    let result = source.open(&RtspUri::parse(&url).unwrap(), &creds);

    assert!(matches!(result, Err(StreamError::NotFound)));
    drop(source);
    let _ = server.join();
}

#[test]
fn the_rtsp_source_keeps_other_server_errors_as_unreachable() {
    let (url, server) = spawn_status_server("503 Service Unavailable");
    let source = RetinaVideoSource::new();
    let creds = Credentials::new(USER, PASSWORD).unwrap();

    let result = source.open(&RtspUri::parse(&url).unwrap(), &creds);

    assert!(matches!(result, Err(StreamError::Unreachable)));
    drop(source);
    let _ = server.join();
}

#[test]
fn skipping_decodes_keeps_the_inter_frame_references_so_the_last_frame_is_identical() {
    let units: Vec<AccessUnit> = access_units(CLIP).into_iter().map(AccessUnit).collect();
    let (last, earlier) = units.split_last().unwrap();
    let mut full = OpenH264Decoder::new().unwrap();
    let expected = earlier
        .iter()
        .map(|unit| full.decode(unit).unwrap())
        .last()
        .and_then(|_| full.decode(last).unwrap())
        .expect("el ultimo cuadro se decodifica");

    let mut skipping = OpenH264Decoder::new().unwrap();
    for unit in earlier {
        skipping.decode_skipping(unit).unwrap();
    }
    let actual = skipping.decode(last).unwrap().expect("el ultimo cuadro");

    assert_eq!(actual, expected);
}
