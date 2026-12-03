//! US5 (feature 002): cámaras con video H.265 (A1-A13). Los límites externos (red, cámara, reloj) son
//! dobles; los decodificadores son los reales (OpenH264 y libde265) alimentados con los clips de
//! `tests/fixtures/video/`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use nvr_domain::camera::{
    CameraName, Codec, Credentials, DeviceId, RtspUri, SavedCamera, StreamSelection,
};
use nvr_domain::discovery::camera_from_address;
use nvr_domain::messages::store_message;
use nvr_domain::ports::{
    AccessUnit, CameraError, Clock, DecodeError, DecoderFactory, Frame, FrameDecoder,
    SoapTransport, StreamError, VideoSource, VideoStream,
};
use nvr_domain::session::{CameraSession, CameraStatus, SessionEnv};
use nvr_domain::store::{load_store, Env, Store, StoreError};
use nvr_infra::h264::OpenH264Decoder;
use nvr_infra::h265::De265Decoder;

use crate::doubles::{
    FakeCamera, FakeClock, FakeProtector, FakeRng, FakeRtsp, MemoryStorage,
    PROFILES_EQUAL_RESOLUTION, PROFILES_H264_SUB_H265_MAIN, PROFILES_H265_MAIN_SUB,
    PROFILES_JPEG_ONLY,
};

const USER: &str = "admin";
const PASSWORD: &str = "clave-Secreta";

/// Agrega por dirección escrita la cámara que hablan `soap` y `rtsp`; devuelve el resultado, el
/// almacén en memoria y el archivo que quedó escrito.
fn add_by_address(
    soap: &dyn SoapTransport,
    rtsp: &FakeRtsp,
) -> (Result<(), StoreError>, Store, MemoryStorage) {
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
    let typed = camera_from_address("192.168.1.50:8080", &[]).expect("dirección válida");
    let result = store.add_camera(&typed, Credentials::new(USER, PASSWORD).unwrap(), &mut env);
    (result, store, storage)
}

fn onvif_camera_with(profiles: &'static str) -> FakeCamera {
    let mut camera = FakeCamera::new(USER, PASSWORD);
    camera.profiles = profiles;
    camera
}

/// Los `ProfileToken` por los que se pidió un `GetStreamUri`.
fn requested_tokens(camera: &FakeCamera) -> Vec<String> {
    camera
        .requests
        .borrow()
        .iter()
        .filter(|body| body.contains("GetStreamUri"))
        .filter_map(|body| {
            let (_, rest) = body.split_once("<trt:ProfileToken>")?;
            Some(rest.split_once("</trt:ProfileToken>")?.0.to_string())
        })
        .collect()
}

