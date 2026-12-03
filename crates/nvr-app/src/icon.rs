//! Ícono de la ventana: la carita de Kuki (versión chica de la mascota, `assets/icon/kuki-window.png`).

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_icon_is_a_square_rgba_image() {
        let icon = window_icon();
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
    }

    #[test]
    fn window_icon_has_transparent_corner_and_opaque_center() {
        let icon = window_icon();
        let alpha = |x: usize, y: usize| icon.rgba[(y * icon.width as usize + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0, "la esquina debe ser transparente");
        assert_eq!(alpha(32, 32), 255, "el centro (la cara) debe ser opaco");
    }
}
