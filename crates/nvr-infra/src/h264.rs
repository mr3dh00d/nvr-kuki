//! Decodificador H.264 con OpenH264: unidades de acceso Annex-B -> cuadros RGBA.

use nvr_domain::ports::{AccessUnit, DecodeError, Frame, FrameDecoder};
use openh264::decoder::Decoder;
use openh264::OpenH264API;

/// Decodificador de software (OpenH264 enlazado estático). La conversión YUV -> RGBA ocurre aquí,
/// en el hilo de decodificación y no en el de la interfaz (research R6).
pub struct OpenH264Decoder {
    decoder: Decoder,
}

impl OpenH264Decoder {
    pub fn new() -> Result<Self, DecodeError> {
        let decoder = Decoder::new(OpenH264API::from_source()).map_err(|_| DecodeError)?;
        Ok(OpenH264Decoder { decoder })
    }
}

impl FrameDecoder for OpenH264Decoder {
    fn decode(&mut self, unit: &AccessUnit) -> Result<Option<Frame>, DecodeError> {
        let Some(yuv) = self.decoder.decode(&unit.0).map_err(|_| DecodeError)? else {
            return Ok(None);
        };
        let (width, height) = yuv.dimension_rgb();
        let mut rgba = vec![0u8; width * height * 4];
        yuv.write_rgba8(&mut rgba);
        Ok(Some(Frame {
            width: width as u32,
            height: height as u32,
            rgba,
        }))
    }

    fn decode_skipping(&mut self, unit: &AccessUnit) -> Result<(), DecodeError> {
        self.decoder
            .decode(&unit.0)
            .map(|_| ())
            .map_err(|_| DecodeError)
    }
}
