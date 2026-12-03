//! Sesión de una cámara en la vista en vivo: máquina de estados de `CameraStatus`
//! (data-model.md) manejada paso a paso con los puertos inyectados.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::camera::{Codec, Credentials, RtspUri, SavedCamera};
use crate::ports::{
    Clock, DecoderFactory, Frame, FrameDecoder, Rng, StreamError, VideoSource, VideoStream,
};

/// Plazo de cada lectura del stream y de cada tramo de espera: la sesión vuelve a quien la maneja
/// con esta frecuencia para poder cancelarla.
const READ_TIMEOUT: Duration = Duration::from_millis(500);

/// Sin datos durante este tiempo, la cámara queda sin señal (contracts/onvif-usage.md §3).
const NO_DATA_TIMEOUT: Duration = Duration::from_secs(10);

/// Tope de la espera entre intentos (1, 2, 4, 8 y luego 15 s).
const MAX_WAIT: Duration = Duration::from_secs(15);

/// Fps objetivo inicial de la sesión.
const MAX_FPS: u32 = 15;

/// Escalones de degradación del fps objetivo, de mayor a menor; el último es el piso.
const FPS_STEPS: [u32; 3] = [MAX_FPS, 10, 5];

/// Cuántas decodificaciones promedia la ventana antes de juzgar la carga.
const LOAD_WINDOW: usize = 8;

/// Estado de una cámara en la vista en vivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraStatus {
    Connecting,
    Live,
    NoSignal,
    Unsupported,
    AuthFailed,
}

/// Puertos que necesita cada paso de la sesión.
pub struct SessionEnv<'a> {
    pub source: &'a dyn VideoSource,
    pub decoders: &'a dyn DecoderFactory,
    pub clock: &'a dyn Clock,
    pub rng: &'a mut dyn Rng,
    pub sink: &'a mut dyn FnMut(Frame),
}

/// Stream abierto y el decodificador creado para su códec: viven y mueren juntos.
struct Link {
    stream: Box<dyn VideoStream>,
    decoder: Box<dyn FrameDecoder>,
}

/// Sesión de una cámara guardada.
pub struct CameraSession {
    status: CameraStatus,
    grid_uri: RtspUri,
    full_uri: RtspUri,
    /// Ampliada: se abre el stream completo en vez del de la cuadrícula.
    zoomed: bool,
    credentials: Credentials,
    link: Option<Link>,
    /// Última vez que el stream entregó datos (o se abrió).
    last_data: Instant,
    /// Cuándo se vuelve a intentar tras perder la señal.
    retry_at: Instant,
    /// Intentos fallidos seguidos desde la última vez que hubo señal.
    failures: u32,
    /// Fps objetivo; baja por escalones si decodificar no cabe en el presupuesto (FR-018).
    target_fps: u32,
    /// Duración de las últimas decodificaciones (ventana móvil).
    decode_times: VecDeque<Duration>,
    /// Cuándo llegó la unidad del último cuadro entregado al sink.
    last_delivered: Option<Instant>,
}

impl CameraSession {
    pub fn new(camera: &SavedCamera) -> Self {
        let status = if camera.auth_failed {
            CameraStatus::AuthFailed
        } else if matches!(camera.streams.codec, Codec::Unsupported(_)) {
            CameraStatus::Unsupported
        } else {
            CameraStatus::Connecting
        };
        CameraSession {
            status,
            grid_uri: camera.streams.grid_uri.clone(),
            full_uri: camera.streams.full_uri.clone(),
            zoomed: false,
            credentials: camera.credentials.clone(),
            link: None,
            last_data: Instant::now(),
            retry_at: Instant::now(),
            failures: 0,
            target_fps: MAX_FPS,
            decode_times: VecDeque::new(),
            last_delivered: None,
        }
    }

    pub fn status(&self) -> CameraStatus {
        self.status
    }

    /// Cuadros por segundo objetivo de la sesión.
    pub fn target_fps(&self) -> u32 {
        self.target_fps
    }

    /// `true` si la carga obligó a bajar el fps objetivo.
    pub fn load_reduced(&self) -> bool {
        self.target_fps < MAX_FPS
    }

