//! Estructura de la app y navegación entre pantallas.

use eframe::egui;
use nvr_domain::store::{initial_screen, InitialScreen};

use crate::notices::Notices;
use crate::screens::credentials::{CredentialsScreen, SharedStore};
use crate::screens::grid::{GridScreen, PortsFactory};
use crate::screens::search::SearchScreen;
use crate::screens::welcome;

/// Pantalla visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Welcome,
    Live,
    Search,
}

/// App principal; al soltarla se cancela la búsqueda en curso (el `Drop` del worker) y se piden
/// detener las sesiones de la vista en vivo (el `Drop` de cada recuadro).
pub struct App {
    search: SearchScreen,
    credentials: CredentialsScreen,
    store: SharedStore,
    ports: PortsFactory,
    grid: Option<GridScreen>,
    screen: Screen,
    notices: Notices,
}

impl App {
    pub fn new(
        search: SearchScreen,
        credentials: CredentialsScreen,
        store: SharedStore,
        ports: PortsFactory,
        notices: Notices,
    ) -> Self {
        let screen = match initial_screen(&store.lock().unwrap()) {
            InitialScreen::LiveView => Screen::Live,
            InitialScreen::Welcome => Screen::Welcome,
        };
        App {
            search,
            credentials,
            store,
            ports,
            grid: None,
            screen,
            notices,
        }
    }

    /// Abre la vista en vivo con las cámaras guardadas ahora (sin cámaras, la bienvenida).
    fn show_live(&mut self, ctx: &egui::Context) {
        let store = self.store.lock().unwrap();
        if initial_screen(&store) == InitialScreen::Welcome {
            self.grid = None;
            self.screen = Screen::Welcome;
        } else {
            self.grid = Some(GridScreen::start(ctx, store.cameras(), &self.ports));
            self.screen = Screen::Live;
        }
    }

    fn show_search(&mut self) {
        self.grid = None;
        self.screen = Screen::Search;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.screen == Screen::Live && self.grid.is_none() {
            self.show_live(ctx);
        }
        if let Ok(store) = self.store.try_lock() {
            self.search.set_saved(
                store
                    .cameras()
                    .iter()
                    .map(|c| c.device_id.clone())
                    .collect(),
            );
            self.search.set_saved_services(
                store
                    .cameras()
                    .iter()
                    .map(|c| (c.device_id.clone(), c.service_url.clone()))
                    .collect(),
            );
        }
        if let Some(camera) = self.search.take_picked() {
            self.credentials.begin_add(camera);
        }
        if !self.notices.messages().is_empty() {
            egui::TopBottomPanel::top("notices").show(ctx, |ui| {
                for message in self.notices.messages() {
                    ui.colored_label(egui::Color32::from_rgb(200, 120, 0), message);
                }
                if ui.button("Entendido").clicked() {
                    self.notices.dismiss();
                }
            });
        }
        if self.screen != Screen::Welcome {
            egui::TopBottomPanel::top("navigation").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.screen == Screen::Live, "Vista en vivo")
                        .clicked()
                        && self.screen != Screen::Live
                    {
                        self.show_live(ctx);
                    }
                    if ui
                        .selectable_label(self.screen == Screen::Search, "Buscar cámaras")
                        .clicked()
                        && self.screen != Screen::Search
                    {
                        self.show_search();
                    }
                });
            });
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.screen {
            Screen::Welcome => {
                if welcome::ui(ui) {
                    self.show_search();
                }
            }
            Screen::Live => {
                if let Some(grid) = &mut self.grid {
                    grid.ui(ui);
                }
            }
            Screen::Search => {
                self.credentials.ui(ui);
                if !self.credentials.has_target() {
                    self.search.ui(ui);
                }
            }
        });
    }
}
