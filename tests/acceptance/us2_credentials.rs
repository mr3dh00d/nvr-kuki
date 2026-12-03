//! US2: ingresar usuario y contraseña de cada cámara (A6-A10, A20, A23, A25, A28, A29, A31).

use std::net::Ipv4Addr;

use nvr_domain::camera::{Codec, Credentials, DeviceId};
use nvr_domain::discovery::DiscoveredCamera;
use nvr_domain::messages::user_message;
use nvr_domain::onvif::password_digest;
use nvr_domain::ports::CameraError;
use nvr_domain::store::{load_store, Env, Store, StoreError, MAX_CAMERAS};

use crate::doubles::{
    wsse_token, FakeCamera, FakeClock, FakeProtector, FakeRng, FakeRtsp, MemoryStorage,
};

const USER: &str = "admin";
const PASSWORD: &str = "clave-Secreta";
const GRID_URI: &str = "rtsp://192.168.1.64:554/Streaming/Channels/102";
const FULL_URI: &str = "rtsp://192.168.1.64:554/Streaming/Channels/101";

/// Todo lo externo de un caso de uso, en memoria.
struct World {
    camera: FakeCamera,
    video: FakeRtsp,
    clock: FakeClock,
    rng: FakeRng,
    protector: FakeProtector,
    storage: MemoryStorage,
}

impl World {
    fn new() -> Self {
        World::with_camera(FakeCamera::new(USER, PASSWORD))
    }

    fn with_camera(camera: FakeCamera) -> Self {
        World {
            camera,
            video: FakeRtsp::none(),
            clock: FakeClock::new(),
            rng: FakeRng(11),
            protector: FakeProtector,
            storage: MemoryStorage::default(),
        }
    }

    fn env(&mut self) -> Env<'_> {
        Env {
            soap: &self.camera,
            video: &self.video,
            clock: &self.clock,
            rng: &mut self.rng,
            protector: &self.protector,
            storage: &self.storage,
        }
    }

    fn file(&self) -> String {
        self.storage.content.borrow().clone().unwrap_or_default()
    }

    fn reload(&self) -> Store {
        load_store(&self.storage, &self.protector).store
    }
}

fn discovered(id: &str, ip: Ipv4Addr) -> DiscoveredCamera {
    DiscoveredCamera {
        device_id: DeviceId(id.to_string()),
        display_name: "Entrada".to_string(),
        address: ip,
        service_url: format!("http://{ip}/onvif/device_service"),
        already_saved: false,
    }
}

fn entrance() -> DiscoveredCamera {
    discovered(
        "urn:uuid:aaaaaaaa-0000-4000-8000-000000000001",
        Ipv4Addr::new(192, 168, 1, 64),
    )
}

fn creds(user: &str, password: &str) -> Credentials {
    Credentials::new(user, password).unwrap()
}

fn saved_world() -> (World, Store) {
    let mut world = World::new();
    let mut store = Store::default();
    store
        .add_camera(&entrance(), creds(USER, PASSWORD), &mut world.env())
        .unwrap();
    (world, store)
}

#[test]
fn correct_credentials_save_the_camera_with_grid_and_full_streams() {
    let mut world = World::new();
    let mut store = Store::default();

    let result = store.add_camera(&entrance(), creds(USER, PASSWORD), &mut world.env());

    assert_eq!(result, Ok(()));
    let saved = &store.cameras()[0];
    assert_eq!(saved.device_id, entrance().device_id);
    assert_eq!(saved.streams.grid_uri.as_str(), GRID_URI);
    assert_eq!(saved.streams.full_uri.as_str(), FULL_URI);
    assert_eq!(saved.streams.codec, Codec::H264);
}

#[test]
fn rejected_credentials_say_so_save_nothing_and_allow_a_retry() {
    let mut world = World::new();
    let mut store = Store::default();
    let camera = entrance();

    let result = store.add_camera(&camera, creds(USER, "equivocada"), &mut world.env());

    assert_eq!(
        result,
        Err(StoreError::Camera(CameraError::CredentialsRejected))
    );
    assert!(user_message(CameraError::CredentialsRejected)
        .starts_with("Usuario o contraseña incorrectos"));
    assert!(store.cameras().is_empty());
    assert_eq!(world.file(), "");
    let retry = store.add_camera(&camera, creds(USER, PASSWORD), &mut world.env());
    assert_eq!(retry, Ok(()));
    assert_eq!(store.cameras().len(), 1);
}

