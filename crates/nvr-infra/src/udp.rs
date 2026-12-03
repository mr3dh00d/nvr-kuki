//! Transporte de descubrimiento WS-Discovery sobre UDP.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use nvr_domain::discovery::is_lan_address;
use nvr_domain::discovery::lan_ipv4_only;
use nvr_domain::ports::{DiscoveryTransport, NetError, RawReply};

/// Grupo multicast y puerto de WS-Discovery.
pub const WS_DISCOVERY_GROUP: SocketAddrV4 =
    SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 3702);

const MAX_DATAGRAM: usize = 65_535;

/// Direcciones IPv4 privadas de las interfaces del equipo (la selección es `lan_ipv4_only`).
pub fn local_lan_interfaces() -> Vec<Ipv4Addr> {
    let addrs: Vec<IpAddr> = if_addrs::get_if_addrs()
        .map(|interfaces| interfaces.iter().map(if_addrs::Interface::ip).collect())
        .unwrap_or_default();
    lan_ipv4_only(&addrs)
}

/// Envía `Probe` por UDP y recoge las respuestas hasta el plazo.
pub struct UdpDiscoveryTransport {
    interfaces: Vec<Ipv4Addr>,
    destination: SocketAddrV4,
}

impl UdpDiscoveryTransport {
    /// Destino multicast estándar.
    pub fn new(interfaces: Vec<Ipv4Addr>) -> Self {
        Self::with_destination(interfaces, WS_DISCOVERY_GROUP)
    }

    /// Destino inyectable (los tests usan un respondedor unicast en loopback).
    pub fn with_destination(interfaces: Vec<Ipv4Addr>, destination: SocketAddrV4) -> Self {
        UdpDiscoveryTransport {
            interfaces,
            destination,
        }
    }
}

impl DiscoveryTransport for UdpDiscoveryTransport {
    fn probe(
        &self,
        iface: Ipv4Addr,
        message: &str,
        deadline: Duration,
    ) -> Result<Vec<RawReply>, NetError> {
        let to = *self.destination.ip();
        if !(is_lan_address(to) || to.is_loopback() || to == *WS_DISCOVERY_GROUP.ip()) {
            return Err(NetError::OutsideLan);
        }
        let socket = UdpSocket::bind((iface, 0)).map_err(|_| NetError::NetworkDown)?;
        socket
            .send_to(message.as_bytes(), self.destination)
            .map_err(|_| NetError::NetworkDown)?;
        let started = Instant::now();
        let mut replies = Vec::new();
        let mut buf = vec![0u8; MAX_DATAGRAM];
        while let Some(remaining) = deadline.checked_sub(started.elapsed()) {
            if remaining.is_zero() {
                break;
            }
            socket
                .set_read_timeout(Some(remaining))
                .map_err(|_| NetError::NetworkDown)?;
            match socket.recv_from(&mut buf) {
                Ok((len, SocketAddr::V4(from))) => replies.push(RawReply {
                    source: *from.ip(),
                    payload: String::from_utf8_lossy(&buf[..len]).into_owned(),
                }),
                Ok(_) => {}
                Err(_) => break,
            }
        }
        Ok(replies)
    }

    fn local_interfaces(&self) -> Vec<Ipv4Addr> {
        self.interfaces.clone()
    }
}
