//! US1: encontrar las cámaras de la casa (A1-A5, A21, A22, A30).

use std::cell::RefCell;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};

use nvr_domain::camera::Credentials;
use nvr_domain::camera::DeviceId;
use nvr_domain::discovery::{
    camera_from_address, discover_cameras, AddressError, DiscoveryOutcome, DiscoveryProgress,
};
use nvr_domain::messages::{address_message, discovery_message, user_message};
use nvr_domain::ports::{CameraError, NetError, RawReply};
use nvr_domain::store::{Env, Store};

use crate::doubles::{
    FakeCamera, FakeClock, FakeDiscovery, FakeProtector, FakeRng, FakeRtsp, MemoryStorage,
};

const IFACE_A: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 10);
const IFACE_B: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 10);
const ID_PATIO: &str = "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001";
const ID_UNNAMED: &str = "urn:uuid:aaaaaaaa-0000-4000-8000-000000000002";

const NAMED: &str = include_str!("../fixtures/onvif/probe_matches_named.xml");
const UNNAMED: &str = include_str!("../fixtures/onvif/probe_matches_unnamed.xml");
const PUBLIC: &str = include_str!("../fixtures/onvif/probe_matches_public.xml");
const MALFORMED: &str = include_str!("../fixtures/onvif/probe_matches_malformed.xml");

fn reply(source: Ipv4Addr, payload: &str) -> RawReply {
    RawReply {
        source,
        payload: payload.to_string(),
    }
}

fn named_variant(id_suffix: &str, name: &str, ip: &str) -> String {
    NAMED
        .replace("000000000001", id_suffix)
        .replace("Patio%20Trasero", name)
        .replace("192.168.1.50", ip)
}

fn transport(interfaces: Vec<Ipv4Addr>, replies: Vec<(Ipv4Addr, Vec<RawReply>)>) -> FakeDiscovery {
    FakeDiscovery {
        interfaces,
        replies,
        error: None,
        probes_sent: RefCell::new(Vec::new()),
    }
}

fn run(transport: &FakeDiscovery, saved: &[DeviceId]) -> DiscoveryOutcome {
    discover_cameras(
        transport,
        &mut FakeRng(7),
        saved,
        &mut |_| {},
        &AtomicBool::new(false),
    )
}

fn found(outcome: DiscoveryOutcome) -> Vec<nvr_domain::discovery::DiscoveredCamera> {
    match outcome {
        DiscoveryOutcome::Found(cameras) => cameras,
        other => panic!("se esperaban camaras, hubo {other:?}"),
    }
}

#[test]
fn three_cameras_listed_once() {
    let third = named_variant("000000000004", "Garaje", "192.168.1.52");
    let t = transport(
        vec![IFACE_A, IFACE_B],
        vec![
            (
                IFACE_A,
                vec![
                    reply(Ipv4Addr::new(192, 168, 1, 50), NAMED),
                    reply(Ipv4Addr::new(192, 168, 1, 51), UNNAMED),
                    reply(Ipv4Addr::new(192, 168, 1, 52), &third),
                ],
            ),
            (IFACE_B, vec![reply(Ipv4Addr::new(192, 168, 1, 50), NAMED)]),
        ],
    );

    let cameras = found(run(&t, &[]));

    let names: Vec<&str> = cameras.iter().map(|c| c.display_name.as_str()).collect();
    assert_eq!(names, ["Patio Trasero", "Cámara 192.168.1.51", "Garaje"]);
    assert_eq!(cameras[0].address, Ipv4Addr::new(192, 168, 1, 50));
}

#[test]
fn no_replies_ends_as_no_cameras_with_advice() {
    let t = transport(vec![IFACE_A], vec![]);

    let outcome = run(&t, &[]);

    assert_eq!(outcome, DiscoveryOutcome::NoCameras);
    let text = discovery_message(&outcome).expect("mensaje para sin camaras");
    assert!(text.contains("encendid"), "{text}");
    assert!(text.contains("red"), "{text}");
}

#[test]
fn progress_is_reported_for_each_attempt() {
    let t = transport(vec![IFACE_A], vec![]);
    let mut events = Vec::new();

    discover_cameras(
        &t,
        &mut FakeRng(7),
        &[],
        &mut |p| events.push(p),
        &AtomicBool::new(false),
    );

    let expected: Vec<DiscoveryProgress> = (1..=3)
        .map(|sent| DiscoveryProgress { sent, total: 3 })
        .collect();
    assert_eq!(events, expected);
}

