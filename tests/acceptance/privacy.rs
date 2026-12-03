//! Privacidad (FR-019, FR-002): los transportes de red solo hablan con la LAN.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use nvr_domain::camera::{Credentials, RtspUri};
use nvr_domain::ports::{DiscoveryTransport, NetError, SoapTransport, StreamError, VideoSource};
use nvr_infra::http::HttpSoapTransport;
use nvr_infra::rtsp::RetinaVideoSource;
use nvr_infra::udp::UdpDiscoveryTransport;

const PUBLIC_HOST: &str = "8.8.8.8";

#[test]
fn the_http_transport_refuses_a_destination_outside_the_lan_before_connecting() {
    let result = HttpSoapTransport::new().post(
        &format!("http://{PUBLIC_HOST}/onvif/device_service"),
        "<s:Envelope/>",
        None,
        Duration::from_millis(300),
    );

    assert_eq!(result, Err(NetError::OutsideLan));
}

#[test]
fn the_rtsp_source_refuses_a_destination_outside_the_lan_before_connecting() {
    let uri = RtspUri::parse(&format!("rtsp://{PUBLIC_HOST}:554/stream")).unwrap();
    let creds = Credentials::new("admin", "clave").unwrap();

    let result = RetinaVideoSource::new().open(&uri, &creds);

    assert!(matches!(result, Err(StreamError::OutsideLan)));
}

#[test]
fn the_udp_transport_refuses_a_destination_outside_the_lan_before_sending() {
    let transport = UdpDiscoveryTransport::with_destination(
        vec![Ipv4Addr::LOCALHOST],
        SocketAddrV4::new(Ipv4Addr::new(8, 8, 8, 8), 3702),
    );

    let result = transport.probe(Ipv4Addr::LOCALHOST, "<probe/>", Duration::from_millis(300));

    assert_eq!(result, Err(NetError::OutsideLan));
}
