//! Integración: `HttpSoapTransport` contra un servidor HTTP falso en loopback.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::thread;
use std::time::{Duration, Instant};

use nvr_domain::ports::{NetError, SoapTransport};
use nvr_infra::http::HttpSoapTransport;

const BODY: &str = "<s:Envelope><s:Body><tds:GetDeviceInformation/></s:Body></s:Envelope>";
const TIMEOUT: Duration = Duration::from_millis(300);

/// Servidor que lee la solicitud y luego ejecuta `respond` con el socket.
/// Devuelve la URL y el hilo, que entrega la solicitud recibida.
fn spawn_server(
    respond: impl FnOnce(&mut std::net::TcpStream) + Send + 'static,
) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let url = format!(
        "http://{}/onvif/device_service",
        listener.local_addr().unwrap()
    );
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0u8; 1024];
        while !String::from_utf8_lossy(&request).contains(BODY) {
            let read = stream.read(&mut chunk).unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        respond(&mut stream);
        String::from_utf8_lossy(&request).into_owned()
    });
    (url, handle)
}

fn http_reply(status_line: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/soap+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn http_transport_returns_the_401_status_of_the_fake_server() {
    let (url, server) = spawn_server(|stream| {
        stream
            .write_all(http_reply("401 Unauthorized", "").as_bytes())
            .unwrap();
    });

    let response = HttpSoapTransport::new()
        .post(&url, BODY, None, TIMEOUT)
        .unwrap();

    assert_eq!(response.status, 401);
    let request = server.join().unwrap();
    assert!(
        request.starts_with("POST /onvif/device_service"),
        "{request}"
    );
}

#[test]
fn http_transport_returns_status_and_body_of_a_valid_response() {
    const REPLY: &str = "<s:Envelope><s:Body/></s:Envelope>";
    let (url, server) = spawn_server(|stream| {
        stream
            .write_all(http_reply("200 OK", REPLY).as_bytes())
            .unwrap();
    });

    let response = HttpSoapTransport::new()
        .post(&url, BODY, None, TIMEOUT)
        .unwrap();

    assert_eq!((response.status, response.body.as_str()), (200, REPLY));
    server.join().unwrap();
}

#[test]
fn http_transport_times_out_when_the_server_does_not_answer() {
    let (url, server) = spawn_server(|_stream| thread::sleep(Duration::from_millis(1500)));
    let started = Instant::now();

    let result = HttpSoapTransport::new().post(&url, BODY, None, TIMEOUT);

    assert_eq!(result, Err(NetError::Unreachable));
    assert!(
        started.elapsed() < Duration::from_millis(1200),
        "{:?}",
        started.elapsed()
    );
    server.join().unwrap();
}

#[test]
fn http_transport_sends_the_authorization_header_and_returns_the_www_authenticate_of_a_401() {
    const CHALLENGE: &str = r#"Digest realm="cam", nonce="abc123", qop="auth""#;
    let (url, server) = spawn_server(|stream| {
        let reply = format!(
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: {CHALLENGE}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(reply.as_bytes()).unwrap();
    });

    let response = HttpSoapTransport::new()
        .post(&url, BODY, Some(r#"Digest username="admin""#), TIMEOUT)
        .unwrap();

    assert_eq!(response.status, 401);
    assert_eq!(response.www_authenticate.as_deref(), Some(CHALLENGE));
    let request = server.join().unwrap().to_ascii_lowercase();
    assert!(
        request.contains("authorization: digest username=\"admin\""),
        "{request}"
    );
}

#[test]
fn http_transport_sends_no_authorization_header_when_none_is_given() {
    let (url, server) = spawn_server(|stream| {
        stream
            .write_all(http_reply("200 OK", "<a/>").as_bytes())
            .unwrap();
    });

    let response = HttpSoapTransport::new()
        .post(&url, BODY, None, TIMEOUT)
        .unwrap();

    assert_eq!(response.www_authenticate, None);
    let request = server.join().unwrap().to_ascii_lowercase();
    assert!(!request.contains("authorization"), "{request}");
}
