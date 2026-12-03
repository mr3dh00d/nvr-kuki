//! Integración: `OpenH264Decoder` y `RetinaVideoSource` con el clip H.264 de prueba.

use nvr_domain::ports::{AccessUnit, FrameDecoder};
use nvr_infra::h264::OpenH264Decoder;

const CLIP: &[u8] = include_bytes!("../fixtures/video/clip_640x360.h264");
const CLIP_WIDTH: u32 = 640;
const CLIP_HEIGHT: u32 = 360;

/// Parte el clip Annex-B en unidades de acceso: cada una termina en su NAL de imagen (tipo 1 o 5)
/// y arrastra delante los SPS/PPS que la preceden.
fn access_units(clip: &[u8]) -> Vec<Vec<u8>> {
    let starts: Vec<usize> = (0..clip.len().saturating_sub(3))
        .filter(|&i| clip[i..i + 3] == [0, 0, 1])
        .map(|i| if i > 0 && clip[i - 1] == 0 { i - 1 } else { i })
        .collect();
    let mut units = Vec::new();
    let mut current = Vec::new();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(clip.len());
        let nal = &clip[start..end];
        let header = nal.iter().position(|&b| b == 1).unwrap() + 1;
        current.extend_from_slice(nal);
        if matches!(nal[header] & 0x1f, 1 | 5) {
            units.push(std::mem::take(&mut current));
        }
    }
    units
}

#[test]
fn the_decoder_turns_the_test_clip_into_an_rgba_frame_of_640_by_360() {
    let units = access_units(CLIP);
    let mut decoder = OpenH264Decoder::new().unwrap();

    let frame = decoder
        .decode(&AccessUnit(units[0].clone()))
        .unwrap()
        .expect("el primer cuadro (SPS + PPS + IDR) se decodifica");

    assert_eq!((frame.width, frame.height), (CLIP_WIDTH, CLIP_HEIGHT));
    assert_eq!(frame.rgba.len(), (CLIP_WIDTH * CLIP_HEIGHT * 4) as usize);
    let pixel = |x: usize, y: usize| {
        let i = (y * CLIP_WIDTH as usize + x) * 4;
        &frame.rgba[i..i + 4]
    };
    let square = pixel(90, 180);
    assert!(
        square[0] > 180 && square[1] < 100 && square[2] < 100,
        "cuadrado rojo: {square:?}"
    );
    assert_eq!(square[3], 255);
}