#[test]
fn a_camera_without_onvif_whose_rtsp_paths_are_h265_is_added_by_ip_and_saved_as_h265() {
    let mut rtsp = FakeRtsp::with_video_on(USER, PASSWORD, &[]);
    rtsp.h265_paths = vec!["/onvif1".to_string(), "/onvif2".to_string()];

    let (result, store, storage) = add_by_address(&crate::doubles::NoOnvif, &rtsp);

    assert_eq!(result, Ok(()));
    assert_eq!(store.cameras()[0].streams.codec, Codec::H265);
    let file = storage.content.borrow().clone().unwrap();
    assert!(
        file.contains(r#""codec": "h265""#) || file.contains(r#""codec":"h265""#),
        "{file}"
    );
    let reloaded = load_store(&storage, &FakeProtector).store;
    assert_eq!(reloaded.cameras()[0].streams.codec, Codec::H265);
}

#[test]
fn an_onvif_camera_with_only_h265_profiles_is_added_with_grid_the_smallest_and_full_the_largest() {
    let onvif = onvif_camera_with(PROFILES_H265_MAIN_SUB);
    let rtsp = FakeRtsp::none();

    let (result, store, _) = add_by_address(&onvif, &rtsp);

    assert_eq!(result, Ok(()));
    let saved = &store.cameras()[0];
    assert_eq!(saved.streams.codec, Codec::H265);
    assert_eq!(requested_tokens(&onvif), ["sub", "main"]);
    assert_ne!(saved.streams.grid_uri, saved.streams.full_uri);
    assert!(rtsp.opens.borrow().is_empty(), "con ONVIF no hay plan B");
}

#[test]
fn at_equal_resolution_the_h264_profile_is_saved() {
    let onvif = onvif_camera_with(PROFILES_EQUAL_RESOLUTION);

    let (result, store, _) = add_by_address(&onvif, &FakeRtsp::none());

    assert_eq!(result, Ok(()));
    assert_eq!(store.cameras()[0].streams.codec, Codec::H264);
    assert_eq!(requested_tokens(&onvif), ["avc1080"]);
}

#[test]
fn a_reduced_h264_stream_and_an_h265_main_give_an_h264_grid_and_an_h265_full() {
    let onvif = onvif_camera_with(PROFILES_H264_SUB_H265_MAIN);

    let (result, store, _) = add_by_address(&onvif, &FakeRtsp::none());

    assert_eq!(result, Ok(()));
    assert_eq!(requested_tokens(&onvif), ["sub", "hevc"]);
    assert_eq!(store.cameras()[0].streams.codec, Codec::H264);
}

#[test]
fn an_mjpeg_camera_is_still_rejected_with_the_spanish_message() {
    let mut mjpeg_rtsp = FakeRtsp::with_video_on(USER, PASSWORD, &[]);
    mjpeg_rtsp.other_codec_paths = vec!["/onvif1".to_string()];
    let results = [
        add_by_address(&onvif_camera_with(PROFILES_JPEG_ONLY), &FakeRtsp::none()),
        add_by_address(&crate::doubles::NoOnvif, &mjpeg_rtsp),
    ];

    for (result, store, storage) in results {
        let error = result.expect_err("el formato no es compatible");
        assert_eq!(error, StoreError::Camera(CameraError::NoCompatibleStream));
        assert!(store_message(&error).contains("no ofrece video en formato compatible"));
        assert!(store.cameras().is_empty());
        assert!(storage.content.borrow().is_none(), "no se escribe nada");
    }
}

// ---- Sesiones en vivo con los decodificadores reales ----

const H264_CLIP: &[u8] = include_bytes!("../fixtures/video/clip_640x360.h264");
const H265_CLIP: &[u8] = include_bytes!("../fixtures/video/clip_320x180.h265");
const H265_10_BIT_CLIP: &[u8] = include_bytes!("../fixtures/video/clip_64x64_yuv420p10le.h265");
const STEP_CAP: usize = 1_000;

/// Parte un clip Annex-B en unidades de acceso: cada una termina en su NAL de imagen (`is_picture`
/// recibe el primer byte de la cabecera de la NAL) y arrastra delante los conjuntos de parámetros.
fn access_units(clip: &[u8], is_picture: fn(u8) -> bool) -> Vec<AccessUnit> {
    let starts: Vec<usize> = (0..clip.len().saturating_sub(3))
        .filter(|&i| clip[i..i + 3] == [0, 0, 1])
        .map(|i| if i > 0 && clip[i - 1] == 0 { i - 1 } else { i })
        .collect();
    let mut units = Vec::new();
    let mut current = Vec::new();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(clip.len());
        let nal = &clip[start..end];
        let header = nal.iter().position(|&b| b == 1).unwrap() + 1;
        current.extend_from_slice(nal);
        if is_picture(nal[header]) {
            units.push(AccessUnit(std::mem::take(&mut current)));
        }
    }
    units
}

fn clip_units(codec: &Codec) -> Vec<AccessUnit> {
    match codec {
        Codec::H265 => access_units(H265_CLIP, |b| (b >> 1) & 0x3f < 32),
        _ => access_units(H264_CLIP, |b| matches!(b & 0x1f, 1 | 5)),
    }
}