#[test]
fn cancel_ends_cancelled_without_more_probes() {
    let t = transport(
        vec![IFACE_A],
        vec![(IFACE_A, vec![reply(Ipv4Addr::new(192, 168, 1, 50), NAMED)])],
    );
    let cancel = AtomicBool::new(false);

    let outcome = discover_cameras(
        &t,
        &mut FakeRng(7),
        &[],
        &mut |_| cancel.store(true, Ordering::SeqCst),
        &cancel,
    );

    assert_eq!(outcome, DiscoveryOutcome::Cancelled);
    assert_eq!(t.probes_sent.borrow().len(), 1);
}

#[test]
fn saved_camera_is_marked_and_not_duplicated() {
    let t = transport(
        vec![IFACE_A],
        vec![(
            IFACE_A,
            vec![
                reply(Ipv4Addr::new(192, 168, 1, 50), NAMED),
                reply(Ipv4Addr::new(192, 168, 1, 51), UNNAMED),
            ],
        )],
    );

    let cameras = found(run(&t, &[DeviceId(ID_PATIO.to_string())]));

    assert_eq!(cameras.len(), 2);
    let flags: Vec<(&str, bool)> = cameras
        .iter()
        .map(|c| (c.device_id.0.as_str(), c.already_saved))
        .collect();
    assert_eq!(flags, [(ID_PATIO, true), (ID_UNNAMED, false)]);
}

#[test]
fn same_name_cameras_are_both_listed_and_tell_apart_by_ip() {
    let other = named_variant("000000000009", "Patio%20Trasero", "192.168.1.60");
    let t = transport(
        vec![IFACE_A],
        vec![(
            IFACE_A,
            vec![
                reply(Ipv4Addr::new(192, 168, 1, 50), NAMED),
                reply(Ipv4Addr::new(192, 168, 1, 60), &other),
            ],
        )],
    );

    let cameras = found(run(&t, &[]));

    assert_eq!(cameras.len(), 2);
    assert_eq!(cameras[0].display_name, cameras[1].display_name);
    assert_ne!(cameras[0].address, cameras[1].address);
}

#[test]
fn network_down_gives_a_message_instead_of_silence() {
    let mut t = transport(vec![IFACE_A], vec![]);
    t.error = Some(NetError::NetworkDown);

    let outcome = run(&t, &[]);

    assert_eq!(outcome, DiscoveryOutcome::NetworkDown);
    assert_eq!(
        discovery_message(&outcome),
        Some(user_message(CameraError::NetworkDown))
    );
}

#[test]
fn replies_outside_the_lan_or_malformed_are_discarded() {
    let t = transport(
        vec![IFACE_A],
        vec![(
            IFACE_A,
            vec![
                reply(Ipv4Addr::new(192, 168, 1, 53), PUBLIC),
                reply(Ipv4Addr::new(8, 8, 8, 8), UNNAMED),
                reply(Ipv4Addr::new(192, 168, 1, 54), MALFORMED),
                reply(Ipv4Addr::new(192, 168, 1, 50), NAMED),
            ],
        )],
    );

    let cameras = found(run(&t, &[]));

    assert_eq!(cameras.len(), 1);
    assert_eq!(cameras[0].device_id.0, ID_PATIO);
}

#[test]
fn a_camera_typed_by_ip_is_added_with_its_manual_id_and_derived_service_url() {
    let camera = FakeCamera::new("admin", "clave-Secreta");
    let (clock, mut rng, protector, storage) = (
        FakeClock::new(),
        FakeRng(3),
        FakeProtector,
        MemoryStorage::default(),
    );
    let mut env = Env {
        soap: &camera,
        video: &FakeRtsp::none(),
        clock: &clock,
        rng: &mut rng,
        protector: &protector,
        storage: &storage,
    };
    let mut store = Store::default();

    let typed = camera_from_address("192.168.1.50:8080", &[]).expect("direccion valida");
    let result = store.add_camera(
        &typed,
        Credentials::new("admin", "clave-Secreta").unwrap(),
        &mut env,
    );

    assert_eq!(result, Ok(()));
    let urls = camera.urls.borrow();
    assert!(!urls.is_empty());
    assert!(
        urls.iter()
            .any(|u| u == "http://192.168.1.50:8080/onvif/device_service"),
        "{urls:?}"
    );
    let saved = &store.cameras()[0];
    assert_eq!(saved.device_id.0, "manual:192.168.1.50:8080");
    assert_eq!(saved.name.as_str(), "Cámara 192.168.1.50");
    assert_eq!(
        saved.service_url,
        "http://192.168.1.50:8080/onvif/device_service"
    );
}