    /// `Unsupported` y `AuthFailed` no se reintentan solos: la sesión ya no tiene nada que hacer.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.status,
            CameraStatus::Unsupported | CameraStatus::AuthFailed
        )
    }

    /// Amplía o restaura la cámara: cambia de stream (full o grid) y vuelve a conectar.
    pub fn set_zoomed(&mut self, zoomed: bool) {
        if zoomed == self.zoomed {
            return;
        }
        self.zoomed = zoomed;
        if matches!(self.status, CameraStatus::Connecting | CameraStatus::Live) {
            self.link = None;
            self.status = CameraStatus::Connecting;
        }
    }

    fn uri(&self) -> &RtspUri {
        if self.zoomed {
            &self.full_uri
        } else {
            &self.grid_uri
        }
    }

    /// Da pasos hasta que `until` (consultada tras cada paso, con acceso a la sesión) lo pida.
    pub fn run(&mut self, env: &mut SessionEnv, until: &mut dyn FnMut(&mut CameraSession) -> bool) {
        loop {
            self.step(env);
            let stop = until(self);
            if stop || self.is_terminal() {
                break;
            }
        }
    }

    /// Un paso: espera, abre el stream o lee una unidad de acceso (como mucho `READ_TIMEOUT`).
    pub fn step(&mut self, env: &mut SessionEnv) {
        match self.status {
            CameraStatus::Unsupported | CameraStatus::AuthFailed => {}
            CameraStatus::NoSignal => self.wait_to_retry(env.clock),
            CameraStatus::Connecting | CameraStatus::Live => match self.link.take() {
                None => self.open_stream(env),
                Some(link) => self.read_stream(link, env),
            },
        }
    }

    fn wait_to_retry(&mut self, clock: &dyn Clock) {
        let now = clock.now();
        if now < self.retry_at {
            clock.sleep((self.retry_at - now).min(READ_TIMEOUT));
        }
        if clock.now() >= self.retry_at {
            self.status = CameraStatus::Connecting;
        }
    }

    fn open_stream(&mut self, env: &mut SessionEnv) {
        match env.source.open(self.uri(), &self.credentials) {
            Ok(stream) => match env.decoders.decoder_for(&stream.codec()) {
                Ok(decoder) => {
                    self.link = Some(Link { stream, decoder });
                    self.last_data = env.clock.now();
                }
                Err(_) => self.status = CameraStatus::Unsupported,
            },
            Err(error) => self.fail(error, env),
        }
    }

    fn read_stream(&mut self, mut link: Link, env: &mut SessionEnv) {
        match link.stream.next_access_unit(READ_TIMEOUT) {
            Ok(unit) => {
                let arrived = env.clock.now();
                self.last_data = arrived;
                let deliver = self.is_due(arrived);
                let decoded = if deliver {
                    link.decoder.decode(&unit)
                } else {
                    link.decoder.decode_skipping(&unit).map(|()| None)
                };
                self.record_decode_time(env.clock.now() - arrived);
                if let Ok(Some(frame)) = decoded {
                    self.last_delivered = Some(arrived);
                    (env.sink)(frame);
                    self.status = CameraStatus::Live;
                    self.failures = 0;
                }
                self.link = Some(link);
            }
            Err(StreamError::Timeout) if env.clock.now() - self.last_data < NO_DATA_TIMEOUT => {
                self.link = Some(link);
            }
            Err(error) => self.fail(error, env),
        }
    }

    /// Con el fps reducido, un cuadro solo se entrega si pasó al menos 1 / fps desde el último
    /// entregado; sin reducción se entregan todos (FR-018).
    fn is_due(&self, now: Instant) -> bool {
        match self.last_delivered {
            Some(last) if self.load_reduced() => {
                now.duration_since(last) >= Duration::from_secs(1) / self.target_fps
            }
            _ => true,
        }
    }

    /// Anota cuánto tardó una decodificación; con la ventana llena, si el promedio supera el
    /// presupuesto (1 / fps objetivo) baja al siguiente escalón de fps y empieza una ventana nueva.
    fn record_decode_time(&mut self, took: Duration) {
        self.decode_times.push_back(took);
        if self.decode_times.len() < LOAD_WINDOW {
            return;
        }
        let average = self.decode_times.iter().sum::<Duration>() / LOAD_WINDOW as u32;
        self.decode_times.clear();
        if average > Duration::from_secs(1) / self.target_fps {
            if let Some(lower) = FPS_STEPS.iter().find(|fps| **fps < self.target_fps) {
                self.target_fps = *lower;
            }
        }
    }

    /// Un fallo del stream: terminal si no hay códec o credenciales válidas; si no, sin señal.
    fn fail(&mut self, error: StreamError, env: &mut SessionEnv) {
        match error {
            StreamError::UnsupportedCodec => self.status = CameraStatus::Unsupported,
            StreamError::CredentialsRejected => self.status = CameraStatus::AuthFailed,
            _ => self.lose_signal(env.clock, env.rng),
        }
    }

    fn lose_signal(&mut self, clock: &dyn Clock, rng: &mut dyn Rng) {
        self.status = CameraStatus::NoSignal;
        let backoff = Duration::from_secs(1 << self.failures.min(4)).min(MAX_WAIT);
        let jitter = Duration::from_millis(rng.next_u64() % 1_000);
        self.retry_at = clock.now() + backoff + jitter;
        self.failures = self.failures.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{CameraName, Codec, Credentials, DeviceId, RtspUri, StreamSelection};
    use crate::ports::{AccessUnit, DecodeError, StreamError, VideoStream};
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    const GRID_URI: &str = "rtsp://192.168.1.64:554/sub";
    const FULL_URI: &str = "rtsp://192.168.1.64:554/main";

    fn camera() -> SavedCamera {
        SavedCamera {
            device_id: DeviceId("urn:uuid:test".to_string()),
            name: CameraName::parse("Entrada").unwrap(),
            service_url: "http://192.168.1.64/onvif/device_service".to_string(),
            credentials: Credentials::new("admin", "secreta").unwrap(),
            streams: StreamSelection {
                grid_uri: RtspUri::parse(GRID_URI).unwrap(),
                full_uri: RtspUri::parse(FULL_URI).unwrap(),
                codec: Codec::H264,
            },
            auth_failed: false,
            extra: Default::default(),
        }
    }

    fn unit() -> AccessUnit {
        AccessUnit(vec![0, 0, 0, 1, 0x65])
    }

    fn frame() -> Frame {
        Frame {
            width: 2,
            height: 2,
            rgba: vec![7; 16],
        }
    }

    /// Reloj simulado que solo avanza cuando la prueba lo manda.
    struct TestClock {
        start: Instant,
        elapsed: Cell<Duration>,
    }

    impl Clock for TestClock {
        fn now(&self) -> Instant {
            self.start + self.elapsed.get()
        }

        fn unix_secs(&self) -> i64 {
            0
        }

        fn sleep(&self, d: Duration) {
            self.elapsed.set(self.elapsed.get() + d);
        }
    }

    /// Aleatoriedad fija.
    struct FixedRng(u64);

    impl Rng for FixedRng {
        fn next_u64(&mut self) -> u64 {
            self.0
        }
    }

    /// Un intento de abrir el stream: falla o entrega unidades y luego se queda sin datos.
    type Attempt = Result<Vec<Result<AccessUnit, StreamError>>, StreamError>;

    /// Fuente que reparte un intento por cada `open` y recuerda las URI pedidas.
    struct ScriptSource {
        attempts: RefCell<VecDeque<Attempt>>,
        opened: RefCell<Vec<String>>,
        /// Códec que anuncian los streams que abre.
        codec: RefCell<Codec>,
    }

    struct ScriptStream(VecDeque<Result<AccessUnit, StreamError>>, Codec);

    impl VideoSource for ScriptSource {
        fn open(
            &self,
            uri: &crate::camera::RtspUri,
            _creds: &Credentials,
        ) -> Result<Box<dyn VideoStream>, StreamError> {
            self.opened.borrow_mut().push(uri.as_str().to_string());
            match self.attempts.borrow_mut().pop_front() {
                Some(Ok(units)) => Ok(Box::new(ScriptStream(
                    units.into(),
                    self.codec.borrow().clone(),
                ))),
                Some(Err(error)) => Err(error),
                None => Err(StreamError::Unreachable),
            }
        }
    }

    impl VideoStream for ScriptStream {
        fn codec(&self) -> Codec {
            self.1.clone()
        }

        fn next_access_unit(&mut self, _timeout: Duration) -> Result<AccessUnit, StreamError> {
            self.0.pop_front().unwrap_or(Err(StreamError::Timeout))
        }
    }

    /// Decodificador que responde en orden y, agotado, da un cuadro por unidad; si tiene costo,
    /// cada llamada consume ese tiempo del reloj simulado.
    struct ScriptDecoder(
        VecDeque<Result<Option<Frame>, DecodeError>>,
        Option<(Rc<TestClock>, Duration)>,
        Skipped,
    );

    /// Cuántas unidades se decodificaron sin convertir a RGBA, y cuántas con conversión.
    #[derive(Default)]
    struct Skipped {
        skipped: usize,
        converted: usize,
    }

    impl FrameDecoder for ScriptDecoder {
        fn decode(&mut self, _unit: &AccessUnit) -> Result<Option<Frame>, DecodeError> {
            if let Some((clock, cost)) = &self.1 {
                clock.sleep(*cost);
            }
            self.2.converted += 1;
            self.0.pop_front().unwrap_or_else(|| Ok(Some(frame())))
        }

        fn decode_skipping(&mut self, _unit: &AccessUnit) -> Result<(), DecodeError> {
            if let Some((clock, cost)) = &self.1 {
                clock.sleep(*cost);
            }
            self.2.skipped += 1;
            self.0
                .pop_front()
                .unwrap_or_else(|| Ok(Some(frame())))
                .map(|_| ())
        }
    }

    /// El decodificador del guion, compartido entre la fábrica y la prueba.
    struct SharedDecoder(Rc<RefCell<ScriptDecoder>>);

    impl FrameDecoder for SharedDecoder {
        fn decode(&mut self, unit: &AccessUnit) -> Result<Option<Frame>, DecodeError> {
            self.0.borrow_mut().decode(unit)
        }

        fn decode_skipping(&mut self, unit: &AccessUnit) -> Result<(), DecodeError> {
            self.0.borrow_mut().decode_skipping(unit)
        }
    }

    /// Fábrica que entrega siempre el decodificador del guion y recuerda qué códecs se pidieron.
    struct ScriptFactory {
        decoder: Rc<RefCell<ScriptDecoder>>,
        asked: RefCell<Vec<Codec>>,
        /// Si está activa, la fábrica no tiene decodificador para nada.
        unavailable: Cell<bool>,
    }

    impl DecoderFactory for ScriptFactory {
        fn decoder_for(&self, codec: &Codec) -> Result<Box<dyn FrameDecoder>, DecodeError> {
            self.asked.borrow_mut().push(codec.clone());
            if self.unavailable.get() {
                return Err(DecodeError);
            }
            Ok(Box::new(SharedDecoder(Rc::clone(&self.decoder))))
        }
    }

    /// Una sesión con todos sus dobles.
    struct Rig {
        session: CameraSession,
        source: ScriptSource,
        decoder: Rc<RefCell<ScriptDecoder>>,
        factory: ScriptFactory,
        clock: Rc<TestClock>,
        rng: FixedRng,
        frames: Vec<Frame>,
    }

    impl Rig {
        fn new(attempts: Vec<Attempt>) -> Self {
            let decoder = Rc::new(RefCell::new(ScriptDecoder(
                VecDeque::new(),
                None,
                Skipped::default(),
            )));
            Rig {
                session: CameraSession::new(&camera()),
                source: ScriptSource {
                    attempts: RefCell::new(attempts.into()),
                    opened: RefCell::new(Vec::new()),
                    codec: RefCell::new(Codec::H264),
                },
                factory: ScriptFactory {
                    decoder: Rc::clone(&decoder),
                    asked: RefCell::new(Vec::new()),
                    unavailable: Cell::new(false),
                },
                decoder,
                clock: Rc::new(TestClock {
                    start: Instant::now(),
                    elapsed: Cell::new(Duration::ZERO),
                }),
                rng: FixedRng(0),
                frames: Vec::new(),
            }
        }

        /// Cada decodificación consume `cost` del reloj simulado.
        fn decode_costs(&mut self, cost: Duration) {
            self.decoder.borrow_mut().1 = Some((Rc::clone(&self.clock), cost));
        }

        /// Desde `Connecting`: un intento que falla y cuánto dura la espera hasta el siguiente.
        fn wait_after_a_failed_attempt(&mut self) -> Duration {
            assert_eq!(self.step(), CameraStatus::NoSignal, "el intento falla");
            let lost_at = self.clock.elapsed.get();
            let mut steps = 0;
            while self.step() == CameraStatus::NoSignal {
                steps += 1;
                assert!(steps < 1_000, "la espera nunca termina");
            }
            self.clock.elapsed.get() - lost_at
        }

        fn run(&mut self, until: &mut dyn FnMut(&mut CameraSession) -> bool) {
            let frames = &mut self.frames;
            self.session.run(
                &mut SessionEnv {
                    source: &self.source,
                    decoders: &self.factory,
                    clock: &*self.clock,
                    rng: &mut self.rng,
                    sink: &mut |f| frames.push(f),
                },
                until,
            );
        }

        fn step(&mut self) -> CameraStatus {
            let frames = &mut self.frames;
            self.session.step(&mut SessionEnv {
                source: &self.source,
                decoders: &self.factory,
                clock: &*self.clock,
                rng: &mut self.rng,
                sink: &mut |f| frames.push(f),
            });
            self.session.status()
        }
    }

    #[test]
    fn connecting_becomes_live_with_the_first_decoded_frame() {
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit()), Ok(unit())])]);
        rig.decoder.borrow_mut().0.push_back(Ok(None));

        assert_eq!(rig.session.status(), CameraStatus::Connecting);
        assert_eq!(rig.step(), CameraStatus::Connecting, "abrir el stream");
        assert_eq!(rig.step(), CameraStatus::Connecting, "unidad sin cuadro");
        assert_eq!(rig.step(), CameraStatus::Live, "primer cuadro");
    }

    #[test]
    fn every_decoded_frame_is_delivered_to_the_sink() {
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit()), Ok(unit()), Ok(unit())])]);
        rig.decoder.borrow_mut().0.push_back(Ok(None));

        for _ in 0..5 {
            rig.step();
        }

        assert_eq!(rig.frames, vec![frame(), frame()]);
    }

    #[test]
    fn live_stays_live_at_9_9_seconds_without_data_and_goes_no_signal_at_10() {
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit())])]);
        rig.step();
        assert_eq!(rig.step(), CameraStatus::Live);

        rig.clock.sleep(Duration::from_millis(9_900));
        assert_eq!(rig.step(), CameraStatus::Live);

        rig.clock.sleep(Duration::from_millis(100));
        assert_eq!(rig.step(), CameraStatus::NoSignal);
    }

    #[test]
    fn a_failure_opening_the_stream_goes_from_connecting_to_no_signal() {
        let mut rig = Rig::new(vec![Err(StreamError::Unreachable)]);

        assert_eq!(rig.session.status(), CameraStatus::Connecting);
        assert_eq!(rig.step(), CameraStatus::NoSignal);
    }

    #[test]
    fn a_missing_rtsp_path_in_a_live_session_is_no_signal_and_retries() {
        let mut rig = Rig::new(vec![Err(StreamError::NotFound), Ok(vec![Ok(unit())])]);

        assert_eq!(rig.step(), CameraStatus::NoSignal);
        let mut steps = 0;
        while rig.step() != CameraStatus::Live && steps < 100 {
            steps += 1;
        }
        assert_eq!(rig.session.status(), CameraStatus::Live);
    }

    #[test]
    fn no_signal_goes_back_to_connecting_when_the_wait_is_over() {
        let mut rig = Rig::new(vec![Err(StreamError::Unreachable), Ok(vec![Ok(unit())])]);
        assert_eq!(rig.step(), CameraStatus::NoSignal);

        let mut steps = 0;
        while rig.step() == CameraStatus::NoSignal {
            steps += 1;
            assert!(steps < 10, "la espera nunca termina");
        }

        assert_eq!(rig.session.status(), CameraStatus::Connecting);
        assert_eq!(rig.clock.elapsed.get(), Duration::from_secs(1));
        assert_eq!(
            rig.source.opened.borrow().len(),
            1,
            "no abre antes de tiempo"
        );
    }

    #[test]
    fn successive_waits_are_1_2_4_and_8_seconds() {
        let mut rig = Rig::new(Vec::new());

        let waits: Vec<Duration> = (0..4).map(|_| rig.wait_after_a_failed_attempt()).collect();

        let seconds = Duration::from_secs;
        assert_eq!(waits, vec![seconds(1), seconds(2), seconds(4), seconds(8)]);
    }

    #[test]
    fn the_wait_is_capped_at_15_seconds() {
        let mut rig = Rig::new(Vec::new());

        let waits: Vec<Duration> = (0..7).map(|_| rig.wait_after_a_failed_attempt()).collect();

        let seconds: Vec<u64> = waits.iter().map(Duration::as_secs).collect();
        assert_eq!(seconds, vec![1, 2, 4, 8, 15, 15, 15]);
    }

    #[test]
    fn the_rng_jitter_adds_between_0_and_1_second_to_each_wait() {
        let mut rig = Rig::new(Vec::new());
        let mut wait_with_rng = |value: u64| {
            rig.rng.0 = value;
            rig.wait_after_a_failed_attempt()
        };

        let waits = [
            wait_with_rng(250),
            wait_with_rng(999),
            wait_with_rng(1_500),
            wait_with_rng(1_000),
        ];

        let millis: Vec<u128> = waits.iter().map(Duration::as_millis).collect();
        assert_eq!(millis, vec![1_250, 2_999, 4_500, 8_000]);
    }

    #[test]
    fn reaching_live_resets_the_next_wait_to_one_second() {
        let mut rig = Rig::new(vec![
            Err(StreamError::Unreachable),
            Err(StreamError::Unreachable),
            Ok(vec![Ok(unit())]),
        ]);
        rig.wait_after_a_failed_attempt();
        rig.wait_after_a_failed_attempt();
        rig.step();
        assert_eq!(rig.step(), CameraStatus::Live);
        rig.clock.sleep(NO_DATA_TIMEOUT);

        let wait = rig.wait_after_a_failed_attempt();

        assert_eq!(wait, Duration::from_secs(1));
    }

    #[test]
    fn by_default_the_session_opens_the_grid_uri() {
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit())])]);

        rig.step();

        assert_eq!(*rig.source.opened.borrow(), vec![GRID_URI]);
    }

    #[test]
    fn zooming_reopens_the_stream_with_the_full_uri_and_unzooming_restores_the_grid() {
        let live = || Ok(vec![Ok(unit())]);
        let mut rig = Rig::new(vec![live(), live(), live()]);
        rig.step();
        assert_eq!(rig.step(), CameraStatus::Live);

        rig.session.set_zoomed(true);
        assert_eq!(rig.session.status(), CameraStatus::Connecting);
        rig.step();
        assert_eq!(rig.step(), CameraStatus::Live);

        rig.session.set_zoomed(false);
        rig.step();
        rig.step();

        assert_eq!(
            *rig.source.opened.borrow(),
            vec![GRID_URI, FULL_URI, GRID_URI]
        );
    }

    #[test]
    fn a_codec_that_is_not_h264_leaves_the_session_unsupported_without_retrying() {
        let mut rig = Rig::new(vec![Err(StreamError::UnsupportedCodec)]);

        assert_eq!(rig.step(), CameraStatus::Unsupported);
        rig.clock.sleep(Duration::from_secs(120));
        for _ in 0..5 {
            assert_eq!(rig.step(), CameraStatus::Unsupported);
        }

        assert_eq!(rig.source.opened.borrow().len(), 1);
    }

    #[test]
    fn rejected_credentials_leave_the_session_auth_failed_without_retrying() {
        let mut rig = Rig::new(vec![Err(StreamError::CredentialsRejected)]);

        assert_eq!(rig.step(), CameraStatus::AuthFailed);
        rig.clock.sleep(Duration::from_secs(120));
        for _ in 0..5 {
            assert_eq!(rig.step(), CameraStatus::AuthFailed);
        }

        assert_eq!(rig.source.opened.borrow().len(), 1);
    }

    #[test]
    fn a_stream_that_closes_while_live_goes_no_signal_at_once() {
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit()), Err(StreamError::Closed)])]);
        rig.step();
        assert_eq!(rig.step(), CameraStatus::Live);

        assert_eq!(rig.step(), CameraStatus::NoSignal);
        assert_eq!(rig.clock.elapsed.get(), Duration::ZERO);
    }

    #[test]
    fn a_saved_camera_that_is_not_h264_starts_unsupported_and_never_opens_a_stream() {
        let mut saved = camera();
        saved.streams.codec = Codec::Unsupported("h265".to_string());
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit())])]);
        rig.session = CameraSession::new(&saved);

        assert_eq!(rig.session.status(), CameraStatus::Unsupported);
        assert_eq!(rig.step(), CameraStatus::Unsupported);
        assert!(rig.source.opened.borrow().is_empty());
    }

    #[test]
    fn on_open_the_session_asks_the_factory_for_the_decoder_of_the_stream_codec() {
        for codec in [Codec::H265, Codec::H264] {
            let mut rig = Rig::new(vec![Ok(vec![Ok(unit())])]);
            *rig.source.codec.borrow_mut() = codec.clone();

            rig.step();
            assert_eq!(rig.step(), CameraStatus::Live);

            assert_eq!(*rig.factory.asked.borrow(), [codec]);
        }
    }

    #[test]
    fn a_saved_h265_camera_starts_connecting_and_opens_its_stream() {
        let mut saved = camera();
        saved.streams.codec = Codec::H265;
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit())])]);
        rig.session = CameraSession::new(&saved);

        assert_eq!(rig.session.status(), CameraStatus::Connecting);
        rig.step();
        assert_eq!(rig.source.opened.borrow().len(), 1);
    }

    #[test]
    fn a_reconnection_asks_the_factory_for_a_new_decoder() {
        let mut rig = Rig::new(vec![
            Ok(vec![Ok(unit()), Err(StreamError::Closed)]),
            Ok(vec![Ok(unit())]),
        ]);
        rig.step();
        rig.step();
        assert_eq!(rig.step(), CameraStatus::NoSignal);
        assert_eq!(rig.factory.asked.borrow().len(), 1);

        for _ in 0..100 {
            if rig.step() == CameraStatus::Live {
                break;
            }
        }

        assert_eq!(rig.factory.asked.borrow().len(), 2);
    }

    #[test]
    fn a_factory_without_a_decoder_for_the_codec_leaves_the_session_unsupported_without_retrying() {
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit())]), Ok(vec![Ok(unit())])]);
        rig.factory.unavailable.set(true);

        assert_eq!(rig.step(), CameraStatus::Unsupported);
        rig.clock.sleep(Duration::from_secs(120));
        for _ in 0..5 {
            assert_eq!(rig.step(), CameraStatus::Unsupported);
        }

        assert_eq!(rig.source.opened.borrow().len(), 1);
        assert_eq!(rig.factory.asked.borrow().len(), 1);
    }

    #[test]
    fn a_saved_camera_with_an_undecryptable_password_starts_auth_failed_and_never_opens() {
        let mut saved = camera();
        saved.auth_failed = true;
        let mut rig = Rig::new(vec![Ok(vec![Ok(unit())])]);
        rig.session = CameraSession::new(&saved);

        assert_eq!(rig.session.status(), CameraStatus::AuthFailed);
        assert_eq!(rig.step(), CameraStatus::AuthFailed);
        assert!(rig.source.opened.borrow().is_empty());
    }

    #[test]
    fn run_keeps_stepping_until_the_caller_asks_to_stop() {
        let units = (0..10).map(|_| Ok(unit())).collect();
        let mut rig = Rig::new(vec![Ok(units)]);
        let mut checks = 0;

        rig.run(&mut |_| {
            checks += 1;
            checks == 4
        });

        assert_eq!(checks, 4);
        assert_eq!(rig.frames.len(), 3, "un paso abre el stream y tres leen");
    }

    #[test]
    fn run_returns_by_itself_when_the_session_becomes_terminal() {
        let mut rig = Rig::new(vec![Err(StreamError::CredentialsRejected)]);
        let mut checks = 0;

        rig.run(&mut |_| {
            checks += 1;
            checks > 1_000
        });

        assert_eq!(rig.session.status(), CameraStatus::AuthFailed);
        assert_eq!(checks, 1, "se detiene en el primer estado terminal");
    }

    /// Una sesión viva cuyo decodificador tarda `cost` por cuadro, tras `frames` cuadros.
    fn rig_after_decoding(cost: Duration, frames: usize) -> Rig {
        let units = (0..frames).map(|_| Ok(unit())).collect();
        let mut rig = Rig::new(vec![Ok(units)]);
        rig.decode_costs(cost);
        for _ in 0..=frames {
            rig.step();
        }
        rig
    }

    #[test]
    fn a_moving_average_of_8_decodes_over_the_budget_lowers_the_target_fps() {
        let ms = Duration::from_millis;
        assert_eq!(CameraSession::new(&camera()).target_fps(), 15);

        let rig = rig_after_decoding(ms(67), 7);
        assert_eq!(rig.session.target_fps(), 15, "con 7 muestras aun no decide");

        let rig = rig_after_decoding(ms(67), 8);
        assert_eq!(rig.session.target_fps(), 10);
        assert!(rig.session.load_reduced());
    }

    #[test]
    fn decoding_within_the_budget_never_changes_the_target_fps() {
        let rig = rig_after_decoding(Duration::from_millis(66), 24);

        assert_eq!(rig.session.target_fps(), 15);
        assert!(!rig.session.load_reduced());
    }

    #[test]
    fn each_step_down_is_judged_against_its_own_budget_and_5_fps_is_the_floor() {
        let ms = Duration::from_millis;
        let mut rig = Rig::new(vec![Ok((0..64).map(|_| Ok(unit())).collect())]);
        let decode = |rig: &mut Rig, cost: Duration, frames: usize| {
            rig.decode_costs(cost);
            for _ in 0..frames {
                rig.step();
            }
            rig.session.target_fps()
        };

        assert_eq!(
            decode(&mut rig, ms(67), 9),
            10,
            "supera los 66 ms de 15 fps"
        );
        assert_eq!(
            decode(&mut rig, ms(100), 8),
            10,
            "100 ms es justo el presupuesto de 10 fps"
        );
        assert_eq!(
            decode(&mut rig, ms(101), 8),
            5,
            "supera los 100 ms de 10 fps"
        );
        assert_eq!(
            decode(&mut rig, Duration::from_secs(1), 16),
            5,
            "5 fps es el piso"
        );
    }

    /// Una sesión que ya bajó a 10 fps (presupuesto de 100 ms) y decodifica sin costo desde ahí.
    fn rig_at_10_fps() -> Rig {
        let mut rig = Rig::new(vec![Ok((0..64).map(|_| Ok(unit())).collect())]);
        rig.decode_costs(Duration::from_millis(67));
        for _ in 0..9 {
            rig.step();
        }
        assert_eq!(rig.session.target_fps(), 10);
        rig.decode_costs(Duration::ZERO);
        rig.decoder.borrow_mut().2 = Skipped::default();
        rig.frames.clear();
        rig.clock.sleep(Duration::from_secs(1));
        rig
    }

    #[test]
    fn at_a_reduced_fps_a_frame_before_the_interval_is_decoded_but_not_converted_or_delivered() {
        let ms = Duration::from_millis;
        let mut rig = rig_at_10_fps();

        rig.step();
        rig.clock.sleep(ms(99));
        rig.step();
        assert_eq!(
            rig.frames.len(),
            1,
            "a 99 ms del ultimo entregado: descartado"
        );
        assert_eq!(rig.decoder.borrow().2.skipped, 1, "igual se decodifica");
        assert_eq!(rig.decoder.borrow().2.converted, 1, "sin conversion a RGBA");

        rig.clock.sleep(ms(1));
        rig.step();
        assert_eq!(
            rig.frames.len(),
            2,
            "a 100 ms exactos del ultimo entregado: pasa"
        );
        assert_eq!(rig.decoder.borrow().2.skipped, 1);
    }

    #[test]
    fn at_15_fps_every_frame_is_delivered_even_if_it_comes_before_the_interval() {
        let mut rig = Rig::new(vec![Ok((0..10).map(|_| Ok(unit())).collect())]);
        rig.step();

        for _ in 0..10 {
            rig.clock.sleep(Duration::from_millis(66));
            rig.step();
        }

        assert_eq!(rig.session.target_fps(), 15);
        assert_eq!(rig.frames.len(), 10);
        assert_eq!(rig.decoder.borrow().2.skipped, 0);
    }
}