/// Tamaño del cuadro que da cada clip.
const H265_SIZE: (u32, u32) = (320, 180);
const H264_SIZE: (u32, u32) = (640, 360);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Entrega las unidades del clip en bucle.
    Live,
    /// Conectada sin enviar datos: cada lectura agota su plazo y avanza el reloj.
    Stalled,
    /// Apagada: abrir falla y el stream abierto se cierra.
    Down,
    /// Entrega unidades truncadas y bytes basura.
    Garbage,
    /// Entrega H.265 válido pero en un formato que el decodificador rechaza (10 bits).
    Undecodable,
}

/// La cámara y la red: repite un clip por RTSP, anuncia su códec y obedece al modo.
struct ClipState {
    mode: Cell<Mode>,
    clock: Rc<FakeClock>,
    codec: RefCell<Codec>,
    opened: RefCell<Vec<String>>,
    open_error: RefCell<Option<StreamError>>,
}

struct ClipFeed(Rc<ClipState>);

impl ClipFeed {
    fn new(clock: &Rc<FakeClock>, codec: Codec) -> Self {
        ClipFeed(Rc::new(ClipState {
            mode: Cell::new(Mode::Live),
            clock: Rc::clone(clock),
            codec: RefCell::new(codec),
            opened: RefCell::new(Vec::new()),
            open_error: RefCell::new(None),
        }))
    }

    fn set_mode(&self, mode: Mode) {
        self.0.mode.set(mode);
    }

    fn opened(&self) -> Vec<String> {
        self.0.opened.borrow().clone()
    }
}

struct ClipStream {
    state: Rc<ClipState>,
    units: Vec<AccessUnit>,
    next: usize,
}

impl VideoSource for ClipFeed {
    fn open(
        &self,
        uri: &RtspUri,
        _creds: &Credentials,
    ) -> Result<Box<dyn VideoStream>, StreamError> {
        self.0.opened.borrow_mut().push(uri.as_str().to_string());
        if let Some(error) = self.0.open_error.borrow().clone() {
            return Err(error);
        }
        if self.0.mode.get() == Mode::Down {
            return Err(StreamError::Unreachable);
        }
        let codec = self.0.codec.borrow().clone();
        Ok(Box::new(ClipStream {
            state: Rc::clone(&self.0),
            units: clip_units(&codec),
            next: 0,
        }))
    }
}

impl VideoStream for ClipStream {
    fn codec(&self) -> Codec {
        self.state.codec.borrow().clone()
    }

    fn next_access_unit(&mut self, timeout: Duration) -> Result<AccessUnit, StreamError> {
        let n = self.next;
        self.next += 1;
        match self.state.mode.get() {
            Mode::Live => Ok(self.units[n % self.units.len()].clone()),
            Mode::Stalled => {
                self.state.clock.sleep(timeout);
                Err(StreamError::Timeout)
            }
            Mode::Down => Err(StreamError::Closed),
            Mode::Undecodable => {
                let units = access_units(H265_10_BIT_CLIP, |b| (b >> 1) & 0x3f < 32);
                Ok(units[n % units.len()].clone())
            }
            Mode::Garbage => {
                let real = &self.units[n % self.units.len()].0;
                Ok(AccessUnit(if n % 2 == 0 {
                    real[..real.len() / 2].to_vec()
                } else {
                    // Una NAL con cabecera de SPS (H.265) o de rebanada (H.264) y cuerpo basura.
                    let header: [u8; 2] = if n % 4 == 1 {
                        [0x42, 0x01]
                    } else {
                        [0x41, 0x01]
                    };
                    let mut noise = vec![0, 0, 0, 1];
                    noise.extend(header);
                    noise.extend((0..200).map(|i| (i * 37 + n * 11) as u8));
                    noise
                }))
            }
        }
    }
}

/// Decodificador real que, si se pide, consume `cost` del reloj simulado por unidad (carga).
struct RealDecoder {
    inner: Box<dyn FrameDecoder>,
    load: Option<(Rc<FakeClock>, Duration)>,
}

