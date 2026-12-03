//! Pantalla de búsqueda de cámaras y su hilo de trabajo.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use std::time::Duration;

use eframe::egui;
use nvr_domain::camera::DeviceId;
use nvr_domain::discovery::{
    camera_from_address, discover_cameras, DiscoveredCamera, DiscoveryOutcome, DiscoveryProgress,
};
use nvr_domain::messages::{address_message, discovery_message};
use nvr_domain::ports::{DiscoveryTransport, Rng};

/// Estado que el hilo de búsqueda comparte con la interfaz.
#[derive(Debug, Default)]
struct Shared {
    progress: Option<DiscoveryProgress>,
    outcome: Option<DiscoveryOutcome>,
}

/// Búsqueda en un hilo aparte; se cancela y se espera al soltarla.
pub struct SearchWorker {
    cancel: Arc<AtomicBool>,
    shared: Arc<Mutex<Shared>>,
    handle: Option<JoinHandle<()>>,
}

impl SearchWorker {
    pub fn start(
        transport: Box<dyn DiscoveryTransport + Send>,
        mut rng: Box<dyn Rng + Send>,
        saved: Vec<DeviceId>,
    ) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(Shared::default()));
        let handle = {
            let cancel = Arc::clone(&cancel);
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || {
                let progress_shared = Arc::clone(&shared);
                let outcome = discover_cameras(
                    transport.as_ref(),
                    rng.as_mut(),
                    &saved,
                    &mut |p| progress_shared.lock().unwrap().progress = Some(p),
                    &cancel,
                );
                shared.lock().unwrap().outcome = Some(outcome);
            })
        };
        SearchWorker {
            cancel,
            shared,
            handle: Some(handle),
        }
    }

    /// Último avance informado, si hay.
    pub fn progress(&self) -> Option<DiscoveryProgress> {
        self.shared.lock().unwrap().progress
    }

    /// Resultado final, cuando la búsqueda terminó.
    pub fn outcome(&self) -> Option<DiscoveryOutcome> {
        self.shared.lock().unwrap().outcome.clone()
    }
}

impl Drop for SearchWorker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Fracción (0..=1) de la barra de progreso; sin avance informado, vacía.
fn progress_fraction(progress: Option<DiscoveryProgress>) -> f32 {
    progress.map_or(0.0, |p| p.sent as f32 / p.total.max(1) as f32)
}

/// Texto del botón de búsqueda: "Reintentar" si ya hubo un resultado.
fn search_button_label(has_result: bool) -> &'static str {
    if has_result {
        "Reintentar"
    } else {
        "Buscar cámaras"
    }
}

/// Línea de una cámara encontrada, con la marca de las ya agregadas.
fn camera_row_text(camera: &DiscoveredCamera) -> String {
    let saved = if camera.already_saved {
        " (ya agregada)"
    } else {
        ""
    };
    format!("{} - {}{}", camera.display_name, camera.address, saved)
}

/// Solo las cámaras aún no guardadas ofrecen "Agregar".
fn can_add(camera: &DiscoveredCamera) -> bool {
    !camera.already_saved
}

/// Botón "Agregar" de una fila: solo se dibuja si la cámara puede agregarse; devuelve si se pulsó.
fn add_clicked(camera: &DiscoveredCamera, draw_button: impl FnOnce() -> bool) -> bool {
    can_add(camera) && draw_button()
}

/// Transporte y aleatoriedad para una búsqueda nueva.
pub type SearchEnv = (Box<dyn DiscoveryTransport + Send>, Box<dyn Rng + Send>);

/// Pantalla de búsqueda: botón, progreso, cancelar, lista y estado vacío.
pub struct SearchScreen {
    make_env: Box<dyn Fn() -> SearchEnv>,
    worker: Option<SearchWorker>,
    last: Option<DiscoveryOutcome>,
    saved: Vec<DeviceId>,
    saved_services: Vec<(DeviceId, String)>,
    picked: Option<DiscoveredCamera>,
    address_input: String,
    address_message: Option<String>,
}

impl SearchScreen {
    pub fn new(make_env: Box<dyn Fn() -> SearchEnv>) -> Self {
        SearchScreen {
            make_env,
            worker: None,
            last: None,
            saved: Vec::new(),
            saved_services: Vec::new(),
            picked: None,
            address_input: String::new(),
            address_message: None,
        }
    }

