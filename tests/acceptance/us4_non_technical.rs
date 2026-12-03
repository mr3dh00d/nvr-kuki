//! US4: uso sin conocimientos técnicos (A18, A19, A26).

use std::net::Ipv4Addr;

use nvr_domain::camera::{Credentials, DeviceId, NameError};
use nvr_domain::discovery::{DiscoveredCamera, DiscoveryOutcome};
use nvr_domain::messages::vocabulary::{ACTION_VERBS, JARGON};
use nvr_domain::messages::{discovery_message, store_message, user_message, warning_message};
use nvr_domain::ports::CameraError;
use nvr_domain::store::{
    initial_screen, load_store, Env, InitialScreen, Store, StoreError, StoreWarning,
};

use crate::doubles::{FakeCamera, FakeClock, FakeProtector, FakeRng, FakeRtsp, MemoryStorage};

const USER: &str = "admin";
const PASSWORD: &str = "clave-Secreta";

/// Guarda una cámara en un almacenamiento en memoria y lo devuelve listo para recargar.
fn storage_with_one_camera() -> MemoryStorage {
    let storage = MemoryStorage::default();
    let (soap, clock, mut rng) = (
        FakeCamera::new(USER, PASSWORD),
        FakeClock::new(),
        FakeRng(11),
    );
    let camera = DiscoveredCamera {
        device_id: DeviceId("urn:uuid:aaaaaaaa-0000-4000-8000-000000000001".to_string()),
        display_name: "Entrada".to_string(),
        address: Ipv4Addr::new(192, 168, 1, 64),
        service_url: "http://192.168.1.64/onvif/device_service".to_string(),
        already_saved: false,
    };
    let mut env = Env {
        soap: &soap,
        video: &FakeRtsp::none(),
        clock: &clock,
        rng: &mut rng,
        protector: &FakeProtector,
        storage: &storage,
    };
    Store::default()
        .add_camera(&camera, Credentials::new(USER, PASSWORD).unwrap(), &mut env)
        .unwrap();
    storage
}

#[test]
fn with_saved_cameras_the_initial_screen_is_the_live_view() {
    let storage = storage_with_one_camera();

    let loaded = load_store(&storage, &FakeProtector);

    assert_eq!(initial_screen(&loaded.store), InitialScreen::LiveView);
}

#[test]
fn a_corrupt_config_file_starts_empty_with_a_spanish_warning_and_a_backup() {
    let storage = MemoryStorage::default();
    *storage.content.borrow_mut() = Some("{ esto no es json".to_string());

    let loaded = load_store(&storage, &FakeProtector);

    assert!(loaded.store.cameras().is_empty());
    assert!(
        storage.quarantined.get(),
        "el archivo dañado se aparta como .bak"
    );
    assert_eq!(loaded.warnings, vec![StoreWarning::CorruptFileQuarantined]);
    let text = warning_message(&loaded.warnings[0]);
    assert!(text.contains("dañado"), "{text}");
    assert!(text.contains("Intenta"), "sin accion sugerida: {text}");
}

/// Mensajes por origen en `every_user_message` (si se agrega una variante, se agrega aqui).
const CAMERA_ERROR_MESSAGES: usize = 5;
const STORE_ERROR_MESSAGES: usize = 12;
const DISCOVERY_MESSAGES: usize = 2;
const LOAD_WARNING_MESSAGES: usize = 4;

/// Todo mensaje visible que producen las funciones de texto del dominio.
fn every_user_message() -> Vec<String> {
    let camera_errors = [
        CameraError::CredentialsRejected,
        CameraError::Unreachable,
        CameraError::ProtocolError,
        CameraError::NoCompatibleStream,
        CameraError::NetworkDown,
    ];
    let id = || DeviceId("urn:uuid:aaaaaaaa-0000-4000-8000-000000000001".to_string());
    let mut texts: Vec<String> = camera_errors.into_iter().map(user_message).collect();
    let store_errors = camera_errors.into_iter().map(StoreError::Camera).chain([
        StoreError::LimitReached,
        StoreError::InvalidName(NameError::Empty),
        StoreError::InvalidName(NameError::TooLong),
        StoreError::InvalidName(NameError::LineBreak),
        StoreError::NotFound,
        StoreError::ReadOnly,
        StoreError::Storage,
    ]);
    texts.extend(store_errors.map(|error| store_message(&error)));
    texts.extend(
        [DiscoveryOutcome::NoCameras, DiscoveryOutcome::NetworkDown]
            .iter()
            .filter_map(discovery_message),
    );
    texts.extend(
        [
            StoreWarning::CorruptFileQuarantined,
            StoreWarning::NewerVersion,
            StoreWarning::DuplicateDevice(id()),
            StoreWarning::UndecryptablePassword(id()),
        ]
        .iter()
        .map(warning_message),
    );
    texts
}

#[test]
fn every_visible_message_is_spanish_says_what_to_do_and_has_no_jargon_or_password() {
    let texts = every_user_message();

    assert_eq!(
        texts.len(),
        CAMERA_ERROR_MESSAGES + STORE_ERROR_MESSAGES + DISCOVERY_MESSAGES + LOAD_WARNING_MESSAGES
    );
    for text in texts {
        assert!(text.chars().next().unwrap().is_uppercase(), "{text}");
        assert!(text.ends_with('.'), "{text}");
        assert!(
            ACTION_VERBS.iter().any(|verb| text.contains(verb)),
            "sin accion sugerida: {text}"
        );
        for word in JARGON {
            assert!(!text.contains(word), "jerga {word:?}: {text}");
        }
        assert!(!text.contains(PASSWORD), "{text}");
    }
}
