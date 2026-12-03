//! Pantalla de la vista en vivo: una sesión por cámara en su hilo, un recuadro por cámara.
//!
//! El dibujo es fino: las reglas de estado y de cuadrícula viven en `nvr-domain`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui;
use nvr_domain::camera::SavedCamera;
use nvr_domain::layout::grid_for;
use nvr_domain::ports::{Clock, DecoderFactory, Rng, VideoSource};
use nvr_domain::session::{CameraSession, CameraStatus, SessionEnv};

use crate::frames::FrameMailbox;

/// Proporción de los recuadros.
const ASPECT: f32 = 16.0 / 9.0;

/// Espacio entre recuadros.
const GAP: f32 = 4.0;

/// Aviso cuando alguna cámara tuvo que bajar sus imágenes por segundo por falta de capacidad (FR-018).
pub const LOAD_NOTICE: &str = "El equipo no alcanza a mostrar todas las cámaras con fluidez; se redujo la cantidad de imágenes por segundo.";

/// Texto del recuadro para un estado; `None` cuando hay video que mostrar.
pub fn status_text(status: CameraStatus) -> Option<&'static str> {
    match status {
        CameraStatus::Connecting => Some("Conectando…"),
        CameraStatus::NoSignal => Some("Sin señal"),
        CameraStatus::Unsupported => Some("Formato no compatible"),
        CameraStatus::AuthFailed => Some("Revisar contraseña"),
        CameraStatus::Live => None,
    }
}

/// Puertos reales de una sesión; cada hilo crea los suyos con la fábrica.
pub struct SessionPorts {
    pub source: Box<dyn VideoSource>,
    pub decoders: Box<dyn DecoderFactory>,
    pub clock: Box<dyn Clock>,
    pub rng: Box<dyn Rng>,
}

pub type PortsFactory = Arc<dyn Fn() -> SessionPorts + Send + Sync>;

/// Lo que comparten el hilo de una sesión y la interfaz.
struct Shared {
    status: Mutex<CameraStatus>,
    zoomed: AtomicBool,
    /// La sesión bajó su fps objetivo por carga.
    load_reduced: AtomicBool,
    stop: AtomicBool,
}

