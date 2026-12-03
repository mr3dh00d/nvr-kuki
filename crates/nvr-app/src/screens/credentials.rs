//! Pantalla de credenciales: estado del formulario (sin renderizar) y su dibujo.
//!
//! El dibujo es fino: las reglas viven en `nvr-domain`; la validación contra la cámara corre en un
//! hilo aparte para no congelar la interfaz.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use nvr_domain::camera::{Credentials, DeviceId};
use nvr_domain::discovery::DiscoveredCamera;
use nvr_domain::messages::store_message;
use nvr_domain::ports::{Clock, ConfigStorage, Rng, SecretProtector, SoapTransport, VideoSource};
use nvr_domain::store::{Env, Store, StoreError};

/// Estado del formulario de usuario y contraseña.
#[derive(Debug, Default)]
pub struct CredentialsForm {
    pub username: String,
    pub password: String,
    show_password: bool,
}

impl CredentialsForm {
    pub fn new() -> Self {
        CredentialsForm::default()
    }

    /// `true` si el campo debe ocultar la contraseña (lo que recibe `TextEdit::password`).
    pub fn hide_password(&self) -> bool {
        !self.show_password
    }

    /// Texto del botón que alterna la visibilidad.
    pub fn toggle_label(&self) -> &'static str {
        if self.hide_password() {
            "Mostrar"
        } else {
            "Ocultar"
        }
    }

    /// Botón "Mostrar" / "Ocultar".
    pub fn toggle_password_visible(&mut self) {
        self.show_password = !self.show_password;
    }
}

/// Puertos reales que usan los casos de uso del almacén.
pub struct Services {
    pub soap: Box<dyn SoapTransport + Send + Sync>,
    pub video: Box<dyn VideoSource + Send + Sync>,
    pub clock: Box<dyn Clock + Send + Sync>,
    pub protector: Box<dyn SecretProtector + Send + Sync>,
    pub storage: Box<dyn ConfigStorage + Send + Sync>,
    pub rng: Mutex<Box<dyn Rng + Send>>,
}

/// Almacén compartido entre la interfaz y el hilo de validación.
pub type SharedStore = Arc<Mutex<Store>>;

type Job = Box<dyn FnOnce(&mut Store, &mut Env) -> Result<(), StoreError> + Send>;
type Outcome = Arc<Mutex<Option<Result<(), StoreError>>>>;

/// Qué está editando el usuario.
enum Target {
    Add(DiscoveredCamera),
    Password(DeviceId),
    Rename(DeviceId),
}

/// Lo que el usuario hizo en el formulario durante un cuadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormEvent {
    Stay,
    Cancel,
}

/// El formulario sigue abierto salvo que se haya cancelado.
fn keep_form(target: Target, event: FormEvent) -> Option<Target> {
    match event {
        FormEvent::Stay => Some(target),
        FormEvent::Cancel => None,
    }
}

/// Pantalla para agregar cámaras y administrar las guardadas.
pub struct CredentialsScreen {
    services: Arc<Services>,
    store: SharedStore,
    target: Option<Target>,
    form: CredentialsForm,
    new_name: String,
    pending: Option<Outcome>,
    error: Option<String>,
}

impl CredentialsScreen {
    pub fn new(services: Arc<Services>, store: SharedStore) -> Self {
        CredentialsScreen {
            services,
            store,
            target: None,
            form: CredentialsForm::new(),
            new_name: String::new(),
            pending: None,
            error: None,
        }
    }

    /// Hay un formulario abierto (el resto de la app lo deja solo).
    pub fn has_target(&self) -> bool {
        self.target.is_some()
    }

    /// Abre el formulario para una cámara encontrada en la búsqueda.
    pub fn begin_add(&mut self, camera: DiscoveredCamera) {
        self.open(Target::Add(camera));
    }

    fn open(&mut self, target: Target) {
        self.form = CredentialsForm::new();
        self.error = None;
        self.target = Some(target);
    }

    /// Ejecuta un caso de uso en un hilo aparte; el resultado se recoge en `poll`.
    fn run(&mut self, job: Job) {
        let outcome: Outcome = Arc::new(Mutex::new(None));
        let (services, store, slot) = (
            Arc::clone(&self.services),
            Arc::clone(&self.store),
            Arc::clone(&outcome),
        );
        std::thread::spawn(move || {
            let result = {
                let mut store = store.lock().unwrap();
                let mut rng = services.rng.lock().unwrap();
                let mut env = Env {
                    soap: services.soap.as_ref(),
                    video: services.video.as_ref(),
                    clock: services.clock.as_ref(),
                    rng: &mut **rng,
                    protector: services.protector.as_ref(),
                    storage: services.storage.as_ref(),
                };
                job(&mut store, &mut env)
            };
            *slot.lock().unwrap() = Some(result);
        });
        self.pending = Some(outcome);
    }

