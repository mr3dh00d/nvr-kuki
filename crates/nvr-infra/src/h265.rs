//! Decodificador H.265 con libde265: unidades de acceso Annex-B -> cuadros RGBA.

use std::os::raw::c_int;
use std::ptr;

use libde265_sys as ffi;
use nvr_domain::ports::{AccessUnit, DecodeError, Frame, FrameDecoder};

/// Tope de llamadas a `de265_decode` por unidad: protege de un bucle si el decodificador no avanza.
const MAX_DECODE_STEPS: usize = 10_000;

/// Decodificador de software (libde265 enlazado estático, sin hilos de trabajo propios).
/// La conversión YUV -> RGBA ocurre aquí, en el hilo de decodificación.
///
/// Seguridad: este es el único módulo con `unsafe` junto con `libde265-sys`. `ctx` es un contexto
/// de libde265 que esta estructura posee en exclusiva: se crea en `new`, se usa solo con `&mut self`
/// y se libera una sola vez en `Drop`. Las imágenes que devuelve libde265 viven hasta la siguiente
/// llamada al contexto, así que se copian (a RGBA) antes de liberarlas con `de265_release_next_picture`.
pub struct De265Decoder {
    ctx: *mut ffi::de265_decoder_context,
}

// SAFETY: el contexto no tiene afinidad de hilo ni estado compartido con otras instancias, y
// `De265Decoder` no es `Sync`: solo un hilo lo usa a la vez.
unsafe impl Send for De265Decoder {}

impl De265Decoder {
    pub fn new() -> Result<Self, DecodeError> {
        // SAFETY: no tiene precondiciones; devuelve NULL si no hay memoria.
        let ctx = unsafe { ffi::de265_new_decoder() };
        if ctx.is_null() {
            return Err(DecodeError);
        }
        Ok(De265Decoder { ctx })
    }

    /// Empuja la unidad, decodifica todo lo posible y devuelve el cuadro más reciente si `convert`.
    fn run(&mut self, unit: &AccessUnit, convert: bool) -> Result<Option<Frame>, DecodeError> {
        let data = &unit.0;
        if data.is_empty() {
            return Ok(None);
        }
        let len = c_int::try_from(data.len()).map_err(|_| DecodeError)?;
        // SAFETY: `ctx` es válido; `data` apunta a `len` bytes legibles durante la llamada y libde265
        // copia lo que necesita.
        let pushed = unsafe {
            let err = ffi::de265_push_data(self.ctx, data.as_ptr().cast(), len, 0, ptr::null_mut());
            ffi::de265_push_end_of_frame(self.ctx);
            err
        };
        if pushed != ffi::DE265_OK {
            return Err(DecodeError);
        }
        let mut latest = None;
        let mut failed = false;
        for _ in 0..MAX_DECODE_STEPS {
            let mut more: c_int = 0;
            // SAFETY: `ctx` es válido y `more` es un entero local escribible.
            let err = unsafe { ffi::de265_decode(self.ctx, &mut more) };
            self.drain_pictures(convert, &mut latest)?;
            match next_step(err, more) {
                Step::Continue => {}
                Step::Stop => break,
                Step::Fail => {
                    failed = true;
                    break;
                }
            }
        }
        match (latest, failed) {
            (Some(frame), _) => Ok(Some(frame)),
            (None, true) => Err(DecodeError),
            (None, false) => Ok(None),
        }
    }

    /// Saca del decodificador todas las imágenes listas; conserva la más reciente convertida.
    fn drain_pictures(
        &mut self,
        convert: bool,
        latest: &mut Option<Frame>,
    ) -> Result<(), DecodeError> {
        loop {
            // SAFETY: `ctx` es válido; devuelve NULL si no hay imagen lista.
            let image = unsafe { ffi::de265_get_next_picture(self.ctx) };
            if image.is_null() {
                return Ok(());
            }
            // SAFETY: `image` es válida hasta la siguiente llamada al contexto (`release` incluida).
            let frame = unsafe { read_picture(image, convert) };
            // SAFETY: `ctx` es válido y `image` no se usa después.
            unsafe { ffi::de265_release_next_picture(self.ctx) };
            if let Some(frame) = frame? {
                *latest = Some(frame);
            }
        }
    }
}