impl Shared {
    fn new() -> Self {
        Shared {
            status: Mutex::new(CameraStatus::Connecting),
            zoomed: AtomicBool::new(false),
            load_reduced: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }
}

/// Paso del hilo de sesión tras cada iteración: copia la carga y, si el estado cambió respecto de
/// `last`, lo publica. Devuelve `true` si el estado cambió (hay que repintar).
fn publish_state(
    shared: &Shared,
    status: CameraStatus,
    load_reduced: bool,
    last: &mut Option<CameraStatus>,
) -> bool {
    shared.load_reduced.store(load_reduced, Ordering::Relaxed);
    if *last == Some(status) {
        return false;
    }
    *last = Some(status);
    *shared.status.lock().unwrap() = status;
    true
}

/// `true` si el recuadro `index` es el ampliado.
fn is_zoomed(zoomed: Option<usize>, index: usize) -> bool {
    zoomed == Some(index)
}

/// Un clic en un recuadro solo cuenta si hay video en vivo.
fn counts_as_click(clicked: bool, status: CameraStatus) -> bool {
    clicked && status == CameraStatus::Live
}

/// Rectángulo de la cámara ampliada: una sola celda centrada en `area`.
fn zoomed_rect(area: egui::Rect) -> egui::Rect {
    let cell = grid_for(1, area.width(), area.height(), ASPECT);
    centered(area, cell.cell_w, cell.cell_h)
}

/// Rectángulos de `count` recuadros en cuadrícula centrada en `area`, con `GAP` entre ellos.
fn tile_rects(area: egui::Rect, count: usize) -> Vec<egui::Rect> {
    let grid = grid_for(count, area.width(), area.height(), ASPECT);
    let total = egui::vec2(
        grid.cols as f32 * grid.cell_w,
        grid.rows as f32 * grid.cell_h,
    );
    let origin = area.center() - total / 2.0;
    (0..count)
        .map(|i| {
            let (col, row) = (i as u32 % grid.cols, i as u32 / grid.cols);
            egui::Rect::from_min_size(
                origin + egui::vec2(col as f32 * grid.cell_w, row as f32 * grid.cell_h),
                egui::vec2(grid.cell_w, grid.cell_h),
            )
            .shrink(GAP / 2.0)
        })
        .collect()
}

/// Una cámara en pantalla: su hilo de sesión, su buzón y su textura.
struct Tile {
    name: String,
    mailbox: FrameMailbox,
    shared: Arc<Shared>,
    texture: Option<egui::TextureHandle>,
}

impl Tile {
    fn start(ctx: &egui::Context, camera: &SavedCamera, ports: &PortsFactory) -> Self {
        let mailbox = FrameMailbox::default();
        let shared = Arc::new(Shared::new());
        let (camera_copy, ports, ctx) = (camera.clone(), Arc::clone(ports), ctx.clone());
        let (thread_mailbox, thread_shared) = (mailbox.clone(), Arc::clone(&shared));
        // El hilo no se espera al cerrar: termina solo tras su siguiente paso (como mucho 500 ms).
        std::thread::spawn(move || {
            let mut ports = ports();
            let mut session = CameraSession::new(&camera_copy);
            let mut last = None;
            session.run(
                &mut SessionEnv {
                    source: ports.source.as_ref(),
                    decoders: ports.decoders.as_ref(),
                    clock: ports.clock.as_ref(),
                    rng: ports.rng.as_mut(),
                    sink: &mut |frame| {
                        thread_mailbox.publish(frame);
                        ctx.request_repaint();
                    },
                },
                &mut |session| {
                    session.set_zoomed(thread_shared.zoomed.load(Ordering::Relaxed));
                    if publish_state(
                        &thread_shared,
                        session.status(),
                        session.load_reduced(),
                        &mut last,
                    ) {
                        ctx.request_repaint();
                    }
                    thread_shared.stop.load(Ordering::Relaxed)
                },
            );
        });
        Tile {
            name: camera.name.as_str().to_string(),
            mailbox,
            shared,
            texture: None,
        }
    }

    fn status(&self) -> CameraStatus {
        *self.shared.status.lock().unwrap()
    }

    /// Sube la textura solo si llegó un cuadro nuevo.
    fn refresh_texture(&mut self, ctx: &egui::Context) {
        if let Some(frame) = self.mailbox.take() {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.rgba,
            );
            match &mut self.texture {
                Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.texture =
                        Some(ctx.load_texture(&self.name, image, egui::TextureOptions::LINEAR));
                }
            }
        }
    }

    /// Dibuja el recuadro; devuelve `true` si el usuario hizo clic en él.
    fn draw(&self, ui: &mut egui::Ui, rect: egui::Rect) -> bool {
        let status = self.status();
        let response = ui.allocate_rect(rect, egui::Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, egui::Color32::from_gray(24));
        match (status_text(status), &self.texture) {
            (None, Some(texture)) => {
                painter.image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            (label, _) => {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label.unwrap_or("Conectando…"),
                    egui::FontId::proportional(18.0),
                    egui::Color32::LIGHT_GRAY,
                );
            }
        }
        painter.text(
            rect.left_top() + egui::vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            &self.name,
            egui::FontId::proportional(15.0),
            egui::Color32::WHITE,
        );
        counts_as_click(response.clicked(), status)
    }
}