impl RealDecoder {
    fn weigh(&self) {
        if let Some((clock, cost)) = &self.load {
            clock.sleep(*cost);
        }
    }
}

impl FrameDecoder for RealDecoder {
    fn decode(&mut self, unit: &AccessUnit) -> Result<Option<Frame>, DecodeError> {
        self.weigh();
        self.inner.decode(unit)
    }

    fn decode_skipping(&mut self, unit: &AccessUnit) -> Result<(), DecodeError> {
        self.weigh();
        self.inner.decode_skipping(unit)
    }
}

/// Fábrica con OpenH264 y libde265 reales; recuerda qué códecs se pidieron.
#[derive(Default)]
struct RealDecoders {
    asked: RefCell<Vec<Codec>>,
    load: Option<(Rc<FakeClock>, Duration)>,
}

impl DecoderFactory for RealDecoders {
    fn decoder_for(&self, codec: &Codec) -> Result<Box<dyn FrameDecoder>, DecodeError> {
        self.asked.borrow_mut().push(codec.clone());
        let inner: Box<dyn FrameDecoder> = match codec {
            Codec::H264 => Box::new(OpenH264Decoder::new()?),
            Codec::H265 => Box::new(De265Decoder::new()?),
            Codec::Unsupported(_) => return Err(DecodeError),
        };
        Ok(Box::new(RealDecoder {
            inner,
            load: self.load.clone(),
        }))
    }
}

fn saved_camera(n: u8, codec: Codec) -> SavedCamera {
    SavedCamera {
        device_id: DeviceId(format!("urn:uuid:bbbbbbbb-0000-4000-8000-00000000000{n}")),
        name: CameraName::parse(&format!("Cámara {n}")).unwrap(),
        service_url: format!("http://192.168.1.{n}/onvif/device_service"),
        credentials: Credentials::new(USER, PASSWORD).unwrap(),
        streams: StreamSelection {
            grid_uri: RtspUri::parse(&format!("rtsp://192.168.1.{n}:554/sub")).unwrap(),
            full_uri: RtspUri::parse(&format!("rtsp://192.168.1.{n}:554/main")).unwrap(),
            codec,
        },
        auth_failed: false,
        extra: Default::default(),
    }
}

/// Una cámara de la vista en vivo: su sesión, su red y los cuadros que llegaron.
struct Cam {
    feed: ClipFeed,
    session: CameraSession,
    decoders: RealDecoders,
    rng: FakeRng,
    frames: Vec<Frame>,
}

struct World {
    clock: Rc<FakeClock>,
    cams: Vec<Cam>,
}

impl World {
    fn new() -> Self {
        World {
            clock: Rc::new(FakeClock::new()),
            cams: Vec::new(),
        }
    }

    /// Agrega una cámara guardada como `saved` cuyo stream anuncia `announced`.
    fn with_camera(mut self, saved: Codec, announced: Codec) -> Self {
        let n = self.cams.len() as u8 + 1;
        self.cams.push(Cam {
            feed: ClipFeed::new(&self.clock, announced),
            session: CameraSession::new(&saved_camera(n, saved)),
            decoders: RealDecoders::default(),
            rng: FakeRng(u64::from(n)),
            frames: Vec::new(),
        });
        self
    }

    fn step_all(&mut self, steps: usize) {
        for _ in 0..steps {
            for cam in &mut self.cams {
                let frames = &mut cam.frames;
                cam.session.step(&mut SessionEnv {
                    source: &cam.feed,
                    decoders: &cam.decoders,
                    clock: &*self.clock,
                    rng: &mut cam.rng,
                    sink: &mut |frame| frames.push(frame),
                });
            }
        }
    }

    fn step_until(&mut self, done: impl Fn(&World) -> bool) {
        for _ in 0..STEP_CAP {
            if done(self) {
                return;
            }
            self.step_all(1);
        }
        panic!("la condición no se cumplió en {STEP_CAP} pasos");
    }

