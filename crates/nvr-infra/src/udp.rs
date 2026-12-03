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
    local_lan_interfaces_from(system_addresses)
}

/// Igual que `local_lan_interfaces`, con el enumerador de direcciones inyectado (los tests no
/// dependen de las interfaces del equipo donde corren).
pub fn local_lan_interfaces_from(enumerate: impl FnOnce() -> Vec<IpAddr>) -> Vec<Ipv4Addr> {
    lan_ipv4_only(&enumerate())
}

/// Todas las direcciones de las interfaces del sistema; vacío si no se pueden leer.
fn system_addresses() -> Vec<IpAddr> {
    if_addrs::get_if_addrs()
        .map(|interfaces| interfaces.iter().map(if_addrs::Interface::ip).collect())
        .unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv6Addr;

    const LAN_A: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 10);
    const LAN_B: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 2);

    #[test]
    fn only_the_lan_addresses_of_the_enumerated_interfaces_are_returned() {
        let addrs = vec![
            IpAddr::V4(LAN_A),
            IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V4(LAN_B),
        ];

        assert_eq!(local_lan_interfaces_from(|| addrs), vec![LAN_A, LAN_B]);
    }

    #[test]
    fn no_interfaces_or_only_public_ones_give_an_empty_list() {
        assert!(local_lan_interfaces_from(Vec::new).is_empty());
        let public = vec![IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))];
        assert!(local_lan_interfaces_from(|| public).is_empty());
    }

    /// Contra las interfaces reales: todo lo que se devuelve es privado y existe en el equipo, y si
    /// el equipo tiene alguna direccion privada la lista no queda vacia (si no, la busqueda
    /// terminaria siempre en "red no disponible").
    #[test]
    fn the_real_enumeration_returns_the_private_addresses_of_this_machine() {
        // Oraculo independiente del codigo bajo prueba: lee las interfaces con `if_addrs` directo.
        let system: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
            .unwrap()
            .iter()
            .filter_map(|interface| match interface.ip() {
                IpAddr::V4(v4) => Some(v4),
                IpAddr::V6(_) => None,
            })
            .collect();

        let found = local_lan_interfaces();

        for addr in &found {
            assert!(addr.is_private() || addr.is_link_local(), "{addr}");
            assert!(system.contains(addr), "{addr} no esta en el equipo");
        }
        if system.iter().any(|a| a.is_private() || a.is_link_local()) {
            assert!(!found.is_empty(), "el equipo tiene una direccion privada");
        }
    }

    #[test]
    fn the_transport_reports_exactly_the_interfaces_it_was_built_with() {
        let ifaces = vec![LAN_A, LAN_B];

        assert_eq!(
            UdpDiscoveryTransport::new(ifaces.clone()).local_interfaces(),
            ifaces
        );
        let destination = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 3702);
        assert_eq!(
            UdpDiscoveryTransport::with_destination(ifaces.clone(), destination).local_interfaces(),
            ifaces
        );
        assert!(UdpDiscoveryTransport::new(Vec::new())
            .local_interfaces()
            .is_empty());
    }
}
