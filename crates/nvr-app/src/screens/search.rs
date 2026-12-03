//! Pantalla de búsqueda de cámaras y su hilo de trabajo.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use std::time::Duration;

use eframe::egui;
use nvr_domain::camera::DeviceId;
use nvr_domain::discovery::{
    discover_cameras, DiscoveredCamera, DiscoveryOutcome, DiscoveryProgress,
};
use nvr_domain::messages::discovery_message;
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

/// Transporte y aleatoriedad para una búsqueda nueva.
pub type SearchEnv = (Box<dyn DiscoveryTransport + Send>, Box<dyn Rng + Send>);

/// Pantalla de búsqueda: botón, progreso, cancelar, lista y estado vacío.
pub struct SearchScreen {
    make_env: Box<dyn Fn() -> SearchEnv>,
    worker: Option<SearchWorker>,
    last: Option<DiscoveryOutcome>,
    saved: Vec<DeviceId>,
    picked: Option<DiscoveredCamera>,
}

impl SearchScreen {
    pub fn new(make_env: Box<dyn Fn() -> SearchEnv>) -> Self {
        SearchScreen {
            make_env,
            worker: None,
            last: None,
            saved: Vec::new(),
            picked: None,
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

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        if let Some(outcome) = self.worker.as_ref().and_then(SearchWorker::outcome) {
            self.last = Some(outcome);
            self.worker = None;
        }
        ui.heading("Cámaras de la casa");
        if let Some(worker) = &self.worker {
            let fraction = worker
                .progress()
                .map_or(0.0, |p| p.sent as f32 / p.total.max(1) as f32);
            ui.add(egui::ProgressBar::new(fraction).text("Buscando cámaras..."));
            let cancel = ui.button("Cancelar").clicked();
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            if cancel {
                self.worker = None;
                self.last = Some(DiscoveryOutcome::Cancelled);
            }
            return;
        }
        let label = if self.last.is_some() {
            "Reintentar"
        } else {
            "Buscar cámaras"
        };
        if ui.button(label).clicked() {
            self.start();
        }
        match &self.last {
            Some(DiscoveryOutcome::Found(cameras)) => {
                for camera in cameras {
                    ui.horizontal(|ui| {
                        let saved = if camera.already_saved {
                            " (ya agregada)"
                        } else {
                            ""
                        };
                        ui.label(format!(
                            "{} - {}{}",
                            camera.display_name, camera.address, saved
                        ));
                        if !camera.already_saved && ui.button("Agregar").clicked() {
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
}
