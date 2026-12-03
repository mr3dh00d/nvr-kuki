//! Pantalla de bienvenida: se muestra mientras no haya cámaras guardadas y lleva a buscarlas.

use eframe::egui;

/// Dibuja la bienvenida; devuelve `true` si el usuario pidió buscar cámaras.
pub fn ui(ui: &mut egui::Ui) -> bool {
    let mut search = false;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 3.0);
        ui.heading("Bienvenido");
        ui.add_space(12.0);
        ui.label("Todavía no hay cámaras guardadas.");
        ui.label("Busca las cámaras de tu red para verlas aquí.");
        ui.add_space(16.0);
        search = ui
            .add_sized([200.0, 40.0], egui::Button::new("Buscar cámaras"))
            .clicked();
    });
    search
}