/// Valida el formato de la imagen (solo 8 bits 4:2:0) y, si `convert`, la copia a RGBA.
///
/// # Safety
/// `image` debe ser una imagen válida de libde265 que siga viva durante la llamada.
unsafe fn read_picture(
    image: *const ffi::de265_image,
    convert: bool,
) -> Result<Option<Frame>, DecodeError> {
    if ffi::de265_get_chroma_format(image) != ffi::DE265_CHROMA_420
        || (0..3).any(|channel| ffi::de265_get_bits_per_pixel(image, channel) != 8)
    {
        return Err(DecodeError);
    }
    if !convert {
        return Ok(None);
    }
    let width = usize::try_from(ffi::de265_get_image_width(image, 0)).map_err(|_| DecodeError)?;
    let height = usize::try_from(ffi::de265_get_image_height(image, 0)).map_err(|_| DecodeError)?;
    let chroma_width = (width + 1) / 2;
    let chroma_height = (height + 1) / 2;
    if width == 0 || height == 0 {
        return Err(DecodeError);
    }
    let plane = |channel: c_int, w: usize, h: usize| -> Result<(&[u8], usize), DecodeError> {
        let mut stride: c_int = 0;
        let data = ffi::de265_get_image_plane(image, channel, &mut stride);
        let stride = usize::try_from(stride).map_err(|_| DecodeError)?;
        if data.is_null() || stride < w {
            return Err(DecodeError);
        }
        // SAFETY: libde265 reserva `stride` bytes por fila para las `h` filas del plano.
        Ok((
            std::slice::from_raw_parts(data, stride * (h - 1) + w),
            stride,
        ))
    };
    let y = plane(0, width, height)?;
    let u = plane(1, chroma_width, chroma_height)?;
    let v = plane(2, chroma_width, chroma_height)?;
    let mut rgba = vec![0u8; width * height * 4];
    yuv420_to_rgba(width, height, y, u, v, &mut rgba);
    Ok(Some(Frame {
        width: width as u32,
        height: height as u32,
        rgba,
    }))
}

/// Qué hacer tras un `de265_decode`.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    Continue,
    Stop,
    Fail,
}

/// Primera advertencia de libde265: los códigos desde aquí no son errores (`de265_isOK`).
const FIRST_WARNING: c_int = 1000;

fn next_step(err: c_int, more: c_int) -> Step {
    if err == ffi::DE265_ERROR_WAITING_FOR_INPUT_DATA || more == 0 {
        Step::Stop
    } else if err == ffi::DE265_OK
        || err == ffi::DE265_ERROR_IMAGE_BUFFER_FULL
        || err >= FIRST_WARNING
    {
        Step::Continue
    } else {
        Step::Fail
    }
}

impl Drop for De265Decoder {
    fn drop(&mut self) {
        // SAFETY: `ctx` es válido y es la única liberación.
        unsafe { ffi::de265_free_decoder(self.ctx) };
    }
}

impl FrameDecoder for De265Decoder {
    fn decode(&mut self, unit: &AccessUnit) -> Result<Option<Frame>, DecodeError> {
        self.run(unit, true)
    }

    fn decode_skipping(&mut self, unit: &AccessUnit) -> Result<(), DecodeError> {
        self.run(unit, false).map(|_| ())
    }
}