#[test]
fn an_invalid_or_public_address_is_rejected_in_spanish_and_nothing_goes_on_the_network() {
    let camera = FakeCamera::new("admin", "clave-Secreta");
    let (clock, mut rng, protector, storage) = (
        FakeClock::new(),
        FakeRng(3),
        FakeProtector,
        MemoryStorage::default(),
    );
    let mut env = Env {
        soap: &camera,
        video: &FakeRtsp::none(),
        clock: &clock,
        rng: &mut rng,
        protector: &protector,
        storage: &storage,
    };
    let mut store = Store::default();
    for (input, error) in [
        ("8.8.8.8", AddressError::OutsideLan),
        ("camara-del-patio", AddressError::Invalid),
        ("192.168.1.50:70000", AddressError::Invalid),
    ] {
        // el mismo flujo que la pantalla: solo una direccion aceptada llega a la camara
        let outcome = camera_from_address(input, &[]).map(|typed| {
            store.add_camera(
                &typed,
                Credentials::new("admin", "clave-Secreta").unwrap(),
                &mut env,
            )
        });
        assert_eq!(outcome.map(|_| ()), Err(error), "{input}");
        let text = address_message(error);
        assert!(
            text.contains("Revisa") || text.contains("Verifica"),
            "{text}"
        );
    }
    assert!(camera.requests.borrow().is_empty());
    assert!(camera.urls.borrow().is_empty());
    assert!(store.cameras().is_empty());
}

const YOOSEE_USER: &str = "admin";
const YOOSEE_PASSWORD: &str = "clave-Secreta";

/// Agrega por IP la cámara `rtsp` (sin ONVIF salvo que se indique) con las credenciales dadas.
fn add_typed_camera<S: nvr_domain::ports::SoapTransport>(
    soap: &S,
    rtsp: &FakeRtsp,
    password: &str,
) -> (Result<(), nvr_domain::store::StoreError>, Store) {
    let (clock, mut rng, protector, storage) = (
        FakeClock::new(),
        FakeRng(3),
        FakeProtector,
        MemoryStorage::default(),
    );
    let mut env = Env {
        soap,
        video: rtsp,
        clock: &clock,
        rng: &mut rng,
        protector: &protector,
        storage: &storage,
    };
    let mut store = Store::default();
    let typed = camera_from_address("192.168.1.50:8080", &[]).expect("direccion valida");
    let result = store.add_camera(
        &typed,
        Credentials::new(YOOSEE_USER, password).unwrap(),
        &mut env,
    );
    let writes = storage.content.borrow().is_some();
    assert_eq!(result.is_ok(), writes, "solo se escribe si se guardo");
    (result, store)
}

#[test]
fn a_yoosee_without_onvif_is_added_by_ip_using_its_known_rtsp_paths_on_port_554() {
    let rtsp = FakeRtsp::with_video_on(YOOSEE_USER, YOOSEE_PASSWORD, &["/onvif1", "/onvif2"]);

    let (result, store) = add_typed_camera(&crate::doubles::NoOnvif, &rtsp, YOOSEE_PASSWORD);

    assert_eq!(result, Ok(()));
    let saved = &store.cameras()[0];
    assert_eq!(
        saved.streams.full_uri.as_str(),
        "rtsp://192.168.1.50:554/onvif1"
    );
    assert_eq!(
        saved.streams.grid_uri.as_str(),
        "rtsp://192.168.1.50:554/onvif2"
    );
    assert_eq!(saved.credentials.password().expose(), YOOSEE_PASSWORD);
    assert_eq!(rtsp.opens.borrow().len(), 2);
}

#[test]
fn a_yoosee_with_a_wrong_password_is_rejected_after_a_single_open_and_nothing_is_saved() {
    let rtsp = FakeRtsp::with_video_on(YOOSEE_USER, YOOSEE_PASSWORD, &["/onvif1", "/onvif2"]);

    let (result, store) = add_typed_camera(&crate::doubles::NoOnvif, &rtsp, "equivocada");

    let error = result.expect_err("la contrasena es incorrecta");
    assert_eq!(
        error,
        nvr_domain::store::StoreError::Camera(CameraError::CredentialsRejected)
    );
    assert!(
        nvr_domain::messages::store_message(&error).starts_with("Usuario o contraseña incorrectos")
    );
    assert_eq!(rtsp.opens.borrow().len(), 1);
    assert!(store.cameras().is_empty());
}

#[test]
fn a_camera_with_onvif_but_no_compatible_stream_never_triggers_the_rtsp_plan_b() {
    let mut onvif = FakeCamera::new(YOOSEE_USER, YOOSEE_PASSWORD);
    onvif.profiles = crate::doubles::PROFILES_JPEG_ONLY;
    let rtsp = FakeRtsp::with_video_on(YOOSEE_USER, YOOSEE_PASSWORD, &["/onvif1", "/onvif2"]);

    let (result, store) = add_typed_camera(&onvif, &rtsp, YOOSEE_PASSWORD);

    assert_eq!(
        result,
        Err(nvr_domain::store::StoreError::Camera(
            CameraError::NoCompatibleStream
        ))
    );
    assert!(rtsp.opens.borrow().is_empty());
    assert!(store.cameras().is_empty());
}
