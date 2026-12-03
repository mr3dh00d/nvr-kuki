//! Descubrimiento de cámaras: reglas puras sobre direcciones y respuestas.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::camera::DeviceId;
use crate::ports::{DiscoveryTransport, RawReply, Rng};
use crate::xml::element_texts;

/// Cámara encontrada en la LAN (no se persiste).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredCamera {
    pub device_id: DeviceId,
    pub display_name: String,
    pub address: Ipv4Addr,
    pub service_url: String,
    pub already_saved: bool,
}

/// Resultado de una búsqueda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryOutcome {
    Found(Vec<DiscoveredCamera>),
    NoCameras,
    Cancelled,
    NetworkDown,
}

/// Avance: `sent` sondeos enviados de `total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryProgress {
    pub sent: usize,
    pub total: usize,
}

/// Motivo por el que se descarta una respuesta de descubrimiento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyError {
    Malformed,
    NoLanService,
    SourceOutsideLan,
}

/// Convierte una respuesta `ProbeMatches` en una cámara.
pub fn parse_reply(reply: &RawReply) -> Result<DiscoveredCamera, ReplyError> {
    if !is_lan_address(reply.source) {
        return Err(ReplyError::SourceOutsideLan);
    }
    let fields = element_texts(&reply.payload).map_err(|_| ReplyError::Malformed)?;
    let find = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, text)| text.as_str())
    };
    let id = find("Address").ok_or(ReplyError::Malformed)?;
    let (service_url, address) = find("XAddrs")
        .and_then(first_lan_service)
        .ok_or(ReplyError::NoLanService)?;
    Ok(DiscoveredCamera {
        device_id: DeviceId(id.trim().to_string()),
        display_name: find("Scopes")
            .and_then(name_from_scopes)
            .unwrap_or_else(|| format!("Cámara {address}")),
        address,
        service_url,
        already_saved: false,
    })
}

/// Por qué no se acepta una dirección escrita por el usuario (FR-020).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressError {
    Invalid,
    OutsideLan,
}

/// Cámara a partir de una dirección escrita (`A.B.C.D[:puerto]`); no toca la red.
pub fn camera_from_address(
    input: &str,
    saved: &[(DeviceId, String)],
) -> Result<DiscoveredCamera, AddressError> {
    let (host, port) = match input.trim().split_once(':') {
        Some((host, port)) => (
            host,
            port.parse::<u16>().map_err(|_| AddressError::Invalid)?,
        ),
        None => (input.trim(), 80),
    };
    if port == 0 {
        return Err(AddressError::Invalid);
    }
    let address: Ipv4Addr = host.parse().map_err(|_| AddressError::Invalid)?;
    if !is_lan_address(address) {
        return Err(AddressError::OutsideLan);
    }
    let device_id = DeviceId(format!("manual:{address}:{port}"));
    let address_text = address.to_string();
    let already_saved = saved
        .iter()
        .any(|(id, url)| *id == device_id || url_host(url) == Some(address_text.as_str()));
    let authority = if port == 80 {
        address.to_string()
    } else {
        format!("{address}:{port}")
    };
    Ok(DiscoveredCamera {
        device_id,
        display_name: format!("Cámara {address}"),
        address,
        service_url: format!("http://{authority}/onvif/device_service"),
        already_saved,
    })
}

/// Host de una URL `esquema://host[:puerto]/…`.
pub(crate) fn url_host(url: &str) -> Option<&str> {
    url.split_once("://")?.1.split(['/', ':']).next()
}

/// Primera URL de `XAddrs` cuyo host es una IPv4 de la LAN.
pub(crate) fn first_lan_service(xaddrs: &str) -> Option<(String, Ipv4Addr)> {
    xaddrs.split_whitespace().find_map(|url| {
        let host = url.split_once("://")?.1.split(['/', ':']).next()?;
        let ip: Ipv4Addr = host.parse().ok()?;
        is_lan_address(ip).then(|| (url.to_string(), ip))
    })
}

const NAME_SCOPE: &str = "onvif://www.onvif.org/name/";