    /// Cámaras guardadas con su URL de servicio, para reconocer una IP ya agregada.
    pub fn set_saved_services(&mut self, saved: Vec<(DeviceId, String)>) {
        self.saved_services = saved;
    }

    /// Botón "Agregar por IP": una dirección válida pasa a ser la cámara elegida; si no, se
    /// muestra el motivo y no se elige nada.
    fn submit_address(&mut self) {
        self.address_message = None;
        match camera_from_address(&self.address_input, &self.saved_services) {
            Ok(camera) if camera.already_saved => {
                self.address_message = Some("Esa cámara ya está agregada.".to_string());
            }
            Ok(camera) => self.picked = Some(camera),
            Err(error) => self.address_message = Some(address_message(error)),
        }
    }

    /// Cámaras ya guardadas, para marcarlas en la próxima búsqueda.
    pub fn set_saved(&mut self, saved: Vec<DeviceId>) {
        self.saved = saved;
    }

    /// Cámara que el usuario eligió agregar, si la hay.
    pub fn take_picked(&mut self) -> Option<DiscoveredCamera> {
        self.picked.take()
    }

    fn start(&mut self) {
        let (transport, rng) = (self.make_env)();
        self.last = None;
        self.worker = Some(SearchWorker::start(transport, rng, self.saved.clone()));
    }

    /// Si la búsqueda en curso terminó, guarda su resultado y suelta el trabajador.
    fn collect_outcome(&mut self) {
        if let Some(outcome) = self.worker.as_ref().and_then(SearchWorker::outcome) {
            self.last = Some(outcome);
            self.worker = None;
        }
    }

