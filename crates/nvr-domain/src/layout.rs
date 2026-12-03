//! Cuadrícula de la vista en vivo (data-model.md, LiveViewLayout).

/// Cuadrícula elegida: columnas, filas y tamaño de cada recuadro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLayout {
    pub cols: u32,
    pub rows: u32,
    pub cell_w: f32,
    pub cell_h: f32,
}

/// Una cuadrícula solo desplaza a otra si su recuadro es más grande por este factor (ruido de `f32`).
const TIE_MARGIN: f32 = 1.0001;

/// Elige la cuadrícula que maximiza el área de los recuadros con la proporción dada.
pub fn grid_for(count: usize, window_w: f32, window_h: f32, aspect: f32) -> GridLayout {
    if count == 0 {
        return GridLayout {
            cols: 0,
            rows: 0,
            cell_w: 0.0,
            cell_h: 0.0,
        };
    }
    // Se recorre de más a menos columnas: en un empate (dentro del redondeo) gana la más ancha.
    let mut best = fit(count as u32, 1, window_w, window_h, aspect);
    for cols in (1..count).rev() {
        let rows = count.div_ceil(cols);
        let candidate = fit(cols as u32, rows as u32, window_w, window_h, aspect);
        if candidate.cell_w > best.cell_w * TIE_MARGIN {
            best = candidate;
        }
    }
    best
}

/// Recuadro más grande con la proporción dada que cabe en una cuadrícula de `cols` x `rows`.
fn fit(cols: u32, rows: u32, window_w: f32, window_h: f32, aspect: f32) -> GridLayout {
    let cell_w = (window_w / cols as f32).min(window_h / rows as f32 * aspect);
    GridLayout {
        cols,
        rows,
        cell_w,
        cell_h: cell_w / aspect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASPECT: f32 = 16.0 / 9.0;

    #[test]
    fn zero_cameras_give_no_cells() {
        let grid = grid_for(0, 1280.0, 720.0, ASPECT);

        assert_eq!((grid.cols, grid.rows), (0, 0));
        assert_eq!((grid.cell_w, grid.cell_h), (0.0, 0.0));
    }

    /// Tamaño del recuadro con tolerancia de redondeo de `f32`.
    fn assert_cell(grid: GridLayout, w: f32, h: f32) {
        assert!(
            (grid.cell_w - w).abs() < 0.01 && (grid.cell_h - h).abs() < 0.01,
            "recuadro {}x{}, se esperaba {w}x{h}",
            grid.cell_w,
            grid.cell_h
        );
    }

    #[test]
    fn one_camera_gets_the_biggest_16_9_cell_that_fits() {
        let wide = grid_for(1, 1920.0, 800.0, ASPECT);
        let tall = grid_for(1, 1000.0, 1000.0, ASPECT);

        assert_eq!((wide.cols, wide.rows), (1, 1));
        assert_cell(wide, 1422.222, 800.0);
        assert_eq!((tall.cols, tall.rows), (1, 1));
        assert_cell(tall, 1000.0, 562.5);
    }

    #[test]
    fn four_cameras_in_a_16_9_window_make_a_2_by_2_grid() {
        let grid = grid_for(4, 1600.0, 900.0, ASPECT);

        assert_eq!((grid.cols, grid.rows), (2, 2));
        assert_cell(grid, 800.0, 450.0);
    }

    #[test]
    fn five_cameras_in_a_16_9_window_make_a_3_by_2_grid() {
        let grid = grid_for(5, 1600.0, 900.0, ASPECT);

        assert_eq!((grid.cols, grid.rows), (3, 2));
        assert_cell(grid, 533.333, 300.0);
    }

    #[test]
    fn a_tall_narrow_window_prefers_more_rows_than_columns() {
        let six = grid_for(6, 600.0, 900.0, ASPECT);
        let two = grid_for(2, 500.0, 1000.0, ASPECT);

        assert_eq!((six.cols, six.rows), (2, 3));
        assert_cell(six, 300.0, 168.75);
        assert_eq!((two.cols, two.rows), (1, 2));
        assert_cell(two, 500.0, 281.25);
    }

    #[test]
    fn sixteen_cameras_in_a_16_9_window_make_a_4_by_4_grid() {
        let grid = grid_for(16, 1600.0, 900.0, ASPECT);

        assert_eq!((grid.cols, grid.rows), (4, 4));
        assert_cell(grid, 400.0, 225.0);
    }

    #[test]
    fn cells_are_always_16_9_and_fit_inside_the_window() {
        let windows = [
            (1920.0, 1080.0),
            (1024.0, 768.0),
            (600.0, 900.0),
            (300.0, 1200.0),
        ];

        for count in [1, 2, 4, 5, 8, 9, 16] {
            for (w, h) in windows {
                let grid = grid_for(count, w, h, ASPECT);

                let case = format!("{count} cámaras en {w}x{h}: {grid:?}");
                assert!((grid.cell_w / grid.cell_h - ASPECT).abs() < 1e-3, "{case}");
                assert!(grid.cols as f32 * grid.cell_w <= w + 0.01, "{case}");
                assert!(grid.rows as f32 * grid.cell_h <= h + 0.01, "{case}");
                assert!((grid.cols * grid.rows) as usize >= count, "{case}");
            }
        }
    }

    #[test]
    fn a_grid_with_a_slightly_bigger_cell_beats_a_wider_one() {
        // 2x1 da recuadros de 100 px de ancho y 1x2 de 100,5: gana el mayor aunque sea más angosto.
        let grid = grid_for(2, 200.0, 113.0625, ASPECT);

        assert_eq!((grid.cols, grid.rows), (1, 2));
    }
}