    fn poll(&mut self) {
        let finished = self
            .pending
            .as_ref()
            .and_then(|slot| slot.lock().unwrap().take());
        match finished {
            Some(Ok(())) => {
                self.pending = None;
                self.target = None;
                self.form = CredentialsForm::new();
            }
            Some(Err(error)) => {
                self.pending = None;
                self.error = Some(store_message(&error));
            }
            None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.poll();
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new());
                ui.label("Validando con la cámara...");
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            return;
        }
        match self.target.take() {
            Some(target) => {
                let event = self.form_ui(ui, &target);
                self.target = keep_form(target, event);
            }
            None => self.saved_list_ui(ui),
        }
    }

    /// Dibuja el formulario; informa si el usuario pulsó "Cancelar".
    fn form_ui(&mut self, ui: &mut egui::Ui, target: &Target) -> FormEvent {
        let mut event = FormEvent::Stay;
        match target {
            Target::Rename(id) => {
                ui.heading("Cambiar nombre");
                ui.text_edit_singleline(&mut self.new_name);
                self.show_error(ui);
                ui.horizontal(|ui| {
                    if ui.button("Guardar").clicked() {
                        let (id, name) = (id.clone(), self.new_name.clone());
                        self.run(Box::new(move |store, env| {
                            store.rename_camera(&id, &name, env)
                        }));
                    }
                    if ui.button("Cancelar").clicked() {
                        event = FormEvent::Cancel;
                    }
                });
            }
            Target::Add(_) | Target::Password(_) => {
                ui.heading(match target {
                    Target::Add(camera) => format!("Agregar {}", camera.display_name),
                    _ => "Cambiar contraseña".to_string(),
                });
                ui.horizontal(|ui| {
                    ui.label("Usuario");
                    ui.text_edit_singleline(&mut self.form.username);
                });
                ui.horizontal(|ui| {
                    ui.label("Contraseña");
                    let hidden = self.form.hide_password();
                    ui.add(egui::TextEdit::singleline(&mut self.form.password).password(hidden));
                    if ui.button(self.form.toggle_label()).clicked() {
                        self.form.toggle_password_visible();
                    }
                });
                self.show_error(ui);
                ui.horizontal(|ui| {
                    if ui.button("Guardar").clicked() {
                        self.submit(target);
                    }
                    if ui.button("Cancelar").clicked() {
                        event = FormEvent::Cancel;
                    }
                });
            }
        }
        event
    }

    fn show_error(&self, ui: &mut egui::Ui) {
        if let Some(message) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(200, 40, 40), message);
        }
    }

    fn submit(&mut self, target: &Target) {
        let creds = match Credentials::new(&self.form.username, &self.form.password) {
            Ok(creds) => creds,
            Err(_) => {
                self.error = Some("Escribe el usuario de la cámara.".to_string());
                return;
            }
        };
        self.error = None;
        match target {
            Target::Add(camera) => {
                let camera = camera.clone();
                self.run(Box::new(move |store, env| {
                    store.add_camera(&camera, creds, env)
                }));
            }
            Target::Password(id) => {
                let id = id.clone();
                self.run(Box::new(move |store, env| {
                    store.update_credentials(&id, creds, env)
                }));
            }
            Target::Rename(_) => {}
        }
    }

    fn saved_list_ui(&mut self, ui: &mut egui::Ui) {
        let rows: Vec<(DeviceId, String, String)> = match self.store.try_lock() {
            Ok(store) => store
                .cameras()
                .iter()
                .map(|c| {
                    (
                        c.device_id.clone(),
                        c.name.as_str().to_string(),
                        c.credentials.username().to_string(),
                    )
                })
                .collect(),
            Err(_) => return,
        };
        if rows.is_empty() {
            return;
        }
        ui.heading("Cámaras guardadas");
        for (id, name, user) in rows {
            ui.horizontal(|ui| {
                ui.label(format!("{name} ({user})"));
                if ui.button("Cambiar nombre").clicked() {
                    self.new_name = name.clone();
                    self.open(Target::Rename(id.clone()));
                }
                if ui.button("Cambiar contraseña").clicked() {
                    self.open(Target::Password(id.clone()));
                    self.form.username = user.clone();
                }
                if ui.button("Eliminar").clicked() {
                    let id = id.clone();
                    self.run(Box::new(move |store, env| store.remove_camera(&id, env)));
                }
            });
        }
        ui.separator();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A11 / U89 / U90 (estado de pantalla): el campo empieza oculto, el boton ofrece "Mostrar",
    /// y alternar muestra la contrasena ("Ocultar") y vuelve a ocultarla. `hide_password` es el
    /// valor exacto que `form_ui` pasa a `TextEdit::password`.
    #[test]
    fn the_password_field_starts_hidden_and_the_toggle_shows_then_hides_it() {
        let mut form = CredentialsForm::new();
        assert!(form.hide_password(), "empieza oculto");
        assert_eq!(form.toggle_label(), "Mostrar");

        form.toggle_password_visible();
        assert!(!form.hide_password(), "tras Mostrar se ve en claro");
        assert_eq!(form.toggle_label(), "Ocultar");

        form.toggle_password_visible();
        assert!(form.hide_password(), "tras Ocultar vuelve a estar oculto");
        assert_eq!(form.toggle_label(), "Mostrar");
    }

    #[test]
    fn cancelling_closes_the_form_and_otherwise_it_stays_open_on_the_same_target() {
        let id = DeviceId("urn:uuid:x".to_string());

        assert!(keep_form(Target::Rename(id.clone()), FormEvent::Cancel).is_none());
        assert!(keep_form(Target::Password(id.clone()), FormEvent::Cancel).is_none());
        assert!(matches!(
            keep_form(Target::Rename(id.clone()), FormEvent::Stay),
            Some(Target::Rename(kept)) if kept == id
        ));
        assert!(matches!(
            keep_form(Target::Password(id.clone()), FormEvent::Stay),
            Some(Target::Password(kept)) if kept == id
        ));
    }

    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    use nvr_domain::camera::RtspUri;
    use nvr_domain::ports::{
        HttpResponse, IoError, NetError, SecretError, StreamError, VideoStream,
    };

    struct DownSoap;
    impl SoapTransport for DownSoap {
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

    struct DownVideo;
    impl VideoSource for DownVideo {
        fn open(&self, _: &RtspUri, _: &Credentials) -> Result<Box<dyn VideoStream>, StreamError> {
            Err(StreamError::Unreachable)
        }
    }

    struct FixedClock;
    impl Clock for FixedClock {
        fn now(&self) -> Instant {
            Instant::now()
        }
        fn unix_secs(&self) -> i64 {
            0
        }
        fn sleep(&self, _: Duration) {}
    }

    struct PlainProtector;
    impl SecretProtector for PlainProtector {
        fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, SecretError> {
            Ok(plain.to_vec())
        }
        fn unprotect(&self, blob: &[u8]) -> Result<Vec<u8>, SecretError> {
            Ok(blob.to_vec())
        }
    }

    struct NullStorage;
    impl ConfigStorage for NullStorage {
        fn read(&self) -> Result<Option<String>, IoError> {
            Ok(None)
        }
        fn write_atomic(&self, _: &str) -> Result<(), IoError> {
            Ok(())
        }
        fn quarantine_corrupt(&self) -> Result<(), IoError> {
            Ok(())
        }
    }

    struct ZeroRng;
    impl Rng for ZeroRng {
        fn next_u64(&mut self) -> u64 {
            0
        }
    }

    fn screen() -> CredentialsScreen {
        let services = Arc::new(Services {
            soap: Box::new(DownSoap),
            video: Box::new(DownVideo),
            clock: Box::new(FixedClock),
            protector: Box::new(PlainProtector),
            storage: Box::new(NullStorage),
            rng: Mutex::new(Box::new(ZeroRng)),
        });
        CredentialsScreen::new(services, Arc::new(Mutex::new(Store::default())))
    }

    fn camera() -> DiscoveredCamera {
        DiscoveredCamera {
            device_id: DeviceId("urn:uuid:1".to_string()),
            display_name: "Patio".to_string(),
            address: std::net::Ipv4Addr::new(192, 168, 1, 20),
            service_url: "http://192.168.1.20/onvif/device_service".to_string(),
            already_saved: false,
        }
    }

    /// Recoge el resultado del hilo de validacion (limite externo: un hilo real).
    fn wait_until_idle(screen: &mut CredentialsScreen) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while screen.pending.is_some() {
            screen.poll();
            assert!(Instant::now() < deadline, "el trabajo no termino");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_fresh_screen_has_no_form_and_beginning_an_add_opens_a_clean_one() {
        let mut screen = screen();
        assert!(!screen.has_target());

        screen.form.username = "viejo".to_string();
        screen.error = Some("error anterior".to_string());
        screen.begin_add(camera());

        assert!(screen.has_target());
        assert!(screen.error.is_none());
        assert!(screen.form.username.is_empty() && screen.form.password.is_empty());
    }

    #[test]
    fn a_finished_job_closes_the_form_and_a_failed_one_keeps_it_with_the_spanish_message() {
        let mut screen = screen();
        screen.begin_add(camera());
        screen.form.username = "admin".to_string();
        screen.pending = Some(Arc::new(Mutex::new(Some(Ok(())))));
        screen.poll();
        assert!(!screen.has_target() && screen.pending.is_none());
        assert!(screen.form.username.is_empty());

        screen.begin_add(camera());
        screen.pending = Some(Arc::new(Mutex::new(Some(Err(StoreError::LimitReached)))));
        screen.poll();
        assert!(screen.has_target(), "el formulario sigue abierto");
        assert!(screen.pending.is_none());
        assert_eq!(screen.error, Some(store_message(&StoreError::LimitReached)));
    }

    #[test]
    fn polling_an_unfinished_job_changes_nothing() {
        let mut screen = screen();
        screen.begin_add(camera());
        screen.pending = Some(Arc::new(Mutex::new(None)));

        screen.poll();

        assert!(screen.pending.is_some() && screen.has_target() && screen.error.is_none());
    }

    #[test]
    fn a_job_runs_off_the_ui_thread_and_its_result_is_collected_by_poll() {
        let mut screen = screen();
        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        screen.begin_add(camera());

        screen.run(Box::new(move |_, _| {
            flag.store(true, Ordering::SeqCst);
            Err(StoreError::NotFound)
        }));
        assert!(screen.pending.is_some());
        wait_until_idle(&mut screen);

        assert!(ran.load(Ordering::SeqCst));
        assert_eq!(screen.error, Some(store_message(&StoreError::NotFound)));
    }

    #[test]
    fn submitting_without_a_username_shows_the_message_and_starts_nothing() {
        let mut screen = screen();
        screen.begin_add(camera());
        screen.form.password = "secreto".to_string();

        screen.submit(&Target::Add(camera()));

        assert_eq!(
            screen.error.as_deref(),
            Some("Escribe el usuario de la cámara.")
        );
        assert!(screen.pending.is_none());
    }

    #[test]
    fn submitting_an_add_validates_against_the_camera_and_reports_its_failure() {
        let mut screen = screen();
        screen.begin_add(camera());
        screen.form.username = "admin".to_string();
        screen.error = Some("anterior".to_string());

        screen.submit(&Target::Add(camera()));
        assert!(screen.pending.is_some(), "validando en un hilo");
        assert!(screen.error.is_none(), "el error anterior se limpia");
        wait_until_idle(&mut screen);

        assert_eq!(
            screen.error,
            Some(store_message(&StoreError::Camera(
                nvr_domain::ports::CameraError::Unreachable
            )))
        );
    }

    #[test]
    fn submitting_a_password_change_targets_the_saved_camera_and_renaming_submits_nothing() {
        let mut screen = screen();
        screen.form.username = "admin".to_string();

        screen.submit(&Target::Password(DeviceId("urn:uuid:9".to_string())));
        wait_until_idle(&mut screen);
        assert_eq!(screen.error, Some(store_message(&StoreError::NotFound)));

        screen.error = None;
        screen.submit(&Target::Rename(DeviceId("urn:uuid:9".to_string())));
        assert!(screen.pending.is_none() && screen.error.is_none());
    }

    #[test]
    fn opening_a_form_resets_the_fields_and_the_error() {
        let mut screen = screen();
        screen.form.username = "x".to_string();
        screen.form.toggle_password_visible();
        screen.error = Some("e".to_string());

        screen.open(Target::Rename(DeviceId("urn:uuid:1".to_string())));

        assert!(screen.has_target() && screen.error.is_none());
        assert!(screen.form.username.is_empty() && screen.form.hide_password());
    }
}
