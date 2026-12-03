//! Almacén de cámaras guardadas y sus casos de uso (contracts/config-file.md, domain-ports.md).

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use serde::{Deserialize, Serialize};

use crate::camera::{
    CameraName, Codec, Credentials, DeviceId, NameError, RtspUri, SavedCamera, StreamSelection,
};
use crate::discovery::DiscoveredCamera;
use crate::onvif::inspect_camera;
use crate::ports::{
    CameraError, Clock, ConfigStorage, Rng, SecretProtector, SoapTransport, VideoSource,
};
use crate::probe::probe_rtsp_paths;

/// Versión del formato del archivo que esta app escribe.
const FORMAT_VERSION: u32 = 1;

/// Máximo de cámaras guardadas (límite de v1).
pub const MAX_CAMERAS: usize = 16;

/// Por qué falló un caso de uso del almacén.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    Camera(CameraError),
    LimitReached,
    InvalidName(NameError),
    NotFound,
    ReadOnly,
    Storage,
}

/// Avisos al cargar el almacén.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreWarning {
    CorruptFileQuarantined,
    NewerVersion,
    DuplicateDevice(DeviceId),
    UndecryptablePassword(DeviceId),
}

/// Puertos que necesitan los casos de uso.
pub struct Env<'a> {
    pub soap: &'a dyn SoapTransport,
    /// Video RTSP: el plan B de las cámaras sin ONVIF (FR-021) abre rutas conocidas.
    pub video: &'a dyn VideoSource,
    pub clock: &'a dyn Clock,
    pub rng: &'a mut dyn Rng,
    pub protector: &'a dyn SecretProtector,
    pub storage: &'a dyn ConfigStorage,
}

/// Valida las credenciales por ONVIF; si la cámara no habla ONVIF (`Unreachable` o `ProtocolError`),
/// prueba rutas RTSP conocidas (FR-021). Los demás errores de ONVIF no activan el plan B.
fn inspect_or_probe(
    env: &mut Env,
    service_url: &str,
    creds: &Credentials,
) -> Result<StreamSelection, CameraError> {
    match inspect_camera(env.soap, env.clock, env.rng, service_url, creds) {
        Err(CameraError::Unreachable | CameraError::ProtocolError) => {
            probe_rtsp_paths(env.video, service_url, creds)
        }
        other => other,
    }
}

/// Pantalla con la que arranca la app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitialScreen {
    LiveView,
    Welcome,
}

/// Decide la pantalla de arranque según las cámaras guardadas (FR-015).
pub fn initial_screen(store: &Store) -> InitialScreen {
    if store.cameras.is_empty() {
        InitialScreen::Welcome
    } else {
        InitialScreen::LiveView
    }
}

/// Cámaras guardadas.
#[derive(Debug, Default)]
pub struct Store {
    cameras: Vec<SavedCamera>,
    /// El archivo es de una versión más nueva: no se sobrescribe.
    read_only: bool,
}

/// Almacén cargado con sus avisos.
#[derive(Debug)]
pub struct Loaded {
    pub store: Store,
    pub warnings: Vec<StoreWarning>,
}

/// Un elemento de `cameras` del archivo (contracts/config-file.md).
#[derive(Serialize, Deserialize)]
struct CameraRecord {
    device_id: String,
    name: String,
    service_url: String,
    username: String,
    password_protected: String,
    grid_uri: String,
    full_uri: String,
    codec: String,
    /// Campos que esta versión no conoce, conservados al guardar.
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

/// Raíz del archivo de configuración.
#[derive(Serialize, Deserialize)]
struct FileRecord {
    version: u32,
    cameras: Vec<CameraRecord>,
}

impl CameraRecord {
    fn from_camera(
        camera: &SavedCamera,
        protector: &dyn SecretProtector,
    ) -> Result<Self, StoreError> {
        let blob = protector
            .protect(camera.credentials.password().expose().as_bytes())
            .map_err(|_| StoreError::Storage)?;
        Ok(CameraRecord {
            device_id: camera.device_id.0.clone(),
            name: camera.name.as_str().to_string(),
            service_url: camera.service_url.clone(),
            username: camera.credentials.username().to_string(),
            password_protected: STANDARD.encode(blob),
            grid_uri: camera.streams.grid_uri.as_str().to_string(),
            full_uri: camera.streams.full_uri.as_str().to_string(),
            codec: match &camera.streams.codec {
                Codec::H264 => "h264".to_string(),
                Codec::H265 => "h265".to_string(),
                Codec::Unsupported(name) => name.clone(),
            },
            extra: camera.extra.clone(),
        })
    }

