//! US3: ver todas las cámaras en vivo en una cuadrícula (A12-A17).

use std::rc::Rc;
use std::time::Duration;

use nvr_domain::camera::{
    CameraName, Codec, Credentials, DeviceId, RtspUri, SavedCamera, StreamSelection,
};
use nvr_domain::layout::grid_for;
use nvr_domain::ports::{Clock, DecoderFactory, Frame, StreamError};
use nvr_domain::session::{CameraSession, CameraStatus, SessionEnv};
use nvr_domain::store::{initial_screen, load_store, InitialScreen};

use crate::doubles::{
    FakeClock, FakeDecoders, FakeFeed, FakeProtector, FakeRng, FeedMode, MemoryStorage,
    SlowDecoders,
};

/// Tope de pasos de una espera, para que una sesión trabada falle en vez de colgar la prueba.
const STEP_CAP: usize = 1_000;

fn saved_camera(n: u8) -> SavedCamera {
    SavedCamera {
        device_id: DeviceId(format!("urn:uuid:aaaaaaaa-0000-4000-8000-00000000000{n}")),
        name: CameraName::parse(&format!("Cámara {n}")).unwrap(),
        service_url: format!("http://192.168.1.{n}/onvif/device_service"),
        credentials: Credentials::new("admin", "clave-Secreta").unwrap(),
        streams: StreamSelection {
            grid_uri: RtspUri::parse(&format!("rtsp://192.168.1.{n}:554/sub")).unwrap(),
            full_uri: RtspUri::parse(&format!("rtsp://192.168.1.{n}:554/main")).unwrap(),
            codec: Codec::H264,
        },
        auth_failed: false,
        extra: Default::default(),
    }
}

/// Una cámara de la vista en vivo: su sesión, sus dobles y los cuadros que llegaron al buzón.
struct LiveCamera {
    feed: FakeFeed,
    session: CameraSession,
    decoders: Box<dyn DecoderFactory>,
    rng: FakeRng,
    frames: Vec<Frame>,
}

/// La vista en vivo: varias sesiones sobre un mismo reloj simulado.
struct LiveWorld {
    clock: Rc<FakeClock>,
    cameras: Vec<LiveCamera>,
}

impl LiveWorld {
    fn with_cameras(count: u8) -> Self {
        let clock = Rc::new(FakeClock::new());
        let cameras = (1..=count)
            .map(|n| LiveCamera {
                feed: FakeFeed::new(&clock),
                session: CameraSession::new(&saved_camera(n)),
                decoders: Box::new(FakeDecoders),
                rng: FakeRng(u64::from(n)),
                frames: Vec::new(),
            })
            .collect();
        LiveWorld { clock, cameras }
    }

    /// Da pasos a todas las sesiones hasta que `done` se cumpla (con un tope de pasos).
    fn step_until(&mut self, done: impl Fn(&LiveWorld) -> bool) {
        for _ in 0..STEP_CAP {
            if done(self) {
                return;
            }
            self.step_all(1);
        }
    }

    /// Da `steps` pasos a cada sesión, una tras otra.
    fn step_all(&mut self, steps: usize) {
        for _ in 0..steps {
            for camera in &mut self.cameras {
                let frames = &mut camera.frames;
                camera.session.step(&mut SessionEnv {
                    source: &camera.feed,
                    decoders: camera.decoders.as_ref(),
                    clock: &*self.clock,
                    rng: &mut camera.rng,
                    sink: &mut |frame| frames.push(frame),
                });
            }
        }
    }
}

#[test]
fn four_saved_cameras_have_four_live_sessions_delivering_frames() {
    let mut world = LiveWorld::with_cameras(4);

    world.step_all(5);

    for camera in &world.cameras {
        assert_eq!(camera.session.status(), CameraStatus::Live);
        assert!(camera.frames.len() >= 2, "frames: {}", camera.frames.len());
    }
}

#[test]
fn a_camera_silent_for_ten_seconds_goes_no_signal_while_the_others_keep_delivering() {
    let mut world = LiveWorld::with_cameras(4);
    world.step_all(3);
    let delivered: Vec<usize> = world.cameras.iter().map(|c| c.frames.len()).collect();
    world.cameras[1].feed.set_mode(FeedMode::Stalled);

    while world.cameras[1].session.status() == CameraStatus::Live
        && world.clock.elapsed() < Duration::from_secs(30)
    {
        world.step_all(1);
    }

    assert_eq!(world.cameras[1].session.status(), CameraStatus::NoSignal);
    assert_eq!(world.clock.elapsed(), Duration::from_secs(10));
    for (i, camera) in world.cameras.iter().enumerate().filter(|(i, _)| *i != 1) {
        assert_eq!(camera.session.status(), CameraStatus::Live, "camera {i}");
        assert!(
            camera.frames.len() > delivered[i],
            "camera {i} kept delivering"
        );
    }
}

#[test]
fn a_camera_that_comes_back_reconnects_by_itself_in_under_30_seconds() {
    let mut world = LiveWorld::with_cameras(2);
    world.step_all(3);
    world.cameras[0].feed.set_mode(FeedMode::Stalled);
    world.step_until(|w| w.cameras[0].session.status() == CameraStatus::NoSignal);
    world.cameras[0].feed.set_mode(FeedMode::Down);
    let opened_before = world.cameras[0].feed.opened().len();
    let outage_ends = world.clock.elapsed() + Duration::from_secs(12);
    world.step_until(|w| w.clock.elapsed() >= outage_ends);
    assert_ne!(world.cameras[0].session.status(), CameraStatus::Live);
    let retries = world.cameras[0].feed.opened().len() - opened_before;
    assert!(
        retries <= 4,
        "no martilla a la cámara: {retries} intentos en 12 s"
    );

    world.cameras[0].feed.set_mode(FeedMode::Live);
    let back = world.clock.elapsed();
    world.step_until(|w| w.cameras[0].session.status() == CameraStatus::Live);

    assert_eq!(world.cameras[0].session.status(), CameraStatus::Live);
    assert!(world.clock.elapsed() - back < Duration::from_secs(30));
    assert_eq!(world.cameras[1].session.status(), CameraStatus::Live);
}