/// Nombre del scope `onvif://www.onvif.org/name/…`, decodificado de URL.
fn name_from_scopes(scopes: &str) -> Option<String> {
    scopes
        .split_whitespace()
        .find_map(|scope| scope.strip_prefix(NAME_SCOPE))
        .map(percent_decode)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Cámaras válidas de un lote de respuestas, sin duplicados.
pub fn cameras_from_replies(replies: &[RawReply], saved: &[DeviceId]) -> Vec<DiscoveredCamera> {
    let mut cameras: Vec<DiscoveredCamera> = Vec::new();
    for mut camera in replies.iter().filter_map(|r| parse_reply(r).ok()) {
        camera.already_saved = saved.contains(&camera.device_id);
        if !cameras.iter().any(|c| c.device_id == camera.device_id) {
            cameras.push(camera);
        }
    }
    cameras
}

/// Mensaje `Probe` de WS-Discovery para cámaras ONVIF.
pub fn build_probe(rng: &mut dyn Rng) -> String {
    let message_id = uuid_v4(rng);
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<e:Envelope xmlns:e="http://www.w3.org/2003/05/soap-envelope" "#,
            r#"xmlns:w="http://schemas.xmlsoap.org/ws/2004/08/addressing" "#,
            r#"xmlns:d="http://schemas.xmlsoap.org/ws/2005/04/discovery" "#,
            r#"xmlns:dn="http://www.onvif.org/ver10/network/wsdl">"#,
            "<e:Header>",
            "<w:MessageID>urn:uuid:{}</w:MessageID>",
            "<w:To>urn:schemas-xmlsoap-org:ws:2005:04:discovery</w:To>",
            "<w:Action>http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</w:Action>",
            "</e:Header>",
            "<e:Body><d:Probe><d:Types>dn:NetworkVideoTransmitter</d:Types></d:Probe></e:Body>",
            "</e:Envelope>"
        ),
        message_id
    )
}

/// UUID versión 4 a partir de 128 bits del `Rng`.
fn uuid_v4(rng: &mut dyn Rng) -> String {
    let high = rng.next_u64();
    let low = rng.next_u64();
    format!(
        "{:08x}-{:04x}-4{:03x}-{:x}{:03x}-{:012x}",
        high >> 32,
        (high >> 16) & 0xffff,
        high & 0x0fff,
        8 | ((low >> 60) & 0x3),
        (low >> 48) & 0x0fff,
        low & 0xffff_ffff_ffff
    )
}

/// Sondeos por interfaz.
const ATTEMPTS: usize = 3;
/// Espera tras cada sondeo: la ventana total de 5 s (contracts/onvif-usage.md §1) repartida entre los intentos.
const ATTEMPT_WINDOW: Duration = Duration::from_millis(5_000 / ATTEMPTS as u64);

/// Busca cámaras ONVIF en la LAN.
pub fn discover_cameras(
    transport: &dyn DiscoveryTransport,
    rng: &mut dyn Rng,
    saved: &[DeviceId],
    progress: &mut dyn FnMut(DiscoveryProgress),
    cancel: &AtomicBool,
) -> DiscoveryOutcome {
    let interfaces: Vec<Ipv4Addr> = transport
        .local_interfaces()
        .into_iter()
        .filter(|iface| is_lan_address(*iface))
        .collect();
    if interfaces.is_empty() {
        return DiscoveryOutcome::NetworkDown;
    }
    let total = interfaces.len() * ATTEMPTS;
    let mut sent = 0;
    let mut delivered = false;
    let mut replies = Vec::new();
    for _ in 0..ATTEMPTS {
        for iface in &interfaces {
            if cancel.load(Ordering::SeqCst) {
                return DiscoveryOutcome::Cancelled;
            }
            if let Ok(received) = transport.probe(*iface, &build_probe(rng), ATTEMPT_WINDOW) {
                delivered = true;
                replies.extend(received);
            }
            sent += 1;
            progress(DiscoveryProgress { sent, total });
        }
    }
    if !delivered {
        return DiscoveryOutcome::NetworkDown;
    }
    let cameras = cameras_from_replies(&replies, saved);
    if cameras.is_empty() {
        DiscoveryOutcome::NoCameras
    } else {
        DiscoveryOutcome::Found(cameras)
    }
}