    /// Botón "Cancelar": suelta el trabajador (cancela y espera) y deja el resultado cancelado.
    fn cancel(&mut self) {
        self.worker = None;
        self.last = Some(DiscoveryOutcome::Cancelled);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.collect_outcome();
        ui.heading("Cámaras de la casa");
        if let Some(worker) = &self.worker {
            let fraction = progress_fraction(worker.progress());
            ui.add(egui::ProgressBar::new(fraction).text("Buscando cámaras..."));
            let cancel = ui.button("Cancelar").clicked();
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            if cancel {
                self.cancel();
            }
            return;
        }
        if ui
            .button(search_button_label(self.last.is_some()))
            .clicked()
        {
            self.start();
        }
        ui.horizontal(|ui| {
            ui.label("Dirección IP:");
            ui.text_edit_singleline(&mut self.address_input);
            if ui.button("Agregar por IP").clicked() {
                self.submit_address();
            }
        });
        if let Some(message) = &self.address_message {
            ui.colored_label(egui::Color32::from_rgb(200, 120, 0), message);
        }
        match &self.last {
            Some(DiscoveryOutcome::Found(cameras)) => {
                for camera in cameras {
                    ui.horizontal(|ui| {
                        ui.label(camera_row_text(camera));
                        if add_clicked(camera, || ui.button("Agregar").clicked()) {
                            self.picked = Some(camera.clone());
                        }
                    });
                }
            }
            Some(DiscoveryOutcome::Cancelled) => {
                ui.label("Búsqueda cancelada.");
            }
            Some(other) => {
                ui.label(discovery_message(other).unwrap_or_default());
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;
    use std::sync::atomic::AtomicUsize;
    use std::sync::mpsc::{channel, Sender, TryRecvError};
    use std::time::Duration;

    use nvr_domain::ports::{NetError, RawReply};

    const IFACE: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 10);
    const PROBE_TIME: Duration = Duration::from_millis(150);

    /// Transporte lento que avisa del primer sondeo y cuenta los enviados.
    struct SlowTransport {
        probes: Arc<AtomicUsize>,
        started: Mutex<Sender<()>>,
    }

    impl DiscoveryTransport for SlowTransport {
        fn probe(&self, _: Ipv4Addr, _: &str, _: Duration) -> Result<Vec<RawReply>, NetError> {
            self.probes.fetch_add(1, Ordering::SeqCst);
            let _ = self.started.lock().unwrap().send(());
            std::thread::sleep(PROBE_TIME);
            Ok(Vec::new())
        }

        fn local_interfaces(&self) -> Vec<Ipv4Addr> {
            vec![IFACE]
        }
    }

    struct ZeroRng;

    impl Rng for ZeroRng {
        fn next_u64(&mut self) -> u64 {
            0
        }
    }

    #[test]
    fn dropping_the_worker_cancels_the_search_and_ends_its_thread() {
        let probes = Arc::new(AtomicUsize::new(0));
        let (started_tx, started_rx) = channel();
        let transport = SlowTransport {
            probes: Arc::clone(&probes),
            started: Mutex::new(started_tx),
        };
        let worker = SearchWorker::start(Box::new(transport), Box::new(ZeroRng), Vec::new());
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        drop(worker);

        // `drop` ya volvio: el hilo termino (el transporte, y con el su `Sender`, se soltó),
        // asi que el canal esta desconectado de inmediato, sin esperar con un sleep fijo.
        let mut end = None;
        while end.is_none() {
            end = started_rx.try_recv().err();
        }
        assert_eq!(
            end,
            Some(TryRecvError::Disconnected),
            "el hilo sigue vivo tras drop"
        );
        let after_drop = probes.load(Ordering::SeqCst);
        assert!(
            after_drop < 3,
            "la busqueda no se cancelo: {after_drop} sondeos"
        );
    }

    /// Transporte sin interfaces: la busqueda termina enseguida con "sin red".
    struct NoInterfaces;

    impl DiscoveryTransport for NoInterfaces {
        fn probe(&self, _: Ipv4Addr, _: &str, _: Duration) -> Result<Vec<RawReply>, NetError> {
            Ok(Vec::new())
        }

        fn local_interfaces(&self) -> Vec<Ipv4Addr> {
            Vec::new()
        }
    }

    /// Transporte con una interfaz y sin respuestas: termina enseguida sin camaras.
    struct Quiet;

    impl DiscoveryTransport for Quiet {
        fn probe(&self, _: Ipv4Addr, _: &str, _: Duration) -> Result<Vec<RawReply>, NetError> {
            Ok(Vec::new())
        }

        fn local_interfaces(&self) -> Vec<Ipv4Addr> {
            vec![IFACE]
        }
    }

    fn wait_for_outcome(worker: &SearchWorker) -> DiscoveryOutcome {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(outcome) = worker.outcome() {
                return outcome;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "la busqueda no termino"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn camera(already_saved: bool) -> DiscoveredCamera {
        DiscoveredCamera {
            device_id: DeviceId("urn:uuid:1".to_string()),
            display_name: "Patio".to_string(),
            address: Ipv4Addr::new(192, 168, 1, 20),
            service_url: "http://192.168.1.20/onvif/device_service".to_string(),
            already_saved,
        }
    }

    #[test]
    fn the_add_button_is_drawn_only_for_new_cameras_and_reports_the_click() {
        let mut drawn = false;
        let saved_click = add_clicked(&camera(true), || {
            drawn = true;
            true
        });
        assert!(!saved_click, "una camara guardada no ofrece Agregar");
        assert!(!drawn, "ni siquiera se dibuja el boton");

        assert!(add_clicked(&camera(false), || true));
        assert!(!add_clicked(&camera(false), || false));
    }

    fn screen() -> SearchScreen {
        SearchScreen::new(Box::new(|| (Box::new(Quiet), Box::new(ZeroRng))))
    }

    #[test]
    fn a_finished_worker_exposes_its_outcome_and_its_last_progress() {
        let worker = SearchWorker::start(Box::new(Quiet), Box::new(ZeroRng), Vec::new());

        let outcome = wait_for_outcome(&worker);

        assert_eq!(outcome, DiscoveryOutcome::NoCameras);
        let progress = worker.progress().expect("hubo avance");
        assert_eq!(progress.sent, progress.total);
        assert!(progress.total > 0);
    }

    #[test]
    fn a_search_without_interfaces_ends_with_no_progress_and_the_network_down_outcome() {
        let worker = SearchWorker::start(Box::new(NoInterfaces), Box::new(ZeroRng), Vec::new());

        let outcome = wait_for_outcome(&worker);

        assert_eq!(outcome, DiscoveryOutcome::NetworkDown);
        assert!(worker.progress().is_none());
    }

    fn submit(input: &str, saved: Vec<(DeviceId, String)>) -> SearchScreen {
        let mut screen = screen();
        screen.set_saved_services(saved);
        screen.address_input = input.to_string();
        screen.submit_address();
        screen
    }

    #[test]
    fn a_valid_address_is_picked_like_the_add_button_and_clears_the_message() {
        let mut screen = submit("192.168.1.50:8080", Vec::new());

        let picked = screen.take_picked().expect("la camara queda elegida");
        assert_eq!(
            picked.device_id,
            DeviceId("manual:192.168.1.50:8080".to_string())
        );
        assert_eq!(
            picked.service_url,
            "http://192.168.1.50:8080/onvif/device_service"
        );
        assert_eq!(screen.address_message, None);

        screen.address_message = Some("viejo".to_string());
        screen.address_input = "192.168.1.51".to_string();
        screen.submit_address();
        assert_eq!(
            screen.address_message, None,
            "un exito borra el aviso anterior"
        );
        assert!(screen.take_picked().is_some());
    }

    #[test]
    fn an_invalid_or_public_address_shows_its_message_and_picks_nothing() {
        let mut bad = submit("camara", Vec::new());
        assert!(bad.take_picked().is_none());
        assert_eq!(
            bad.address_message,
            Some(address_message(
                nvr_domain::discovery::AddressError::Invalid
            ))
        );

        let mut public = submit("8.8.8.8", Vec::new());
        assert!(public.take_picked().is_none());
        assert_eq!(
            public.address_message,
            Some(address_message(
                nvr_domain::discovery::AddressError::OutsideLan
            ))
        );
    }

    #[test]
    fn an_address_already_saved_says_so_and_picks_nothing() {
        let saved = vec![(
            DeviceId("urn:uuid:1".to_string()),
            "http://192.168.1.50/onvif/device_service".to_string(),
        )];
        let mut screen = submit("192.168.1.50", saved);
        assert!(screen.take_picked().is_none());
        assert_eq!(
            screen.address_message,
            Some("Esa cámara ya está agregada.".to_string())
        );
    }

    #[test]
    fn the_progress_bar_fraction_is_sent_over_total_and_empty_without_progress() {
        assert_eq!(progress_fraction(None), 0.0);
        let at = |sent, total| progress_fraction(Some(DiscoveryProgress { sent, total }));
        assert_eq!(at(1, 4), 0.25);
        assert_eq!(at(4, 4), 1.0);
        assert_eq!(at(0, 0), 0.0, "total 0 no divide por cero");
    }

    #[test]
    fn the_search_button_offers_retry_only_after_a_result() {
        assert_eq!(search_button_label(false), "Buscar cámaras");
        assert_eq!(search_button_label(true), "Reintentar");
    }

    #[test]
    fn a_camera_row_names_it_and_marks_the_saved_ones_and_only_new_ones_can_be_added() {
        assert_eq!(camera_row_text(&camera(false)), "Patio - 192.168.1.20");
        assert_eq!(
            camera_row_text(&camera(true)),
            "Patio - 192.168.1.20 (ya agregada)"
        );
        assert!(can_add(&camera(false)));
        assert!(!can_add(&camera(true)));
    }

    #[test]
    fn saved_ids_are_remembered_and_the_picked_camera_is_handed_out_once() {
        let mut screen = screen();
        assert!(screen.take_picked().is_none());

        screen.set_saved(vec![DeviceId("urn:uuid:9".to_string())]);
        assert_eq!(screen.saved, [DeviceId("urn:uuid:9".to_string())]);

        screen.picked = Some(camera(false));
        assert_eq!(screen.take_picked(), Some(camera(false)));
        assert!(screen.take_picked().is_none(), "se entrega una sola vez");
    }

    #[test]
    fn starting_a_search_clears_the_previous_result_and_collecting_stores_the_new_one() {
        let mut screen = screen();
        screen.last = Some(DiscoveryOutcome::Cancelled);

        screen.start();

        assert!(screen.last.is_none());
        assert!(screen.worker.is_some());
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while screen.worker.is_some() {
            screen.collect_outcome();
            assert!(
                std::time::Instant::now() < deadline,
                "la busqueda no termino"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(screen.last, Some(DiscoveryOutcome::NoCameras));
    }

    #[test]
    fn collecting_with_no_search_or_an_unfinished_one_changes_nothing() {
        let mut idle = screen();
        idle.collect_outcome();
        assert!(idle.worker.is_none() && idle.last.is_none());
    }

    #[test]
    fn cancelling_drops_the_worker_and_leaves_the_cancelled_outcome() {
        let mut screen = screen();
        screen.start();

        screen.cancel();

        assert!(screen.worker.is_none());
        assert_eq!(screen.last, Some(DiscoveryOutcome::Cancelled));
    }
}
