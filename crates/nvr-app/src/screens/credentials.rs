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
use nvr_domain::ports::{Clock, ConfigStorage, Rng, SecretProtector, SoapTransport};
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
                let keep = self.form_ui(ui, &target);
                self.target = keep.then_some(target);
            }
            None => self.saved_list_ui(ui),
        }
    }

    /// Dibuja el formulario; devuelve `false` si el usuario lo cerró.
    fn form_ui(&mut self, ui: &mut egui::Ui, target: &Target) -> bool {
        let mut open = true;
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
                    open = !ui.button("Cancelar").clicked();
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
                    open = !ui.button("Cancelar").clicked();
                });
            }
        }
        open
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
}