    fn into_camera(self, protector: &dyn SecretProtector) -> Option<SavedCamera> {
        let password = STANDARD
            .decode(&self.password_protected)
            .ok()
            .and_then(|blob| protector.unprotect(&blob).ok())
            .and_then(|plain| String::from_utf8(plain).ok());
        Some(SavedCamera {
            device_id: DeviceId(self.device_id),
            name: CameraName::parse(&self.name).ok()?,
            service_url: self.service_url,
            credentials: Credentials::new(&self.username, password.as_deref().unwrap_or_default())
                .ok()?,
            streams: StreamSelection {
                grid_uri: RtspUri::parse(&self.grid_uri).ok()?,
                full_uri: RtspUri::parse(&self.full_uri).ok()?,
                codec: match self.codec.as_str() {
                    "h264" => Codec::H264,
                    "h265" => Codec::H265,
                    _ => Codec::Unsupported(self.codec),
                },
            },
            auth_failed: password.is_none(),
            extra: self.extra,
        })
    }
}

/// Archivo dañado: se aparta, el almacén arranca vacío y se avisa.
fn quarantined(storage: &dyn ConfigStorage) -> Loaded {
    let _ = storage.quarantine_corrupt();
    Loaded {
        store: Store::default(),
        warnings: vec![StoreWarning::CorruptFileQuarantined],
    }
}

/// Carga el almacén desde el archivo de configuración.
pub fn load_store(storage: &dyn ConfigStorage, protector: &dyn SecretProtector) -> Loaded {
    let record = match storage.read() {
        Err(_) => return quarantined(storage),
        Ok(None) => None,
        Ok(Some(text)) => match serde_json::from_str::<FileRecord>(&text) {
            Ok(file) => Some(file),
            Err(_) => return quarantined(storage),
        },
    };
    let mut warnings = Vec::new();
    let mut cameras: Vec<SavedCamera> = Vec::new();
    let newer = record
        .as_ref()
        .is_some_and(|file| file.version > FORMAT_VERSION);
    if newer {
        warnings.push(StoreWarning::NewerVersion);
    }
    for camera in record
        .into_iter()
        .filter(|_| !newer)
        .flat_map(|file| file.cameras)
        .filter_map(|c| c.into_camera(protector))
    {
        if cameras.iter().any(|c| c.device_id == camera.device_id) {
            warnings.push(StoreWarning::DuplicateDevice(camera.device_id));
        } else {
            if camera.auth_failed {
                warnings.push(StoreWarning::UndecryptablePassword(
                    camera.device_id.clone(),
                ));
            }
            cameras.push(camera);
        }
    }
    Loaded {
        store: Store {
            cameras,
            read_only: newer,
        },
        warnings,
    }
}

impl Store {
    /// Contenido del archivo de configuración, con las contraseñas protegidas.
    pub fn to_json(&self, protector: &dyn SecretProtector) -> Result<String, StoreError> {
        let mut cameras = Vec::new();
        for camera in &self.cameras {
            cameras.push(CameraRecord::from_camera(camera, protector)?);
        }
        serde_json::to_string_pretty(&FileRecord {
            version: FORMAT_VERSION,
            cameras,
        })
        .map_err(|_| StoreError::Storage)
    }

    /// Escribe el archivo completo de forma atómica.
    fn persist(&self, env: &Env) -> Result<(), StoreError> {
        let text = self.to_json(env.protector)?;
        env.storage
            .write_atomic(&text)
            .map_err(|_| StoreError::Storage)
    }

    /// Guarda el estado actual; si falla, vuelve al estado anterior.
    fn commit(&mut self, snapshot: Vec<SavedCamera>, env: &Env) -> Result<(), StoreError> {
        self.persist(env).map_err(|error| {
            self.cameras = snapshot;
            error
        })
    }

    pub fn cameras(&self) -> &[SavedCamera] {
        &self.cameras
    }

    pub fn add_camera(
        &mut self,
        discovered: &DiscoveredCamera,
        creds: Credentials,
        env: &mut Env,
    ) -> Result<(), StoreError> {
        if self.read_only {
            return Err(StoreError::ReadOnly);
        }
        let existing = self
            .cameras
            .iter()
            .position(|c| c.device_id == discovered.device_id);
        if existing.is_none() && self.cameras.len() >= MAX_CAMERAS {
            return Err(StoreError::LimitReached);
        }
        let streams =
            inspect_or_probe(env, &discovered.service_url, &creds).map_err(StoreError::Camera)?;
        let name = CameraName::parse(&discovered.display_name).map_err(StoreError::InvalidName)?;
        let snapshot = self.cameras.clone();
        match existing {
            Some(index) => {
                let camera = &mut self.cameras[index];
                camera.service_url = discovered.service_url.clone();
                camera.credentials = creds;
                camera.streams = streams;
                camera.auth_failed = false;
            }
            None => self.cameras.push(SavedCamera {
                device_id: discovered.device_id.clone(),
                name,
                service_url: discovered.service_url.clone(),
                credentials: creds,
                streams,
                auth_failed: false,
                extra: serde_json::Map::new(),
            }),
        }
        self.commit(snapshot, env)
    }