impl Drop for Tile {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// Vista en vivo: cuadrícula de recuadros y, si hay una ampliada, solo esa.
pub struct GridScreen {
    tiles: Vec<Tile>,
    zoomed: Option<usize>,
}

impl GridScreen {
    pub fn start(ctx: &egui::Context, cameras: &[SavedCamera], ports: &PortsFactory) -> Self {
        GridScreen {
            tiles: cameras
                .iter()
                .map(|camera| Tile::start(ctx, camera, ports))
                .collect(),
            zoomed: None,
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self
            .tiles
            .iter()
            .any(|tile| tile.shared.load_reduced.load(Ordering::Relaxed))
        {
            ui.colored_label(egui::Color32::from_rgb(230, 160, 40), LOAD_NOTICE);
        }
        for tile in &mut self.tiles {
            tile.refresh_texture(&ctx);
        }
        if let Some(index) = self.zoomed {
            if ui.button("Volver a todas las cámaras").clicked() {
                self.set_zoom(None);
                return;
            }
            let area = ui.available_rect_before_wrap();
            // Clic en la cámara ampliada no hace nada: se vuelve con el botón.
            self.tiles[index].draw(ui, zoomed_rect(area));
            return;
        }
        let area = ui.available_rect_before_wrap();
        let mut clicked = None;
        for (i, (tile, cell)) in self
            .tiles
            .iter()
            .zip(tile_rects(area, self.tiles.len()))
            .enumerate()
        {
            if tile.draw(ui, cell) {
                clicked = Some(i);
            }
        }
        if clicked.is_some() {
            self.set_zoom(clicked);
        }
    }

    fn set_zoom(&mut self, zoomed: Option<usize>) {
        self.zoomed = zoomed;
        for (i, tile) in self.tiles.iter().enumerate() {
            tile.shared
                .zoomed
                .store(is_zoomed(zoomed, i), Ordering::Relaxed);
        }
    }
}

/// Rectángulo de `width` x `height` centrado en `area`.
fn centered(area: egui::Rect, width: f32, height: f32) -> egui::Rect {
    egui::Rect::from_center_size(area.center(), egui::vec2(width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_status_without_video_has_its_spanish_label() {
        assert_eq!(status_text(CameraStatus::Connecting), Some("Conectando…"));
        assert_eq!(status_text(CameraStatus::NoSignal), Some("Sin señal"));
        assert_eq!(
            status_text(CameraStatus::Unsupported),
            Some("Formato no compatible")
        );
        assert_eq!(
            status_text(CameraStatus::AuthFailed),
            Some("Revisar contraseña")
        );
        assert_eq!(status_text(CameraStatus::Live), None);
    }

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
    }

    fn tile(name: &str) -> Tile {
        Tile {
            name: name.to_string(),
            mailbox: FrameMailbox::default(),
            shared: Arc::new(Shared::new()),
            texture: None,
        }
    }

    fn screen(count: usize) -> GridScreen {
        GridScreen {
            tiles: (0..count).map(|i| tile(&format!("cam{i}"))).collect(),
            zoomed: None,
        }
    }

    fn flags(screen: &GridScreen) -> Vec<bool> {
        screen
            .tiles
            .iter()
            .map(|t| t.shared.zoomed.load(Ordering::Relaxed))
            .collect()
    }

    #[test]
    fn the_tile_aspect_is_sixteen_by_nine() {
        assert!((ASPECT - 1.777_777_8).abs() < 1e-6, "{ASPECT}");
    }

    #[test]
    fn zooming_flags_only_the_chosen_tile_and_going_back_clears_every_flag() {
        let mut screen = screen(3);

        screen.set_zoom(Some(1));
        assert_eq!(screen.zoomed, Some(1));
        assert_eq!(flags(&screen), [false, true, false]);

        screen.set_zoom(Some(2));
        assert_eq!(flags(&screen), [false, false, true]);

        screen.set_zoom(None);
        assert_eq!(screen.zoomed, None);
        assert_eq!(flags(&screen), [false, false, false]);
    }

    #[test]
    fn only_a_click_on_a_live_tile_counts() {
        assert!(counts_as_click(true, CameraStatus::Live));
        assert!(!counts_as_click(false, CameraStatus::Live));
        for status in [
            CameraStatus::Connecting,
            CameraStatus::NoSignal,
            CameraStatus::Unsupported,
            CameraStatus::AuthFailed,
        ] {
            assert!(!counts_as_click(true, status), "{status:?}");
        }
    }

    #[test]
    fn dropping_a_tile_asks_its_session_thread_to_stop() {
        let tile = tile("cam");
        let shared = Arc::clone(&tile.shared);
        assert!(!shared.stop.load(Ordering::Relaxed));

        drop(tile);

        assert!(shared.stop.load(Ordering::Relaxed));
    }

    #[test]
    fn a_new_state_is_published_once_and_the_load_flag_always_follows_the_session() {
        let shared = Shared::new();
        let mut last = None;

        assert!(publish_state(&shared, CameraStatus::Live, true, &mut last));
        assert_eq!(last, Some(CameraStatus::Live));
        assert_eq!(*shared.status.lock().unwrap(), CameraStatus::Live);
        assert!(shared.load_reduced.load(Ordering::Relaxed));

        // Mismo estado: no se repinta y no se vuelve a escribir.
        *shared.status.lock().unwrap() = CameraStatus::AuthFailed;
        assert!(!publish_state(
            &shared,
            CameraStatus::Live,
            false,
            &mut last
        ));
        assert_eq!(*shared.status.lock().unwrap(), CameraStatus::AuthFailed);
        assert!(!shared.load_reduced.load(Ordering::Relaxed));

        assert!(publish_state(
            &shared,
            CameraStatus::NoSignal,
            false,
            &mut last
        ));
        assert_eq!(*shared.status.lock().unwrap(), CameraStatus::NoSignal);
    }

    #[test]
    fn a_published_frame_becomes_a_texture_once_and_is_consumed() {
        let ctx = egui::Context::default();
        let mut tile = tile("cam");
        tile.refresh_texture(&ctx);
        assert!(tile.texture.is_none(), "sin cuadro no hay textura");

        tile.mailbox.publish(nvr_domain::ports::Frame {
            width: 2,
            height: 1,
            rgba: vec![255; 8],
        });
        tile.refresh_texture(&ctx);

        let texture = tile.texture.as_ref().expect("textura creada");
        assert_eq!(texture.size(), [2, 1]);
        assert!(tile.mailbox.take().is_none(), "el cuadro se consumio");
    }

    #[test]
    fn the_zoomed_camera_is_one_cell_centered_in_the_area() {
        // Area 16:9 exacta, desplazada, y area casi cuadrada: la celda 16:9 se centra en vertical.
        let wide = rect(100.0, 50.0, 1700.0, 950.0);
        assert_eq!(zoomed_rect(wide), rect(100.0, 50.0, 1700.0, 950.0));
        let narrow = rect(10.0, 20.0, 1010.0, 920.0);
        assert_eq!(zoomed_rect(narrow), rect(10.0, 188.75, 1010.0, 751.25));
    }

    #[test]
    fn four_tiles_fill_a_two_by_two_grid_with_a_gap_between_them() {
        let rects = tile_rects(rect(0.0, 0.0, 1600.0, 900.0), 4);
        assert_eq!(
            rects,
            [
                rect(2.0, 2.0, 798.0, 448.0),
                rect(802.0, 2.0, 1598.0, 448.0),
                rect(2.0, 452.0, 798.0, 898.0),
                rect(802.0, 452.0, 1598.0, 898.0),
            ]
        );
    }

    #[test]
    fn the_grid_is_centered_in_an_offset_area_and_a_lone_tile_is_not_stretched() {
        // 3 recuadros en 2x2: el cuarto lugar queda vacio; el origen suma el de la area.
        let rects = tile_rects(rect(100.0, 50.0, 1700.0, 950.0), 3);
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[2], rect(102.0, 502.0, 898.0, 948.0));
        // Un recuadro en un area casi cuadrada se centra en vertical.
        let one = tile_rects(rect(0.0, 0.0, 1000.0, 900.0), 1);
        assert_eq!(one, [rect(2.0, 168.75 + 2.0, 998.0, 731.25 - 2.0)]);
    }
}
