//! FFI mínima a libde265 (H.265). Solo lo que usa `nvr-infra`; todo `unsafe` extern vive aquí.
//!
//! Los tipos de libde265 son opacos. Un `*mut de265_decoder_context` no se comparte entre hilos
//! sin sincronización: el contexto no es seguro para uso concurrente (no se arrancan hilos de trabajo).

use std::os::raw::{c_int, c_void};

/// `de265_error`: 0 es `DE265_OK`, los avisos y errores son otros valores.
pub type De265Error = c_int;
pub const DE265_OK: De265Error = 0;
/// `DE265_ERROR_WAITING_FOR_INPUT_DATA`: hace falta más entrada, no es un fallo.
pub const DE265_ERROR_WAITING_FOR_INPUT_DATA: De265Error = 13;

/// `DE265_ERROR_IMAGE_BUFFER_FULL`: hay que extraer imágenes antes de seguir.
pub const DE265_ERROR_IMAGE_BUFFER_FULL: De265Error = 9;

/// `de265_chroma_420`.
pub const DE265_CHROMA_420: c_int = 1;

#[repr(C)]
pub struct de265_decoder_context {
    _private: [u8; 0],
}

#[repr(C)]
pub struct de265_image {
    _private: [u8; 0],
}

extern "C" {
    pub fn de265_new_decoder() -> *mut de265_decoder_context;
    pub fn de265_free_decoder(ctx: *mut de265_decoder_context) -> De265Error;
    pub fn de265_push_data(
        ctx: *mut de265_decoder_context,
        data: *const c_void,
        length: c_int,
        pts: i64,
        user_data: *mut c_void,
    ) -> De265Error;
    pub fn de265_push_NAL(
        ctx: *mut de265_decoder_context,
        data: *const c_void,
        length: c_int,
        pts: i64,
        user_data: *mut c_void,
    ) -> De265Error;
    pub fn de265_push_end_of_frame(ctx: *mut de265_decoder_context);
    pub fn de265_flush_data(ctx: *mut de265_decoder_context) -> De265Error;
    pub fn de265_decode(ctx: *mut de265_decoder_context, more: *mut c_int) -> De265Error;
    pub fn de265_get_next_picture(ctx: *mut de265_decoder_context) -> *const de265_image;
    pub fn de265_release_next_picture(ctx: *mut de265_decoder_context);
    pub fn de265_get_image_plane(
        img: *const de265_image,
        channel: c_int,
        out_stride: *mut c_int,
    ) -> *const u8;
    pub fn de265_get_image_width(img: *const de265_image, channel: c_int) -> c_int;
    pub fn de265_get_image_height(img: *const de265_image, channel: c_int) -> c_int;
    pub fn de265_get_chroma_format(img: *const de265_image) -> c_int;
    pub fn de265_get_bits_per_pixel(img: *const de265_image, channel: c_int) -> c_int;
}

#[cfg(test)]
mod tests {
    #[test]
    fn decoder_can_be_created_and_freed() {
        unsafe {
            let ctx = super::de265_new_decoder();
            assert!(!ctx.is_null());
            assert_eq!(super::de265_free_decoder(ctx), super::DE265_OK);
        }
    }
}