    fn live(&self, cam: usize) -> bool {
        self.cams[cam].session.status() == CameraStatus::Live
    }
}

fn assert_frames_of_size(frames: &[Frame], (width, height): (u32, u32)) {
    assert!(!frames.is_empty(), "no llegó ningún cuadro");
    for frame in frames {
        assert_eq!((frame.width, frame.height), (width, height));
        assert_eq!(frame.rgba.len(), (width * height * 4) as usize);
    }
}

#[test]
fn an_h265_session_goes_live_and_delivers_rgba_frames_of_the_video_size() {
    let mut world = World::new().with_camera(Codec::H265, Codec::H265);

    world.step_until(|w| w.live(0) && w.cams[0].frames.len() >= 5);

    assert_frames_of_size(&world.cams[0].frames, H265_SIZE);
    assert_eq!(*world.cams[0].decoders.asked.borrow(), [Codec::H265]);
}

#[test]
fn zooming_an_h265_camera_opens_its_full_stream_and_keeps_delivering_frames() {
    let mut world = World::new().with_camera(Codec::H265, Codec::H265);
    world.step_until(|w| w.live(0));
    let before = world.cams[0].frames.len();

    world.cams[0].session.set_zoomed(true);
    world.step_until(|w| w.live(0) && w.cams[0].frames.len() > before + 2);

    assert_eq!(
        world.cams[0].feed.opened(),
        [
            "rtsp://192.168.1.1:554/sub".to_string(),
            "rtsp://192.168.1.1:554/main".to_string()
        ]
    );
    assert_frames_of_size(&world.cams[0].frames, H265_SIZE);
}

#[test]
fn an_h264_and_an_h265_camera_are_live_together_and_one_failing_does_not_affect_the_other() {
    let mut world = World::new()
        .with_camera(Codec::H264, Codec::H264)
        .with_camera(Codec::H265, Codec::H265);
    world.step_until(|w| w.live(0) && w.live(1));
    assert_frames_of_size(&world.cams[0].frames, H264_SIZE);
    assert_frames_of_size(&world.cams[1].frames, H265_SIZE);

    for (failing, healthy) in [(1, 0), (0, 1)] {
        world.cams[failing].feed.set_mode(Mode::Down);
        world.step_until(|w| w.cams[failing].session.status() == CameraStatus::NoSignal);
        let delivered = world.cams[healthy].frames.len();
        world.step_all(5);

        assert!(world.live(healthy), "la cámara {healthy} sigue en vivo");
        assert!(world.cams[healthy].frames.len() > delivered);
        world.cams[failing].feed.set_mode(Mode::Live);
        world.step_until(|w| w.live(failing));
    }
}

#[test]
fn an_h265_camera_that_loses_the_signal_goes_no_signal_and_reconnects_with_a_new_decoder() {
    let mut world = World::new().with_camera(Codec::H265, Codec::H265);
    world.step_until(|w| w.live(0));
    assert_eq!(world.cams[0].decoders.asked.borrow().len(), 1);

    world.cams[0].feed.set_mode(Mode::Stalled);
    world.step_until(|w| w.cams[0].session.status() == CameraStatus::NoSignal);
    assert_eq!(world.clock.elapsed(), Duration::from_secs(10));
    world.cams[0].feed.set_mode(Mode::Live);
    let before = world.cams[0].frames.len();
    world.step_until(|w| w.live(0) && w.cams[0].frames.len() > before);

    assert_eq!(
        *world.cams[0].decoders.asked.borrow(),
        [Codec::H265, Codec::H265]
    );
    assert_eq!(world.cams[0].feed.opened().len(), 2);
    assert!(world.clock.elapsed() < Duration::from_secs(30));
    assert_frames_of_size(&world.cams[0].frames, H265_SIZE);
}