#[test]
fn a_camera_that_demands_http_digest_is_added_with_the_right_password_and_never_leaks_it() {
    let mut world = World::with_camera(FakeCamera::new(USER, PASSWORD).with_http_digest());
    let mut store = Store::default();

    let result = store.add_camera(&entrance(), creds(USER, PASSWORD), &mut world.env());

    assert_eq!(result, Ok(()));
    assert_eq!(store.cameras().len(), 1);
    let sent = world.camera.authorizations.borrow();
    assert!(sent.iter().flatten().count() > 0, "nunca se envio Digest");
    assert!(sent
        .iter()
        .flatten()
        .all(|h| h.starts_with("Digest ") && !h.contains(PASSWORD)));
}

#[test]
fn a_camera_that_demands_http_digest_rejects_a_wrong_password_with_the_usual_message() {
    let mut world = World::with_camera(FakeCamera::new(USER, PASSWORD).with_http_digest());
    let mut store = Store::default();

    let result = store.add_camera(&entrance(), creds(USER, "equivocada"), &mut world.env());

    assert_eq!(
        result,
        Err(StoreError::Camera(CameraError::CredentialsRejected))
    );
    assert!(user_message(CameraError::CredentialsRejected)
        .starts_with("Usuario o contraseña incorrectos"));
    assert!(store.cameras().is_empty());
    assert_eq!(world.file(), "");
}

#[test]
fn a_reloaded_store_has_the_camera_with_usable_credentials() {
    let (world, _store) = saved_world();

    let reloaded = world.reload();

    let saved = &reloaded.cameras()[0];
    assert_eq!(saved.device_id, entrance().device_id);
    assert!(!saved.auth_failed);
    assert_eq!(saved.credentials.username(), USER);
    assert_eq!(saved.credentials.password().expose(), PASSWORD);
}

#[test]
fn update_credentials_replaces_the_old_password_in_the_file() {
    let (mut world, mut store) = saved_world();
    world.camera.password = "nueva-Clave".to_string();
    let before = world.file();

    let result = store.update_credentials(
        &entrance().device_id,
        creds(USER, "nueva-Clave"),
        &mut world.env(),
    );

    assert_eq!(result, Ok(()));
    assert_ne!(world.file(), before);
    let reloaded = world.reload();
    assert_eq!(
        reloaded.cameras()[0].credentials.password().expose(),
        "nueva-Clave"
    );
}

#[test]
fn remove_camera_deletes_it_and_its_protected_password_from_the_file() {
    let (mut world, mut store) = saved_world();
    assert!(world.file().contains("password_protected"));

    let result = store.remove_camera(&entrance().device_id, &mut world.env());

    assert_eq!(result, Ok(()));
    assert!(store.cameras().is_empty());
    assert!(!world.file().contains("password_protected"));
    assert!(world.reload().cameras().is_empty());
}

#[test]
fn neither_the_file_nor_anything_printable_contains_the_plain_password() {
    let (world, store) = saved_world();

    let printed = format!("{:?} {:?}", store, world.reload());

    assert!(!world.file().contains(PASSWORD));
    assert!(!printed.contains(PASSWORD), "{printed}");
    let rejected = format!(
        "{:?}",
        Store::default().add_camera(
            &entrance(),
            creds(USER, PASSWORD),
            &mut World::with_camera(FakeCamera::new(USER, "otra")).env()
        )
    );
    assert!(!rejected.contains(PASSWORD), "{rejected}");
}

/// FR-005: cada solicitud autenticada lleva el usuario y el digest de lo que la persona escribio.
/// El usuario ingresado no es `admin`, para que un intento con las credenciales "de fabrica"
/// (`admin` y cualquier clave) se note.
#[test]
fn only_authenticated_requests_with_the_users_credentials_are_sent() {
    const ENTERED_USER: &str = "papa";
    const ENTERED_PASSWORD: &str = "equivocada";
    let mut world = World::with_camera(FakeCamera::new(ENTERED_USER, PASSWORD));
    let mut store = Store::default();

    store
        .add_camera(
            &entrance(),
            creds(ENTERED_USER, ENTERED_PASSWORD),
            &mut world.env(),
        )
        .unwrap_err();

    let requests = world.camera.requests.borrow();
    let tokens: Vec<_> = requests
        .iter()
        .filter_map(|body| wsse_token(body).map(|token| (body, token)))
        .collect();
    assert!(!tokens.is_empty(), "ninguna solicitud autenticada");
    for (body, token) in &tokens {
        assert_eq!(token.username, ENTERED_USER, "{body}");
        assert_eq!(
            token.digest,
            password_digest(&token.nonce, &token.created, ENTERED_PASSWORD),
            "{body}"
        );
        assert!(!body.contains(ENTERED_PASSWORD), "{body}");
    }
    assert!(requests.iter().any(|b| b.contains("GetDeviceInformation")));
}