    /// Cambia usuario y contraseña tras validarlos contra la cámara.
    pub fn update_credentials(
        &mut self,
        id: &DeviceId,
        creds: Credentials,
        env: &mut Env,
    ) -> Result<(), StoreError> {
        let index = self.index_of(id)?;
        inspect_or_probe(env, &self.cameras[index].service_url, &creds)
            .map_err(StoreError::Camera)?;
        let snapshot = self.cameras.clone();
        self.cameras[index].credentials = creds;
        self.cameras[index].auth_failed = false;
        self.commit(snapshot, env)
    }

    pub fn rename_camera(
        &mut self,
        id: &DeviceId,
        name: &str,
        env: &mut Env,
    ) -> Result<(), StoreError> {
        let index = self.index_of(id)?;
        let name = CameraName::parse(name).map_err(StoreError::InvalidName)?;
        let snapshot = self.cameras.clone();
        self.cameras[index].name = name;
        self.commit(snapshot, env)
    }

    pub fn remove_camera(&mut self, id: &DeviceId, env: &mut Env) -> Result<(), StoreError> {
        let index = self.index_of(id)?;
        let snapshot = self.cameras.clone();
        self.cameras.remove(index);
        self.commit(snapshot, env)
    }

    /// Posición de una cámara guardada; el almacén de solo lectura no se modifica.
    fn index_of(&self, id: &DeviceId) -> Result<usize, StoreError> {
        if self.read_only {
            return Err(StoreError::ReadOnly);
        }
        self.cameras
            .iter()
            .position(|c| &c.device_id == id)
            .ok_or(StoreError::NotFound)
    }

    /// La cámara guardada respondió desde otra dirección: actualiza su dirección y streams con
    /// las credenciales ya guardadas, sin pedirlas de nuevo.
    pub fn refresh_address(
        &mut self,
        discovered: &DiscoveredCamera,
        env: &mut Env,
    ) -> Result<(), StoreError> {
        let index = self.index_of(&discovered.device_id)?;
        let streams = inspect_camera(
            env.soap,
            env.clock,
            env.rng,
            &discovered.service_url,
            &self.cameras[index].credentials,
        )
        .map_err(StoreError::Camera)?;
        let snapshot = self.cameras.clone();
        self.cameras[index].service_url = discovered.service_url.clone();
        self.cameras[index].streams = streams;
        self.commit(snapshot, env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{CameraName, Codec, RtspUri, StreamSelection};
    use crate::discovery::DiscoveredCamera;
    use crate::ports::{HttpResponse, NetError, StreamError, VideoStream};
    use crate::ports::{IoError, SecretError};
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use std::cell::{Cell, RefCell};
    use std::time::{Duration, Instant};

    const PASSWORD: &str = "clave-Ñ";
    const XOR: u8 = 0x5A;

    /// Protector reversible que se distingue del texto en claro.
    struct XorProtector;

    impl SecretProtector for XorProtector {
        fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, SecretError> {
            Ok(plain.iter().map(|b| b ^ XOR).collect())
        }

        fn unprotect(&self, blob: &[u8]) -> Result<Vec<u8>, SecretError> {
            Ok(blob.iter().map(|b| b ^ XOR).collect())
        }
    }

    /// Almacenamiento en memoria que cuenta escrituras y cuarentenas.
    #[derive(Default)]
    struct MemStorage {
        content: RefCell<Option<String>>,
        writes: Cell<usize>,
        quarantines: Cell<usize>,
        read_fails: Cell<bool>,
    }

    impl ConfigStorage for MemStorage {
        fn read(&self) -> Result<Option<String>, IoError> {
            if self.read_fails.get() {
                return Err(IoError);
            }
            Ok(self.content.borrow().clone())
        }

        fn write_atomic(&self, content: &str) -> Result<(), IoError> {
            self.writes.set(self.writes.get() + 1);
            *self.content.borrow_mut() = Some(content.to_string());
            Ok(())
        }

        fn quarantine_corrupt(&self) -> Result<(), IoError> {
            self.quarantines.set(self.quarantines.get() + 1);
            *self.content.borrow_mut() = None;
            Ok(())
        }
    }

    fn uri(path: &str) -> RtspUri {
        RtspUri::parse(&format!("rtsp://192.168.1.64:554/{path}")).unwrap()
    }

    fn saved(id: &str, name: &str, password: &str) -> SavedCamera {
        SavedCamera {
            device_id: DeviceId(id.to_string()),
            name: CameraName::parse(name).unwrap(),
            service_url: "http://192.168.1.64/onvif/device_service".to_string(),
            credentials: Credentials::new("admin", password).unwrap(),
            streams: StreamSelection {
                grid_uri: uri("102"),
                full_uri: uri("101"),
                codec: Codec::H264,
            },
            auth_failed: false,
            extra: serde_json::Map::new(),
        }
    }

    fn store_of(cameras: Vec<SavedCamera>) -> Store {
        Store {
            cameras,
            read_only: false,
        }
    }

    fn json_of(store: &Store) -> serde_json::Value {
        serde_json::from_str(&store.to_json(&XorProtector).unwrap()).unwrap()
    }

    #[test]
    fn saving_writes_version_1_and_the_password_as_base64_of_the_protected_blob() {
        let json = json_of(&store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)]));