const ASPECT: f32 = 16.0 / 9.0;
const CAMERA_COUNTS: [usize; 7] = [1, 2, 4, 5, 8, 9, 16];
const WINDOWS: [(f32, f32); 6] = [
    (1920.0, 1080.0),
    (1280.0, 720.0),
    (1024.0, 768.0),
    (800.0, 600.0),
    (600.0, 900.0),
    (400.0, 1000.0),
];

/// Área del recuadro de la mejor cuadrícula posible, buscada por fuerza bruta.
fn best_cell_area(count: usize, window_w: f32, window_h: f32) -> f32 {
    (1..=count)
        .map(|cols| {
            let rows = count.div_ceil(cols);
            let width = (window_w / cols as f32).min(window_h / rows as f32 * ASPECT);
            width * width / ASPECT
        })
        .fold(0.0, f32::max)
}

#[test]
fn the_grid_maximizes_the_cell_area_and_keeps_16_9_for_any_window_size() {
    for count in CAMERA_COUNTS {
        for (window_w, window_h) in WINDOWS {
            let grid = grid_for(count, window_w, window_h, ASPECT);
            let case = format!("{count} cámaras en {window_w}x{window_h}: {grid:?}");

            assert!(grid.cols as usize * grid.rows as usize >= count, "{case}");
            assert!(
                (grid.rows as usize - 1) * (grid.cols as usize) < count,
                "{case}"
            );
            assert!((grid.cell_w / grid.cell_h - ASPECT).abs() < 1e-3, "{case}");
            assert!(grid.cols as f32 * grid.cell_w <= window_w + 0.01, "{case}");
            assert!(grid.rows as f32 * grid.cell_h <= window_h + 0.01, "{case}");
            let area = grid.cell_w * grid.cell_h;
            assert!(
                area >= best_cell_area(count, window_w, window_h) * 0.999,
                "{case}"
            );
        }
    }
}

#[test]
fn without_saved_cameras_the_initial_screen_is_the_welcome() {
    let loaded = load_store(&MemoryStorage::default(), &FakeProtector);

    assert_eq!(initial_screen(&loaded.store), InitialScreen::Welcome);
}

#[test]
fn zooming_a_live_camera_switches_to_the_full_stream_and_going_back_restores_the_grid() {
    let camera = saved_camera(1);
    let (grid, full) = (
        camera.streams.grid_uri.as_str(),
        camera.streams.full_uri.as_str(),
    );
    let mut world = LiveWorld::with_cameras(1);
    world.step_until(|w| w.cameras[0].session.status() == CameraStatus::Live);

    world.cameras[0].session.set_zoomed(true);
    world.step_until(|w| w.cameras[0].session.status() == CameraStatus::Live);
    assert_eq!(world.cameras[0].feed.opened(), vec![grid, full]);

    world.cameras[0].session.set_zoomed(false);
    world.step_until(|w| w.cameras[0].session.status() == CameraStatus::Live);
    assert_eq!(world.cameras[0].feed.opened(), vec![grid, full, grid]);
}

/// Una cámara cuyo stream se abre con `error`, tras un minuto de reloj simulado y varios pasos más.
fn world_where_one_camera_fails_with(error: StreamError) -> LiveWorld {
    let mut world = LiveWorld::with_cameras(2);
    *world.cameras[0].feed.0.open_error.borrow_mut() = Some(error);
    world.step_all(3);
    world.clock.sleep(Duration::from_secs(60));
    world.step_all(5);
    world
}

#[test]
fn a_camera_that_is_not_h264_is_unsupported_and_is_never_retried() {
    let world = world_where_one_camera_fails_with(StreamError::UnsupportedCodec);

    assert_eq!(world.cameras[0].session.status(), CameraStatus::Unsupported);
    assert_eq!(world.cameras[0].feed.opened().len(), 1);
    assert_eq!(world.cameras[1].session.status(), CameraStatus::Live);
}

#[test]
fn rejected_credentials_leave_the_camera_auth_failed_and_are_never_retried() {
    let world = world_where_one_camera_fails_with(StreamError::CredentialsRejected);

    assert_eq!(world.cameras[0].session.status(), CameraStatus::AuthFailed);
    assert_eq!(world.cameras[0].feed.opened().len(), 1);
    assert_eq!(world.cameras[1].session.status(), CameraStatus::Live);
}

#[test]
fn decoding_over_the_budget_lowers_the_fps_of_that_session_only_and_reports_it() {
    let mut world = LiveWorld::with_cameras(2);
    // 100 ms por cuadro: por encima de los 66 ms de presupuesto a 15 fps.
    world.cameras[0].decoders =
        Box::new(SlowDecoders::new(&world.clock, Duration::from_millis(100)));
    assert_eq!(world.cameras[0].session.target_fps(), 15);
    assert!(!world.cameras[0].session.load_reduced());

    world.step_until(|w| w.cameras[0].session.target_fps() < 15);

    assert_eq!(world.cameras[0].session.target_fps(), 10);
    assert!(world.cameras[0].session.load_reduced());
    assert_eq!(world.cameras[1].session.target_fps(), 15);
    assert!(!world.cameras[1].session.load_reduced());
    assert_eq!(world.cameras[0].session.status(), CameraStatus::Live);
}
