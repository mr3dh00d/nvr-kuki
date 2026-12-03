//! Fábrica de decodificadores de la app: OpenH264 para H.264, libde265 para H.265.

use nvr_domain::camera::Codec;
use nvr_domain::ports::{DecodeError, DecoderFactory, FrameDecoder};
use nvr_infra::h264::OpenH264Decoder;
use nvr_infra::h265::De265Decoder;

pub struct AppDecoders;

impl DecoderFactory for AppDecoders {
    fn decoder_for(&self, codec: &Codec) -> Result<Box<dyn FrameDecoder>, DecodeError> {
        match codec {
            Codec::H264 => Ok(Box::new(OpenH264Decoder::new()?)),
            Codec::H265 => Ok(Box::new(De265Decoder::new()?)),
            Codec::Unsupported(_) => Err(DecodeError),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvr_domain::ports::AccessUnit;

    const H264_CLIP: &[u8] = include_bytes!("../../../tests/fixtures/video/clip_640x360.h264");
    const H265_CLIP: &[u8] = include_bytes!("../../../tests/fixtures/video/clip_320x180.h265");

    /// Tamaño del cuadro que da el decodificador de `codec` al recibir el clip entero.
    fn decoded_size(codec: Codec, clip: &[u8]) -> Option<(u32, u32)> {
        let mut decoder = AppDecoders.decoder_for(&codec).ok()?;
        let frame = decoder.decode(&AccessUnit(clip.to_vec())).ok()??;
        Some((frame.width, frame.height))
    }

    #[test]
    fn the_factory_gives_each_codec_its_own_decoder_and_refuses_unsupported_ones() {
        assert_eq!(decoded_size(Codec::H264, H264_CLIP), Some((640, 360)));
        assert_eq!(decoded_size(Codec::H265, H265_CLIP), Some((320, 180)));
        assert!(AppDecoders
            .decoder_for(&Codec::Unsupported("mjpeg".to_string()))
            .is_err());
    }
}