        let blob: Vec<u8> = PASSWORD.bytes().map(|b| b ^ XOR).collect();
        assert_eq!(json["version"], 1);
        assert_eq!(
            json["cameras"][0]["password_protected"],
            STANDARD.encode(blob)
        );
    }

    #[test]
    fn the_saved_json_contains_neither_the_plain_password_nor_its_plain_base64() {
        let text = store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)])
            .to_json(&XorProtector)
            .unwrap();

        assert!(!text.contains(PASSWORD), "{text}");
        assert!(!text.contains(&STANDARD.encode(PASSWORD)), "{text}");
    }

    fn summary(
        camera: &SavedCamera,
    ) -> (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        Codec,
    ) {
        (
            camera.device_id.0.clone(),
            camera.name.as_str().to_string(),
            camera.service_url.clone(),
            camera.credentials.username().to_string(),
            camera.credentials.password().expose().to_string(),
            camera.streams.grid_uri.as_str().to_string(),
            camera.streams.full_uri.as_str().to_string(),
            camera.streams.codec.clone(),
        )
    }

    fn storage_with(content: &str) -> MemStorage {
        let storage = MemStorage::default();
        *storage.content.borrow_mut() = Some(content.to_string());
        storage
    }

    #[test]
    fn saving_and_loading_again_returns_the_same_cameras() {
        let cameras = vec![
            saved("urn:uuid:1", "Entrada", PASSWORD),
            saved("urn:uuid:2", "Garaje", ""),
        ];
        let text = store_of(cameras.clone()).to_json(&XorProtector).unwrap();

        let loaded = load_store(&storage_with(&text), &XorProtector);

        let got: Vec<_> = loaded.store.cameras().iter().map(summary).collect();
        let want: Vec<_> = cameras.iter().map(summary).collect();
        assert_eq!(got, want);
        assert_eq!(loaded.warnings, Vec::new());
    }

    #[test]
    fn the_codec_is_written_and_read_back_as_h264_h265_or_the_unsupported_name() {
        for (codec, text) in [
            (Codec::H264, "h264"),
            (Codec::H265, "h265"),
            (Codec::Unsupported("mjpeg".to_string()), "mjpeg"),
        ] {
            let mut camera = saved("urn:uuid:1", "Entrada", PASSWORD);
            camera.streams.codec = codec.clone();
            let store = store_of(vec![camera]);
            assert_eq!(json_of(&store)["cameras"][0]["codec"], text);

            let loaded = load_store(
                &storage_with(&store.to_json(&XorProtector).unwrap()),
                &XorProtector,
            );

            assert_eq!(loaded.store.cameras()[0].streams.codec, codec);
        }
    }

    /// Archivo con un campo desconocido en la cámara (de una versión futura de la app).
    fn file_with_unknown_field(protected: &str) -> String {
        format!(
            r#"{{"version":1,"cameras":[{{"device_id":"urn:uuid:1","name":"Entrada","service_url":"http://192.168.1.64/onvif/device_service","username":"admin","password_protected":"{protected}","grid_uri":"rtsp://192.168.1.64:554/102","full_uri":"rtsp://192.168.1.64:554/101","codec":"h264","zoom":{{"preset":3}}}}]}}"#
        )
    }

    #[test]
    fn unknown_camera_fields_are_kept_when_saving() {
        let protected = STANDARD.encode(PASSWORD.bytes().map(|b| b ^ XOR).collect::<Vec<u8>>());
        let loaded = load_store(
            &storage_with(&file_with_unknown_field(&protected)),
            &XorProtector,
        );
        assert_eq!(loaded.store.cameras().len(), 1);

        let json = json_of(&loaded.store);

        assert_eq!(json["cameras"][0]["zoom"]["preset"], 3);
    }

    #[test]
    fn a_duplicate_device_id_keeps_the_first_and_warns() {
        let text = store_of(vec![
            saved("urn:uuid:1", "Primera", PASSWORD),
            saved("urn:uuid:1", "Segunda", PASSWORD),
        ])
        .to_json(&XorProtector)
        .unwrap();

        let loaded = load_store(&storage_with(&text), &XorProtector);

        let names: Vec<&str> = loaded
            .store
            .cameras()
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["Primera"]);
        assert_eq!(
            loaded.warnings,
            [StoreWarning::DuplicateDevice(DeviceId(
                "urn:uuid:1".to_string()
            ))]
        );
    }

    /// Sin video RTSP: toda apertura falla.
    struct NoVideo;

    impl VideoSource for NoVideo {
        fn open(&self, _: &RtspUri, _: &Credentials) -> Result<Box<dyn VideoStream>, StreamError> {
            Err(StreamError::Unreachable)
        }
    }

    /// Puertos que los casos de uso del almacén no deben tocar en estas pruebas.
    struct NoSoap;

    impl SoapTransport for NoSoap {
        fn post(
            &self,
            _: &str,
            _: &str,
            _: Option<&str>,
            _: Duration,
        ) -> Result<HttpResponse, NetError> {
            Err(NetError::Unreachable)
        }
    }

    struct FixedClock(Instant);

    impl Clock for FixedClock {
        fn now(&self) -> Instant {
            self.0
        }

        fn unix_secs(&self) -> i64 {
            1_709_994_600
        }

        fn sleep(&self, _: Duration) {}
    }

    struct CountingRng(u64);

    impl Rng for CountingRng {
        fn next_u64(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn a_newer_file_version_loads_empty_and_the_store_refuses_to_overwrite_it() {
        let text = file_with_unknown_field(&STANDARD.encode(b"x"))
            .replace("\"version\":1", "\"version\":2");
        let storage = storage_with(&text);

        let mut loaded = load_store(&storage, &XorProtector);

        assert!(loaded.store.cameras().is_empty());
        assert_eq!(loaded.warnings, [StoreWarning::NewerVersion]);
        let mut rng = CountingRng(0);
        let mut env = Env {
            soap: &NoSoap,
            video: &NoVideo,
            clock: &FixedClock(Instant::now()),
            rng: &mut rng,
            protector: &XorProtector,
            storage: &storage,
        };
        let result = loaded
            .store
            .remove_camera(&DeviceId("urn:uuid:1".to_string()), &mut env);
        assert_eq!(result, Err(StoreError::ReadOnly));
        assert_eq!(storage.writes.get(), 0);
    }

    #[test]
    fn invalid_json_is_quarantined_loads_empty_and_warns() {
        let storage = storage_with("{ esto no es json");

        let loaded = load_store(&storage, &XorProtector);

        assert!(loaded.store.cameras().is_empty());
        assert_eq!(loaded.warnings, [StoreWarning::CorruptFileQuarantined]);
        assert_eq!(storage.quarantines.get(), 1);
    }

    #[test]
    fn a_read_error_is_treated_like_a_corrupt_file() {
        let storage = MemStorage::default();
        storage.read_fails.set(true);

        let loaded = load_store(&storage, &XorProtector);

        assert!(loaded.store.cameras().is_empty());
        assert_eq!(loaded.warnings, [StoreWarning::CorruptFileQuarantined]);
        assert_eq!(storage.quarantines.get(), 1);
    }

    #[test]
    fn without_a_file_the_store_loads_empty_with_no_warning() {
        let storage = MemStorage::default();

        let loaded = load_store(&storage, &XorProtector);

        assert!(loaded.store.cameras().is_empty());
        assert_eq!(loaded.warnings, Vec::new());
        assert_eq!(storage.quarantines.get(), 0);
    }

    /// Falla al descifrar el blob `BAD` (otro usuario de Windows, otro equipo).
    struct PickyProtector;

    impl SecretProtector for PickyProtector {
        fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, SecretError> {
            XorProtector.protect(plain)
        }

        fn unprotect(&self, blob: &[u8]) -> Result<Vec<u8>, SecretError> {
            if blob == b"BAD" {
                return Err(SecretError);
            }
            XorProtector.unprotect(blob)
        }
    }

    #[test]
    fn an_undecryptable_password_leaves_that_camera_auth_failed_and_loads_the_rest() {
        let mut json = json_of(&store_of(vec![
            saved("urn:uuid:1", "Entrada", PASSWORD),
            saved("urn:uuid:2", "Garaje", PASSWORD),
        ]));
        json["cameras"][1]["password_protected"] = STANDARD.encode(b"BAD").into();
        let storage = storage_with(&json.to_string());

        let loaded = load_store(&storage, &PickyProtector);

        let cameras = loaded.store.cameras();
        assert_eq!(cameras.len(), 2);
        assert!(!cameras[0].auth_failed);
        assert_eq!(cameras[0].credentials.password().expose(), PASSWORD);
        assert!(cameras[1].auth_failed);
        assert_eq!(cameras[1].credentials.password().expose(), "");
        assert_eq!(
            loaded.warnings,
            [StoreWarning::UndecryptablePassword(DeviceId(
                "urn:uuid:2".to_string()
            ))]
        );
    }

    /// Cámara que acepta cualquier credencial (o las rechaza todas con 401) y siempre ofrece un perfil H.264.
    struct OkCamera {
        reject: bool,
        requests: RefCell<Vec<String>>,
    }

    impl OkCamera {
        fn accepting() -> Self {
            OkCamera {
                reject: false,
                requests: RefCell::new(Vec::new()),
            }
        }

        fn rejecting() -> Self {
            OkCamera {
                reject: true,
                ..OkCamera::accepting()
            }
        }
    }

    impl SoapTransport for OkCamera {
        fn post(
            &self,
            url: &str,
            body: &str,
            _: Option<&str>,
            _: Duration,
        ) -> Result<HttpResponse, NetError> {
            self.requests.borrow_mut().push(format!("{url} {body}"));
            let status = if self.reject && !body.contains("GetSystemDateAndTime") {
                401
            } else {
                200
            };
            let xml = if body.contains("GetSystemDateAndTime") {
                "<r><Hour>14</Hour><Minute>30</Minute><Second>0</Second><Year>2024</Year><Month>3</Month><Day>9</Day></r>"
            } else if body.contains("GetDeviceInformation") {
                "<GetDeviceInformationResponse><Model>M</Model><SerialNumber>S</SerialNumber></GetDeviceInformationResponse>"
            } else if body.contains("GetProfiles") {
                "<r><Profiles token=\"p\"><Encoding>H264</Encoding><Width>640</Width><Height>360</Height></Profiles></r>"
            } else {
                "<r><Uri>rtsp://192.168.1.64:554/p</Uri></r>"
            };
            Ok(HttpResponse {
                status,
                body: xml.to_string(),
                www_authenticate: None,
            })
        }
    }

    fn found(id: &str, last_octet: u8) -> DiscoveredCamera {
        DiscoveredCamera {
            device_id: DeviceId(id.to_string()),
            display_name: "Cámara".to_string(),
            address: std::net::Ipv4Addr::new(192, 168, 1, last_octet),
            service_url: format!("http://192.168.1.{last_octet}/onvif/device_service"),
            already_saved: false,
        }
    }

    /// Ejecuta `action` con un `Env` sobre los dobles dados.
    fn with_env<R>(
        camera: &OkCamera,
        storage: &MemStorage,
        action: impl FnOnce(&mut Env) -> R,
    ) -> R {
        let mut rng = CountingRng(0);
        let clock = FixedClock(Instant::now());
        let mut env = Env {
            soap: camera,
            video: &NoVideo,
            clock: &clock,
            rng: &mut rng,
            protector: &XorProtector,
            storage,
        };
        action(&mut env)
    }

    fn creds() -> Credentials {
        Credentials::new("admin", PASSWORD).unwrap()
    }

    #[test]
    fn with_15_cameras_the_16th_can_be_added_and_the_17th_is_rejected() {
        let cameras = (0..15)
            .map(|n| saved(&format!("urn:uuid:{n}"), "Cámara", PASSWORD))
            .collect();
        let mut store = store_of(cameras);
        let (camera, storage) = (OkCamera::accepting(), MemStorage::default());

        let sixteenth = with_env(&camera, &storage, |env| {
            store.add_camera(&found("urn:uuid:16", 16), creds(), env)
        });
        let seventeenth = with_env(&camera, &storage, |env| {
            store.add_camera(&found("urn:uuid:17", 17), creds(), env)
        });

        assert_eq!(sixteenth, Ok(()));
        assert_eq!(store.cameras().len(), 16);
        assert_eq!(seventeenth, Err(StoreError::LimitReached));
        assert_eq!(store.cameras().len(), 16);
    }

    #[test]
    fn adding_a_saved_device_id_updates_its_address_instead_of_duplicating() {
        let mut store = store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)]);
        let (camera, storage) = (OkCamera::accepting(), MemStorage::default());

        let result = with_env(&camera, &storage, |env| {
            store.add_camera(&found("urn:uuid:1", 99), creds(), env)
        });

        assert_eq!(result, Ok(()));
        assert_eq!(store.cameras().len(), 1);
        assert_eq!(
            store.cameras()[0].service_url,
            "http://192.168.1.99/onvif/device_service"
        );
    }

    #[test]
    fn every_change_makes_exactly_one_atomic_write() {
        let first = DeviceId("urn:uuid:1".to_string());
        let mut store = store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)]);
        let (camera, storage) = (OkCamera::accepting(), MemStorage::default());

        with_env(&camera, &storage, |env| {
            store.add_camera(&found("urn:uuid:2", 2), creds(), env)
        })
        .unwrap();
        assert_eq!(storage.writes.get(), 1, "agregar");
        with_env(&camera, &storage, |env| {
            store.rename_camera(&first, "Patio", env)
        })
        .unwrap();
        assert_eq!(storage.writes.get(), 2, "renombrar");
        with_env(&camera, &storage, |env| {
            store.update_credentials(&first, creds(), env)
        })
        .unwrap();
        assert_eq!(storage.writes.get(), 3, "actualizar credenciales");
        with_env(&camera, &storage, |env| {
            store.remove_camera(&DeviceId("urn:uuid:2".to_string()), env)
        })
        .unwrap();
        assert_eq!(storage.writes.get(), 4, "eliminar");
        assert_eq!(store.cameras().len(), 1);
    }

    #[test]
    fn renaming_with_an_invalid_name_leaves_the_store_and_the_file_unchanged() {
        let first = DeviceId("urn:uuid:1".to_string());
        let mut store = store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)]);
        let (camera, storage) = (OkCamera::accepting(), MemStorage::default());

        let result = with_env(&camera, &storage, |env| {
            store.rename_camera(&first, "", env)
        });

        assert_eq!(result, Err(StoreError::InvalidName(NameError::Empty)));
        assert_eq!(store.cameras()[0].name.as_str(), "Entrada");
        assert_eq!(storage.writes.get(), 0);
    }

    #[test]
    fn new_credentials_rejected_by_the_camera_keep_the_previous_password() {
        let first = DeviceId("urn:uuid:1".to_string());
        let mut store = store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)]);
        let (camera, storage) = (OkCamera::rejecting(), MemStorage::default());
        let wrong = Credentials::new("admin", "otra").unwrap();

        let result = with_env(&camera, &storage, |env| {
            store.update_credentials(&first, wrong, env)
        });

        assert_eq!(
            result,
            Err(StoreError::Camera(CameraError::CredentialsRejected))
        );
        assert_eq!(store.cameras()[0].credentials.password().expose(), PASSWORD);
        assert_eq!(storage.writes.get(), 0);
    }

    #[test]
    fn a_saved_camera_seen_at_a_new_address_is_refreshed_with_its_stored_credentials() {
        let mut store = store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)]);
        let (camera, storage) = (OkCamera::accepting(), MemStorage::default());

        let result = with_env(&camera, &storage, |env| {
            store.refresh_address(&found("urn:uuid:1", 77), env)
        });

        assert_eq!(result, Ok(()));
        let saved = &store.cameras()[0];
        assert_eq!(
            saved.service_url,
            "http://192.168.1.77/onvif/device_service"
        );
        assert_eq!(saved.name.as_str(), "Entrada");
        assert_eq!(saved.credentials.password().expose(), PASSWORD);
        assert!(camera
            .requests
            .borrow()
            .iter()
            .all(|r| r.starts_with("http://192.168.1.77/")));
        assert_eq!(storage.writes.get(), 1);
        let unknown = with_env(&camera, &storage, |env| {
            store.refresh_address(&found("urn:uuid:9", 9), env)
        });
        assert_eq!(unknown, Err(StoreError::NotFound));
    }

    #[test]
    fn the_initial_screen_is_live_view_with_a_camera_and_welcome_with_none() {
        let with_one = store_of(vec![saved("urn:uuid:1", "Entrada", PASSWORD)]);
        let empty = store_of(Vec::new());

        assert_eq!(initial_screen(&with_one), InitialScreen::LiveView);
        assert_eq!(initial_screen(&empty), InitialScreen::Welcome);
    }

    /// Cámara sin ONVIF: el servicio SOAP responde algo o nada, y el video abre solo en las rutas dadas.
    struct SoapOf(Result<u16, NetError>);

    impl SoapTransport for SoapOf {
        fn post(
            &self,
            _: &str,
            _: &str,
            _: Option<&str>,
            _: Duration,
        ) -> Result<HttpResponse, NetError> {
            self.0.clone().map(|status| HttpResponse {
                status,
                body: "<a></b>".to_string(),
                www_authenticate: None,
            })
        }
    }

    struct VideoOn {
        paths: Vec<&'static str>,
        opens: Cell<usize>,
    }

    impl VideoOn {
        fn yoosee() -> Self {
            VideoOn {
                paths: vec!["/onvif1", "/onvif2"],
                opens: Cell::new(0),
            }
        }
    }

    impl VideoSource for VideoOn {
        fn open(
            &self,
            uri: &RtspUri,
            _: &Credentials,
        ) -> Result<Box<dyn VideoStream>, StreamError> {
            self.opens.set(self.opens.get() + 1);
            if self.paths.iter().any(|p| uri.as_str().ends_with(p)) {
                Ok(Box::new(NoStream))
            } else {
                Err(StreamError::NotFound)
            }
        }
    }

    struct NoStream;

    impl VideoStream for NoStream {
        fn codec(&self) -> Codec {
            Codec::H264
        }

        fn next_access_unit(
            &mut self,
            _: Duration,
        ) -> Result<crate::ports::AccessUnit, StreamError> {
            Err(StreamError::Closed)
        }
    }

    fn typed_camera() -> DiscoveredCamera {
        DiscoveredCamera {
            device_id: DeviceId("manual:192.168.1.50:8080".to_string()),
            display_name: "Cámara 192.168.1.50".to_string(),
            address: std::net::Ipv4Addr::new(192, 168, 1, 50),
            service_url: "http://192.168.1.50:8080/onvif/device_service".to_string(),
            already_saved: false,
        }
    }

    fn with_plan_b_env<R>(
        soap: &SoapOf,
        video: &VideoOn,
        storage: &MemStorage,
        action: impl FnOnce(&mut Env) -> R,
    ) -> R {
        let mut rng = CountingRng(0);
        let clock = FixedClock(Instant::now());
        let mut env = Env {
            soap,
            video,
            clock: &clock,
            rng: &mut rng,
            protector: &XorProtector,
            storage,
        };
        action(&mut env)
    }

    #[test]
    fn add_camera_falls_back_to_known_rtsp_paths_when_onvif_is_unreachable_or_not_soap() {
        for soap in [SoapOf(Err(NetError::Unreachable)), SoapOf(Ok(200))] {
            let (video, storage) = (VideoOn::yoosee(), MemStorage::default());
            let mut store = Store::default();

            let result = with_plan_b_env(&soap, &video, &storage, |env| {
                store.add_camera(
                    &typed_camera(),
                    Credentials::new("admin", PASSWORD).unwrap(),
                    env,
                )
            });

            assert_eq!(result, Ok(()), "{:?}", soap.0);
            let streams = &store.cameras()[0].streams;
            assert_eq!(streams.full_uri.as_str(), "rtsp://192.168.1.50:554/onvif1");
            assert_eq!(streams.grid_uri.as_str(), "rtsp://192.168.1.50:554/onvif2");
            assert_eq!(storage.writes.get(), 1);
        }
    }

    #[test]
    fn add_camera_does_not_probe_rtsp_when_onvif_rejects_the_credentials() {
        let (video, storage) = (VideoOn::yoosee(), MemStorage::default());
        let mut store = Store::default();

        let result = with_plan_b_env(&SoapOf(Ok(401)), &video, &storage, |env| {
            store.add_camera(
                &typed_camera(),
                Credentials::new("admin", PASSWORD).unwrap(),
                env,
            )
        });

        assert_eq!(
            result,
            Err(StoreError::Camera(CameraError::CredentialsRejected))
        );
        assert_eq!(video.opens.get(), 0);
        assert!(store.cameras().is_empty());
    }

    #[test]
    fn update_credentials_also_falls_back_to_rtsp_and_keeps_the_saved_streams() {
        let mut saved_camera = saved("manual:192.168.1.50:8080", "Patio", "vieja");
        saved_camera.service_url = typed_camera().service_url;
        let mut store = store_of(vec![saved_camera]);
        let (video, storage) = (VideoOn::yoosee(), MemStorage::default());

        let result = with_plan_b_env(
            &SoapOf(Err(NetError::Unreachable)),
            &video,
            &storage,
            |env| {
                store.update_credentials(
                    &DeviceId("manual:192.168.1.50:8080".to_string()),
                    Credentials::new("admin", "nueva").unwrap(),
                    env,
                )
            },
        );

        assert_eq!(result, Ok(()));
        assert!(video.opens.get() > 0);
        assert_eq!(store.cameras()[0].credentials.password().expose(), "nueva");
        assert_eq!(storage.writes.get(), 1);
    }
}
