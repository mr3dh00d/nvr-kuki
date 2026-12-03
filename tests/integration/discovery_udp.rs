//! Integración: `UdpDiscoveryTransport` contra un respondedor WS-Discovery falso en loopback.
//!
//! El multicast no es fiable dentro de Docker, así que el destino es inyectable y el respondedor
//! escucha por unicast en 127.0.0.1.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::thread;
use std::time::Duration;

use nvr_domain::ports::DiscoveryTransport;
use nvr_infra::udp::UdpDiscoveryTransport;

const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
const PROBE_MATCHES: &str = include_str!("../fixtures/onvif/probe_matches_named.xml");
const DEADLINE: Duration = Duration::from_millis(400);

/// Responde a cada datagrama recibido con `PROBE_MATCHES`; devuelve su dirección y el hilo.
fn spawn_responder() -> (SocketAddrV4, thread::JoinHandle<String>) {
    let socket = UdpSocket::bind((LOOPBACK, 0)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let addr = match socket.local_addr().unwrap() {
        SocketAddr::V4(v4) => v4,
        SocketAddr::V6(_) => unreachable!(),
    };
    let handle = thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let (len, from) = socket.recv_from(&mut buf).unwrap();
        socket.send_to(PROBE_MATCHES.as_bytes(), from).unwrap();
        String::from_utf8_lossy(&buf[..len]).into_owned()
    });
    (addr, handle)
}

#[test]
fn udp_transport_receives_the_probe_match_from_a_fake_responder() {
    let (responder, handle) = spawn_responder();
    let transport = UdpDiscoveryTransport::with_destination(vec![LOOPBACK], responder);

    let replies = transport
        .probe(LOOPBACK, "PROBE-MESSAGE", DEADLINE)
        .unwrap();

    assert_eq!(replies.len(), 1);
    assert_eq!(handle.join().unwrap(), "PROBE-MESSAGE");
    assert_eq!(replies[0].source, LOOPBACK);
    assert_eq!(replies[0].payload, PROBE_MATCHES);
}
