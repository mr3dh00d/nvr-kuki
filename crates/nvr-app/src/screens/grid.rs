//! Pantalla de la vista en vivo: una sesión por cámara en su hilo, un recuadro por cámara.
//!
//! El dibujo es fino: las reglas de estado y de cuadrícula viven en `nvr-domain`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui;
use nvr_domain::camera::SavedCamera;
use nvr_domain::layout::grid_for;
use nvr_domain::ports::{Clock, FrameDecoder, Rng, VideoSource};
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
    pub decoder: Box<dyn FrameDecoder>,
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
        let shared = Arc::new(Shared {
            status: Mutex::new(CameraStatus::Connecting),
            zoomed: AtomicBool::new(false),
            load_reduced: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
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
                    decoder: ports.decoder.as_mut(),
                    clock: ports.clock.as_ref(),
                    rng: ports.rng.as_mut(),
                    sink: &mut |frame| {
                        thread_mailbox.publish(frame);
                        ctx.request_repaint();
                    },
                },
                &mut |session| {
                    session.set_zoomed(thread_shared.zoomed.load(Ordering::Relaxed));
                    thread_shared
                        .load_reduced
                        .store(session.load_reduced(), Ordering::Relaxed);
                    if last != Some(session.status()) {
                        last = Some(session.status());
                        *thread_shared.status.lock().unwrap() = session.status();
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
        response.clicked() && status == CameraStatus::Live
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
            let cell = grid_for(1, area.width(), area.height(), ASPECT);
            let rect = centered(area, cell.cell_w, cell.cell_h);
            // Clic en la cámara ampliada no hace nada: se vuelve con el botón.
            self.tiles[index].draw(ui, rect);
            return;
        }
        let area = ui.available_rect_before_wrap();
        let grid = grid_for(self.tiles.len(), area.width(), area.height(), ASPECT);
        let total = egui::vec2(
            grid.cols as f32 * grid.cell_w,
            grid.rows as f32 * grid.cell_h,
        );
        let origin = area.center() - total / 2.0;
        let mut clicked = None;
        for (i, tile) in self.tiles.iter().enumerate() {
            let (col, row) = (i as u32 % grid.cols, i as u32 / grid.cols);
            let cell = egui::Rect::from_min_size(
                origin + egui::vec2(col as f32 * grid.cell_w, row as f32 * grid.cell_h),
                egui::vec2(grid.cell_w, grid.cell_h),
            )
            .shrink(GAP / 2.0);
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
                .store(zoomed == Some(i), Ordering::Relaxed);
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
}