#[test]
fn under_load_an_h265_camera_drops_from_15_to_10_fps_and_reports_it_like_an_h264_one() {
    let mut world = World::new()
        .with_camera(Codec::H265, Codec::H265)
        .with_camera(Codec::H265, Codec::H265)
        .with_camera(Codec::H264, Codec::H264);
    // 100 ms por unidad: por encima de los 66 ms de presupuesto a 15 fps.
    world.cams[0].decoders.load = Some((Rc::clone(&world.clock), Duration::from_millis(100)));
    world.cams[2].decoders.load = Some((Rc::clone(&world.clock), Duration::from_millis(100)));
    assert!(!world.cams[0].session.load_reduced());

    world
        .step_until(|w| w.cams[0].session.target_fps() < 15 && w.cams[2].session.target_fps() < 15);

    for loaded in [0, 2] {
        assert_eq!(
            world.cams[loaded].session.target_fps(),
            10,
            "cámara {loaded}"
        );
        assert!(world.cams[loaded].session.load_reduced(), "cámara {loaded}");
        assert!(world.live(loaded));
    }
    assert_eq!(world.cams[1].session.target_fps(), 15);
    assert!(!world.cams[1].session.load_reduced());
    assert_frames_of_size(&world.cams[0].frames, H265_SIZE);
}

/// Un `cameras.json` de la v1: sin campos de la v2, códec `"h264"`, contraseña protegida con
/// `FakeProtector` (XOR 0x5A) de "clave-Secreta".
const V1_FILE: &str = r#"{"version":1,"cameras":[{"device_id":"urn:uuid:bbbbbbbb-0000-4000-8000-000000000001","name":"Entrada","service_url":"http://192.168.1.1/onvif/device_service","username":"admin","password_protected":"OTY7LD93CT85KD8uOw==","grid_uri":"rtsp://192.168.1.1:554/sub","full_uri":"rtsp://192.168.1.1:554/main","codec":"h264"}]}"#;

#[test]
fn a_v1_file_is_read_and_its_cameras_go_live_with_the_h264_decoder() {
    let storage = MemoryStorage::default();
    *storage.content.borrow_mut() = Some(V1_FILE.to_string());

    let loaded = load_store(&storage, &FakeProtector);

    assert_eq!(loaded.warnings, Vec::new());
    let camera = &loaded.store.cameras()[0];
    assert_eq!(camera.streams.codec, Codec::H264);
    let mut world = World::new().with_camera(Codec::H264, Codec::H264);
    world.cams[0].session = CameraSession::new(camera);
    world.step_until(|w| w.live(0));
    assert_frames_of_size(&world.cams[0].frames, H264_SIZE);
    assert_eq!(*world.cams[0].decoders.asked.borrow(), [Codec::H264]);
}

#[test]
fn damaged_h265_data_never_panics_the_camera_recovers_and_the_other_one_keeps_live() {
    let mut world = World::new()
        .with_camera(Codec::H265, Codec::H265)
        .with_camera(Codec::H265, Codec::H265);
    world.step_until(|w| w.live(0) && w.live(1));

    world.cams[0].feed.set_mode(Mode::Garbage);
    let healthy_before = world.cams[1].frames.len();
    world.step_all(40);
    world.cams[0].feed.set_mode(Mode::Undecodable);
    world.step_all(40);

    assert!(world.live(1), "la otra cámara sigue en vivo");
    assert!(world.cams[1].frames.len() > healthy_before + 40);
    world.cams[0].feed.set_mode(Mode::Live);
    let before = world.cams[0].frames.len();
    world.step_until(|w| w.live(0) && w.cams[0].frames.len() > before + 3);
    assert_frames_of_size(&world.cams[0].frames, H265_SIZE);
}

#[test]
fn a_camera_saved_as_h265_whose_stream_is_now_h264_is_viewed_with_the_h264_decoder() {
    let mut world = World::new().with_camera(Codec::H265, Codec::H264);

    world.step_until(|w| w.live(0) && w.cams[0].frames.len() >= 3);

    assert_frames_of_size(&world.cams[0].frames, H264_SIZE);
    assert_eq!(*world.cams[0].decoders.asked.borrow(), [Codec::H264]);
}