/// `true` si la dirección es de la red local (privada o link-local).
pub fn is_lan_address(addr: Ipv4Addr) -> bool {
    let [a, b, _, _] = addr.octets();
    matches!((a, b), (10, _) | (172, 16..=31) | (192, 168) | (169, 254))
}

/// `true` si la URL apunta a la LAN o al propio equipo (loopback); un nombre de host, una dirección
/// IPv6 o cualquier otra dirección pública se rechazan (FR-019).
pub fn url_host_is_local(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    match host.parse::<Ipv4Addr>() {
        Ok(ip) => is_lan_address(ip) || ip.is_loopback(),
        Err(_) => false,
    }
}

/// Se queda solo con las direcciones IPv4 de la red local (descarta IPv6, loopback y públicas), sin repetir.
pub fn lan_ipv4_only(addrs: &[IpAddr]) -> Vec<Ipv4Addr> {
    let mut kept = Vec::new();
    for addr in addrs {
        if let IpAddr::V4(v4) = addr {
            if is_lan_address(*v4) && !kept.contains(v4) {
                kept.push(*v4);
            }
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::NetError;
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::time::Duration;

    fn probe_match(id: &str, scopes: &str, xaddrs: &str) -> String {
        format!(
            r#"<?xml version="1.0"?><s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:a="http://schemas.xmlsoap.org/ws/2004/08/addressing" xmlns:d="http://schemas.xmlsoap.org/ws/2005/04/discovery"><s:Body><d:ProbeMatches><d:ProbeMatch><a:EndpointReference><a:Address>{id}</a:Address></a:EndpointReference><d:Types>dn:NetworkVideoTransmitter</d:Types><d:Scopes>{scopes}</d:Scopes><d:XAddrs>{xaddrs}</d:XAddrs></d:ProbeMatch></d:ProbeMatches></s:Body></s:Envelope>"#
        )
    }

    fn reply_from(source: Ipv4Addr, payload: String) -> RawReply {
        RawReply { source, payload }
    }

    #[test]
    fn an_address_becomes_a_camera_with_default_or_explicit_port_and_trimmed_spaces() {
        let plain = camera_from_address("192.168.1.50", &[]).unwrap();
        assert_eq!(plain.service_url, CAM_URL);
        assert_eq!(
            plain.device_id,
            DeviceId("manual:192.168.1.50:80".to_string())
        );
        assert_eq!(plain.display_name, "Cámara 192.168.1.50");
        assert_eq!(plain.address, CAM_IP);
        assert!(!plain.already_saved);

        let ported = camera_from_address("  192.168.1.50:8080\t", &[]).unwrap();
        assert_eq!(
            ported.service_url,
            "http://192.168.1.50:8080/onvif/device_service"
        );
        assert_eq!(
            ported.device_id,
            DeviceId("manual:192.168.1.50:8080".to_string())
        );
        let explicit_80 = camera_from_address("192.168.1.50:80", &[]).unwrap();
        assert_eq!(explicit_80.service_url, CAM_URL, "sin :80 explicito");
    }

    #[test]
    fn text_that_is_not_an_ipv4_with_an_optional_valid_port_is_invalid() {
        for bad in [
            "",
            "   ",
            "camara",
            "192.168.1",
            "192.168.1.256",
            "192.168.1.50.7",
            "192.168.1.50:",
            "192.168.1.50:abc",
            "192.168.1.50:0",
            "192.168.1.50:65536",
            "192.168.1.50:80:90",
            "192.168.1.50:-1",
        ] {
            assert_eq!(
                camera_from_address(bad, &[]),
                Err(AddressError::Invalid),
                "{bad:?}"
            );
        }
        assert!(
            camera_from_address("192.168.1.255", &[]).is_ok(),
            "octeto 255"
        );
        assert!(
            camera_from_address("192.168.1.50:1", &[]).is_ok(),
            "puerto 1"
        );
        assert!(
            camera_from_address("192.168.1.50:65535", &[]).is_ok(),
            "puerto 65535"
        );
    }

    #[test]
    fn public_loopback_and_unspecified_addresses_are_outside_the_lan() {
        for outside in ["8.8.8.8", "127.0.0.1", "0.0.0.0", "172.32.0.1", "11.0.0.1"] {
            assert_eq!(
                camera_from_address(outside, &[]),
                Err(AddressError::OutsideLan),
                "{outside}"
            );
        }
        for inside in [
            "192.168.1.1",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.254",
            "169.254.1.1",
        ] {
            assert!(camera_from_address(inside, &[]).is_ok(), "{inside}");
        }
        assert_eq!(
            camera_from_address("8.8.8.8:0", &[]),
            Err(AddressError::Invalid),
            "el formato se valida antes que la red"
        );
    }

    #[test]
    fn an_address_already_saved_is_marked_by_id_or_by_host() {
        let id = |text: &str| DeviceId(text.to_string());
        let by_id = [(id("manual:192.168.1.50:80"), "http://otra/x".to_string())];
        assert!(
            camera_from_address("192.168.1.50", &by_id)
                .unwrap()
                .already_saved
        );

        let by_host = [(
            id("urn:uuid:1"),
            "http://192.168.1.50:8000/onvif/device_service".to_string(),
        )];
        assert!(
            camera_from_address("192.168.1.50:8080", &by_host)
                .unwrap()
                .already_saved
        );

        let other = [(
            id("urn:uuid:2"),
            "http://192.168.1.5/onvif/device_service".to_string(),
        )];
        assert!(
            !camera_from_address("192.168.1.50", &other)
                .unwrap()
                .already_saved
        );
        assert!(
            !camera_from_address("192.168.1.50", &[])
                .unwrap()
                .already_saved
        );
    }

    const CAM_IP: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 50);
    const CAM_URL: &str = "http://192.168.1.50/onvif/device_service";

    #[derive(Default)]
    struct FakeTransport {
        interfaces: Vec<Ipv4Addr>,
        replies: Vec<RawReply>,
        error: Option<NetError>,
        cancel_on_probe: Option<Arc<AtomicBool>>,
        sent: RefCell<Vec<(Ipv4Addr, String)>>,
        deadlines: RefCell<Vec<Duration>>,
    }

    impl DiscoveryTransport for FakeTransport {
        fn probe(
            &self,
            iface: Ipv4Addr,
            message: &str,
            deadline: Duration,
        ) -> Result<Vec<RawReply>, NetError> {
            self.deadlines.borrow_mut().push(deadline);
            self.sent.borrow_mut().push((iface, message.to_string()));
            if let Some(flag) = &self.cancel_on_probe {
                flag.store(true, Ordering::SeqCst);
            }
            match &self.error {
                Some(error) => Err(error.clone()),
                None => Ok(self.replies.clone()),
            }
        }

        fn local_interfaces(&self) -> Vec<Ipv4Addr> {
            self.interfaces.clone()
        }
    }

    fn discover(transport: &FakeTransport) -> DiscoveryOutcome {
        discover_cameras(
            transport,
            &mut CountingRng(0),
            &[],
            &mut |_| {},
            &AtomicBool::new(false),
        )
    }

    struct CountingRng(u64);

    impl Rng for CountingRng {
        fn next_u64(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn ip(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr {
        Ipv4Addr::new(a, b, c, d)
    }

    #[test]
    fn only_private_ipv4_addresses_are_kept_from_an_interface_list() {
        let addrs = [
            IpAddr::V4(ip(192, 168, 1, 20)),
            IpAddr::V4(ip(127, 0, 0, 1)),
            IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
            IpAddr::V4(ip(8, 8, 8, 8)),
            IpAddr::V4(ip(10, 0, 0, 5)),
            IpAddr::V4(ip(192, 168, 1, 20)),
        ];
        assert_eq!(
            lan_ipv4_only(&addrs),
            vec![ip(192, 168, 1, 20), ip(10, 0, 0, 5)]
        );
    }

    #[test]
    fn lan_accepts_10_8_edges_and_rejects_neighbors() {
        assert!(is_lan_address(ip(10, 0, 0, 0)));
        assert!(is_lan_address(ip(10, 255, 255, 255)));
        assert!(!is_lan_address(ip(9, 255, 255, 255)));
        assert!(!is_lan_address(ip(11, 0, 0, 0)));
    }

    #[test]
    fn lan_accepts_172_16_12_edges_and_rejects_neighbors() {
        assert!(is_lan_address(ip(172, 16, 0, 0)));
        assert!(is_lan_address(ip(172, 31, 255, 255)));
        assert!(!is_lan_address(ip(172, 15, 255, 255)));
        assert!(!is_lan_address(ip(172, 32, 0, 0)));
    }

    #[test]
    fn lan_accepts_192_168_16_edges_and_rejects_neighbors() {
        assert!(is_lan_address(ip(192, 168, 0, 0)));
        assert!(is_lan_address(ip(192, 168, 255, 255)));
        assert!(!is_lan_address(ip(192, 167, 255, 255)));
        assert!(!is_lan_address(ip(192, 169, 0, 0)));
    }

    #[test]
    fn lan_accepts_169_254_16_edges_and_rejects_neighbors() {
        assert!(is_lan_address(ip(169, 254, 0, 0)));
        assert!(is_lan_address(ip(169, 254, 255, 255)));
        assert!(!is_lan_address(ip(169, 253, 255, 255)));
        assert!(!is_lan_address(ip(169, 255, 0, 0)));
    }

    #[test]
    fn probe_asks_for_network_video_transmitters() {
        let probe = build_probe(&mut CountingRng(0));
        assert!(probe.contains("<d:Types>dn:NetworkVideoTransmitter</d:Types>"));
    }

    fn message_id(probe: &str) -> &str {
        let start = probe.find("<w:MessageID>").unwrap() + "<w:MessageID>".len();
        let end = probe.find("</w:MessageID>").unwrap();
        &probe[start..end]
    }

    #[test]
    fn each_probe_has_a_distinct_uuid_message_id_from_the_rng() {
        let mut rng = CountingRng(0);
        let first = build_probe(&mut rng);
        let second = build_probe(&mut rng);

        let id = message_id(&first);
        assert_ne!(id, message_id(&second));
        let uuid = id.strip_prefix("urn:uuid:").unwrap();
        let groups: Vec<usize> = uuid.split('-').map(str::len).collect();
        assert_eq!(groups, [8, 4, 4, 4, 12]);
        assert!(uuid.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
        assert_eq!(message_id(&build_probe(&mut CountingRng(0))), id);
    }

    #[test]
    fn reply_device_id_comes_from_the_endpoint_address() {
        let xml = probe_match("urn:uuid:abc-123", "", CAM_URL);

        let camera = parse_reply(&reply_from(CAM_IP, xml));

        assert_eq!(
            camera.map(|c| c.device_id),
            Ok(DeviceId("urn:uuid:abc-123".to_string()))
        );
    }

    #[test]
    fn reply_name_comes_from_the_name_scope_url_decoded() {
        let scopes = "onvif://www.onvif.org/type/video_encoder onvif://www.onvif.org/name/Cuarto%20Ni%C3%B1o";
        let xml = probe_match("urn:uuid:abc-123", scopes, CAM_URL);

        let camera = parse_reply(&reply_from(CAM_IP, xml));

        assert_eq!(
            camera.map(|c| c.display_name),
            Ok("Cuarto Niño".to_string())
        );
    }

    #[test]
    fn reply_without_name_scope_is_named_after_its_ip() {
        let xml = probe_match(
            "urn:uuid:abc-123",
            "onvif://www.onvif.org/type/video_encoder",
            CAM_URL,
        );

        let camera = parse_reply(&reply_from(CAM_IP, xml));

        assert_eq!(
            camera.map(|c| c.display_name),
            Ok("Cámara 192.168.1.50".to_string())
        );
    }

    #[test]
    fn reply_service_is_the_first_xaddr_with_a_lan_ip() {
        let xaddrs =
            "http://8.8.8.8/onvif/a http://192.168.1.77:8080/onvif/b http://10.0.0.5/onvif/c";
        let xml = probe_match("urn:uuid:abc-123", "", xaddrs);

        let camera = parse_reply(&reply_from(CAM_IP, xml)).unwrap();

        assert_eq!(camera.service_url, "http://192.168.1.77:8080/onvif/b");
        assert_eq!(camera.address, Ipv4Addr::new(192, 168, 1, 77));
    }

    #[test]
    fn reply_with_only_public_xaddrs_is_discarded() {
        let xml = probe_match(
            "urn:uuid:abc-123",
            "",
            "http://8.8.8.8/onvif/a http://1.1.1.1/onvif/b",
        );

        let camera = parse_reply(&reply_from(CAM_IP, xml));

        assert_eq!(camera, Err(ReplyError::NoLanService));
    }

    #[test]
    fn reply_from_a_public_source_ip_is_discarded() {
        let xml = probe_match("urn:uuid:abc-123", "", CAM_URL);

        let camera = parse_reply(&reply_from(Ipv4Addr::new(8, 8, 8, 8), xml));

        assert_eq!(camera, Err(ReplyError::SourceOutsideLan));
    }

    #[test]
    fn malformed_reply_is_discarded_and_the_others_are_kept() {
        let malformed = reply_from(CAM_IP, "<a><b></a>".to_string());
        let good = reply_from(CAM_IP, probe_match("urn:uuid:abc-123", "", CAM_URL));

        assert_eq!(parse_reply(&malformed), Err(ReplyError::Malformed));
        let cameras = cameras_from_replies(&[malformed, good], &[]);

        assert_eq!(cameras.len(), 1);
        assert_eq!(
            cameras[0].device_id,
            DeviceId("urn:uuid:abc-123".to_string())
        );
    }

    #[test]
    fn replies_with_the_same_device_id_make_one_camera() {
        let first = reply_from(CAM_IP, probe_match("urn:uuid:abc-123", "", CAM_URL));
        let second = reply_from(CAM_IP, probe_match("urn:uuid:abc-123", "", CAM_URL));

        let cameras = cameras_from_replies(&[first, second], &[]);

        assert_eq!(cameras.len(), 1);
    }

    #[test]
    fn same_name_with_different_device_id_keeps_both_cameras() {
        let scopes = "onvif://www.onvif.org/name/Patio";
        let one = reply_from(CAM_IP, probe_match("urn:uuid:one", scopes, CAM_URL));
        let other_ip = Ipv4Addr::new(192, 168, 1, 51);
        let two = reply_from(
            other_ip,
            probe_match(
                "urn:uuid:two",
                scopes,
                "http://192.168.1.51/onvif/device_service",
            ),
        );

        let cameras = cameras_from_replies(&[one, two], &[]);

        assert_eq!(cameras.len(), 2);
        assert_eq!(cameras[0].display_name, cameras[1].display_name);
        assert_ne!(cameras[0].address, cameras[1].address);
    }

    #[test]
    fn already_saved_is_true_only_for_saved_device_ids() {
        let saved = reply_from(CAM_IP, probe_match("urn:uuid:saved", "", CAM_URL));
        let new = reply_from(
            Ipv4Addr::new(192, 168, 1, 51),
            probe_match(
                "urn:uuid:new",
                "",
                "http://192.168.1.51/onvif/device_service",
            ),
        );

        let cameras =
            cameras_from_replies(&[saved, new], &[DeviceId("urn:uuid:saved".to_string())]);

        let flags: Vec<bool> = cameras.iter().map(|c| c.already_saved).collect();
        assert_eq!(flags, [true, false]);
    }

    const IFACE_A: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 10);
    const IFACE_B: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 2);

    #[test]
    fn three_probes_are_sent_on_each_private_interface() {
        let transport = FakeTransport {
            interfaces: vec![IFACE_A, IFACE_B],
            ..Default::default()
        };

        discover(&transport);

        let sent = transport.sent.borrow();
        for iface in [IFACE_A, IFACE_B] {
            assert_eq!(sent.iter().filter(|(i, _)| *i == iface).count(), 3);
        }
        assert_eq!(sent.len(), 6);
    }

    #[test]
    fn non_private_interfaces_get_no_probes() {
        let public = Ipv4Addr::new(203, 0, 113, 5);
        let transport = FakeTransport {
            interfaces: vec![public, IFACE_A],
            ..Default::default()
        };

        discover(&transport);

        let sent = transport.sent.borrow();
        assert!(sent.iter().all(|(i, _)| *i == IFACE_A));
        assert_eq!(sent.len(), 3);
    }

    #[test]
    fn cancelling_between_attempts_stops_the_remaining_probes() {
        let cancel = Arc::new(AtomicBool::new(false));
        let transport = FakeTransport {
            interfaces: vec![IFACE_A],
            cancel_on_probe: Some(cancel.clone()),
            ..Default::default()
        };

        let outcome = discover_cameras(&transport, &mut CountingRng(0), &[], &mut |_| {}, &cancel);

        assert_eq!(outcome, DiscoveryOutcome::Cancelled);
        assert_eq!(transport.sent.borrow().len(), 1);
    }

    #[test]
    fn one_progress_event_is_emitted_per_probe_sent() {
        let transport = FakeTransport {
            interfaces: vec![IFACE_A, IFACE_B],
            ..Default::default()
        };
        let mut events = Vec::new();

        discover_cameras(
            &transport,
            &mut CountingRng(0),
            &[],
            &mut |p| events.push(p),
            &AtomicBool::new(false),
        );

        let expected: Vec<DiscoveryProgress> = (1..=6)
            .map(|sent| DiscoveryProgress { sent, total: 6 })
            .collect();
        assert_eq!(events, expected);
    }

    #[test]
    fn without_private_interfaces_the_network_is_unavailable() {
        for interfaces in [vec![], vec![Ipv4Addr::new(203, 0, 113, 5)]] {
            let transport = FakeTransport {
                interfaces,
                ..Default::default()
            };

            assert_eq!(discover(&transport), DiscoveryOutcome::NetworkDown);
            assert!(transport.sent.borrow().is_empty());
        }
    }

    #[test]
    fn when_every_interface_fails_to_send_the_network_is_unavailable() {
        let transport = FakeTransport {
            interfaces: vec![IFACE_A, IFACE_B],
            error: Some(NetError::Unreachable),
            ..Default::default()
        };

        assert_eq!(discover(&transport), DiscoveryOutcome::NetworkDown);
    }

    #[test]
    fn listen_windows_of_the_attempts_add_up_to_about_five_seconds() {
        let transport = FakeTransport {
            interfaces: vec![IFACE_A],
            ..Default::default()
        };

        discover(&transport);

        let total: Duration = transport.deadlines.borrow().iter().sum();
        assert!(total <= Duration::from_secs(5), "{total:?}");
        assert!(total >= Duration::from_millis(4_900), "{total:?}");
    }

    #[test]
    fn delivered_probes_without_replies_end_as_no_cameras() {
        let transport = FakeTransport {
            interfaces: vec![IFACE_A],
            ..Default::default()
        };

        assert_eq!(discover(&transport), DiscoveryOutcome::NoCameras);
    }

    #[test]
    fn only_urls_to_a_lan_or_loopback_ip_are_local() {
        for url in [
            "http://192.168.1.64/onvif/device_service",
            "rtsp://10.0.0.5:554/stream",
            "http://127.0.0.1:8080/x",
            "rtsp://192.168.1.64",
            "rtsp://admin:clave@172.16.0.9:554/sub?x=1",
            "http://8.8.8.8@192.168.1.5/path",
        ] {
            assert!(url_host_is_local(url), "{url}");
        }
        for url in [
            "http://8.8.8.8/onvif/device_service",
            "rtsp://admin:clave@8.8.8.8:554/sub",
            "http://camara.example.com/x",
            "http://[fe80::1]/x",
            "http://192.168.1.5@8.8.8.8/x",
            "192.168.1.5",
            "",
        ] {
            assert!(!url_host_is_local(url), "{url}");
        }
    }
}