/// El digest de las solicitudes no se compara solo contra `password_digest` (que tambien usa el
/// doble de camara): con nonce y hora deterministas, el primer digest es un valor fijo calculado
/// aparte (`base64(sha1(nonce + created + password))`, con `openssl`/`hashlib`, no con este codigo).
#[test]
fn the_first_authenticated_request_carries_a_digest_computed_independently() {
    const NONCE_B64: &str = "AAAAAAAAAAwAAAAAAAAADQ==";
    const CREATED: &str = "2024-03-09T14:30:05Z";
    const DIGEST: &str = "p10ardcbE6AjRezoPzEElo/Ez1U=";
    let mut world = World::new();
    let mut store = Store::default();

    store
        .add_camera(&entrance(), creds(USER, PASSWORD), &mut world.env())
        .unwrap();

    let requests = world.camera.requests.borrow();
    let token = requests.iter().find_map(|body| wsse_token(body)).unwrap();
    assert_eq!(token.nonce, NONCE_B64);
    assert_eq!(token.created, CREATED);
    assert_eq!(token.digest, DIGEST);
}

#[test]
fn a_password_with_accents_and_symbols_is_validated_and_saved() {
    let tricky = "Contraseña-ñandú_€&<>\"'!";
    let mut world = World::with_camera(FakeCamera::new("niño-ü", tricky));
    let mut store = Store::default();

    let result = store.add_camera(&entrance(), creds("niño-ü", tricky), &mut world.env());

    assert_eq!(result, Ok(()));
    assert_eq!(
        world.reload().cameras()[0].credentials.password().expose(),
        tricky
    );
}

#[test]
fn a_camera_that_changed_ip_is_updated_by_device_id_without_duplicating_or_asking_again() {
    let (mut world, mut store) = saved_world();
    let moved = discovered(&entrance().device_id.0, Ipv4Addr::new(192, 168, 1, 77));

    let result = store.refresh_address(&moved, &mut world.env());

    assert_eq!(result, Ok(()));
    assert_eq!(store.cameras().len(), 1);
    assert_eq!(store.cameras()[0].service_url, moved.service_url);
    assert_eq!(world.reload().cameras()[0].service_url, moved.service_url);
}

#[test]
fn the_seventeenth_camera_is_rejected() {
    let mut world = World::new();
    let mut store = Store::default();
    for n in 0..MAX_CAMERAS {
        let camera = discovered(
            &format!("urn:uuid:cam-{n}"),
            Ipv4Addr::new(192, 168, 1, 100 + n as u8),
        );
        store
            .add_camera(&camera, creds(USER, PASSWORD), &mut world.env())
            .unwrap();
    }

    let extra = discovered("urn:uuid:cam-extra", Ipv4Addr::new(192, 168, 1, 200));
    let result = store.add_camera(&extra, creds(USER, PASSWORD), &mut world.env());

    assert_eq!(result, Err(StoreError::LimitReached));
    assert_eq!(store.cameras().len(), MAX_CAMERAS);
}

#[test]
fn renaming_with_an_invalid_name_is_rejected_and_changes_nothing() {
    let (mut world, mut store) = saved_world();
    let before = world.file();

    let result = store.rename_camera(&entrance().device_id, "Sala\nPrincipal", &mut world.env());

    assert!(
        matches!(result, Err(StoreError::InvalidName(_))),
        "{result:?}"
    );
    assert_eq!(world.file(), before);
}

#[test]
fn a_valid_rename_is_persisted_in_the_file() {
    let (mut world, mut store) = saved_world();

    let result = store.rename_camera(&entrance().device_id, "Garaje", &mut world.env());

    assert_eq!(result, Ok(()));
    assert!(world.file().contains("Garaje"));
    assert_eq!(world.reload().cameras()[0].name.as_str(), "Garaje");
}

#[test]
fn a_device_without_h264_profiles_is_rejected_as_incompatible() {
    let mut camera = FakeCamera::new(USER, PASSWORD);
    camera.profiles = crate::doubles::PROFILES_JPEG_ONLY;
    let mut world = World::with_camera(camera);
    let mut store = Store::default();

    let result = store.add_camera(&entrance(), creds(USER, PASSWORD), &mut world.env());

    assert_eq!(
        result,
        Err(StoreError::Camera(CameraError::NoCompatibleStream))
    );
    assert!(user_message(CameraError::NoCompatibleStream)
        .contains("no ofrece video en formato compatible"));
    assert!(store.cameras().is_empty());
}