/// Convierte un cuadro YUV 4:2:0 de 8 bits (BT.601, rango limitado) a RGBA con alfa 255.
/// `out` debe medir `width * height * 4`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn yuv420_to_rgba(
    width: usize,
    height: usize,
    y: (&[u8], usize),
    u: (&[u8], usize),
    v: (&[u8], usize),
    out: &mut [u8],
) {
    for row in 0..height {
        for col in 0..width {
            let luma = 298 * (i32::from(y.0[row * y.1 + col]) - 16);
            let d = i32::from(u.0[(row / 2) * u.1 + col / 2]) - 128;
            let e = i32::from(v.0[(row / 2) * v.1 + col / 2]) - 128;
            let channel = |value: i32| ((value + 128) >> 8).clamp(0, 255) as u8;
            let at = (row * width + col) * 4;
            out[at..at + 4].copy_from_slice(&[
                channel(luma + 409 * e),
                channel(luma - 100 * d - 208 * e),
                channel(luma + 516 * d),
                255,
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert_flat(y: u8, u: u8, v: u8) -> [u8; 4] {
        let mut out = [0u8; 8];
        yuv420_to_rgba(2, 1, (&[y, y], 2), (&[u], 1), (&[v], 1), &mut out);
        assert_eq!(out[..4], out[4..], "los dos píxeles comparten croma y luma");
        [out[0], out[1], out[2], out[3]]
    }

    /// Cada fila usa su propia luma (fila × stride), con un stride mayor que el ancho.
    #[test]
    fn each_row_reads_its_own_luma_with_a_padded_stride() {
        let y = [16, 16, 0, 0, 235, 235, 0, 0];
        let mut out = [0u8; 16];
        yuv420_to_rgba(2, 2, (&y, 4), (&[128], 1), (&[128], 1), &mut out);
        assert_eq!(out[..8], [0, 0, 0, 255, 0, 0, 0, 255], "fila 0 negra");
        assert_eq!(
            out[8..],
            [255, 255, 255, 255, 255, 255, 255, 255],
            "fila 1 blanca"
        );
    }

    /// Paso del bucle de decodificación según el código de libde265 (`de265_isOK`: advertencias >= 1000 no son error).
    #[test]
    fn a_decode_step_continues_on_ok_buffer_full_and_warnings_and_fails_only_on_errors() {
        const WARNING: c_int = 1002;
        const ERROR: c_int = 8;
        assert_eq!(next_step(ffi::DE265_OK, 1), Step::Continue);
        assert_eq!(
            next_step(ffi::DE265_ERROR_IMAGE_BUFFER_FULL, 1),
            Step::Continue
        );
        assert_eq!(next_step(WARNING, 1), Step::Continue);
        assert_eq!(next_step(999, 1), Step::Fail);
        assert_eq!(next_step(ERROR, 1), Step::Fail);
        assert_eq!(next_step(ffi::DE265_OK, 0), Step::Stop);
        assert_eq!(
            next_step(ffi::DE265_ERROR_WAITING_FOR_INPUT_DATA, 1),
            Step::Stop
        );
    }

    #[test]
    fn limited_range_black_white_and_gray() {
        assert_eq!(convert_flat(16, 128, 128), [0, 0, 0, 255]);
        assert_eq!(convert_flat(235, 128, 128), [255, 255, 255, 255]);
        assert_eq!(convert_flat(126, 128, 128), [128, 128, 128, 255]);
    }

    #[test]
    fn known_color_uses_chroma() {
        // Rojo, azul y verde puros según BT.601 limitado.
        assert_eq!(convert_flat(81, 90, 240), [255, 0, 0, 255]);
        assert_eq!(convert_flat(41, 240, 110), [0, 0, 255, 255]);
        assert_eq!(convert_flat(145, 54, 34), [0, 255, 1, 255]);
    }

    #[test]
    fn odd_dimensions_use_the_right_chroma_sample() {
        // 3x3: el croma mide 2x2 y su stride (3) es mayor que su ancho; el píxel (2,2) usa el croma (1,1).
        let y = [81u8; 9];
        let u = [90, 128, 99, 128, 54, 99];
        let v = [240, 128, 99, 128, 34, 99];
        let mut out = [0u8; 36];
        yuv420_to_rgba(3, 3, (&y, 3), (&u[..], 3), (&v[..], 3), &mut out);
        let pixel = |x: usize, row: usize| &out[(row * 3 + x) * 4..(row * 3 + x) * 4 + 4];
        assert_eq!(pixel(0, 0), [255, 0, 0, 255], "croma (0,0)");
        assert_eq!(pixel(1, 1), [255, 0, 0, 255], "croma (0,0) de nuevo");
        assert_eq!(pixel(2, 0)[3], 255);
        assert_eq!(
            pixel(2, 2),
            [0, 181, 0, 255],
            "el píxel (2,2) toma el croma (1,1)"
        );
    }
}
