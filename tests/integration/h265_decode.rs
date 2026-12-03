//! Integración: `De265Decoder` con el clip H.265 de prueba (320x180, ~1 s, VPS/SPS/PPS repetidos).

use nvr_domain::ports::{AccessUnit, FrameDecoder};
use nvr_infra::h265::De265Decoder;

const CLIP: &[u8] = include_bytes!("../fixtures/video/clip_320x180.h265");
const CLIP_WIDTH: u32 = 320;
const CLIP_HEIGHT: u32 = 180;

/// Parte el clip Annex-B en unidades de acceso: cada una termina en su NAL de imagen (tipos 0-31)
/// y arrastra delante los VPS/SPS/PPS/SEI que la preceden.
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
        if (nal[header] >> 1) & 0x3f < 32 {
            units.push(std::mem::take(&mut current));
        }
    }
    units
}

#[test]
fn fixture_decodes_into_320x180_rgba_frames() {
    let units = access_units(CLIP);
    assert!(
        units.len() >= 10,
        "el clip trae ~15 imágenes, hay {}",
        units.len()
    );
    let mut decoder = De265Decoder::new().unwrap();
    let mut frames = Vec::new();
    for unit in &units {
        if let Some(frame) = decoder.decode(&AccessUnit(unit.clone())).unwrap() {
            frames.push(frame);
        }
    }
    assert!(
        frames.len() >= 10,
        "se esperaban al menos 10 cuadros, hay {}",
        frames.len()
    );
    for frame in &frames {
        assert_eq!((frame.width, frame.height), (CLIP_WIDTH, CLIP_HEIGHT));
        assert_eq!(frame.rgba.len(), (CLIP_WIDTH * CLIP_HEIGHT * 4) as usize);
        assert!(frame.rgba.chunks(4).all(|px| px[3] == 255), "alfa opaco");
    }
    let first = &frames[0].rgba;
    assert!(
        first.iter().any(|&b| b != first[0]),
        "testsrc no es una imagen plana"
    );
}

#[test]
fn decode_skipping_advances_the_decoder_and_later_frames_still_decode() {
    let units = access_units(CLIP);
    let mut decoder = De265Decoder::new().unwrap();
    for unit in &units[..5] {
        decoder.decode_skipping(&AccessUnit(unit.clone())).unwrap();
    }
    let frames: Vec<_> = units[5..]
        .iter()
        .filter_map(|unit| decoder.decode(&AccessUnit(unit.clone())).unwrap())
        .collect();
    assert!(
        frames.len() >= 4,
        "tras saltar 5 unidades aún salen cuadros, hay {}",
        frames.len()
    );
    assert!(frames
        .iter()
        .all(|f| (f.width, f.height) == (CLIP_WIDTH, CLIP_HEIGHT)));
}

#[test]
fn garbage_bytes_never_panic() {
    let mut decoder = De265Decoder::new().unwrap();
    let mut seed = 0x1234_5678u32;
    let mut noise = |len: usize| -> Vec<u8> {
        (0..len)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect()
    };
    let mut inputs = vec![
        Vec::new(),
        vec![0],
        vec![0, 0, 0, 1],
        vec![0, 0, 0, 1, 0x40, 0x01],
    ];
    inputs.extend((1..20).map(|n| noise(n * 97)));
    // Basura con código de inicio de VPS/SPS/slice por delante.
    for header in [
        [0, 0, 0, 1, 0x40, 0x01],
        [0, 0, 0, 1, 0x42, 0x01],
        [0, 0, 0, 1, 0x26, 0x01],
    ] {
        let mut bytes = header.to_vec();
        bytes.extend(noise(300));
        inputs.push(bytes);
    }
    for bytes in inputs {
        match decoder.decode(&AccessUnit(bytes.clone())) {
            Ok(_) | Err(_) => {}
        }
        let _ = decoder.decode_skipping(&AccessUnit(bytes));
    }
}

#[test]
fn decoder_recovers_after_garbage() {
    let mut decoder = De265Decoder::new().unwrap();
    let _ = decoder.decode(&AccessUnit(vec![
        0, 0, 0, 1, 0x26, 0x01, 0xff, 0xaa, 0x55, 0x00, 0x00, 0x03,
    ]));
    let frames = access_units(CLIP)
        .iter()
        .filter_map(|unit| decoder.decode(&AccessUnit(unit.clone())).ok().flatten())
        .count();
    assert!(
        frames >= 10,
        "tras la basura el clip se decodifica, hay {frames}"
    );
}

fn assert_rejected(clip: &[u8]) {
    let mut decoder = De265Decoder::new().unwrap();
    let results: Vec<_> = access_units(clip)
        .iter()
        .map(|unit| decoder.decode(&AccessUnit(unit.clone())))
        .collect();
    assert!(
        results.iter().any(|r| r.is_err()),
        "el formato no soportado debe dar DecodeError"
    );
    assert!(
        results.iter().all(|r| !matches!(r, Ok(Some(_)))),
        "ningún cuadro RGBA"
    );
}

#[test]
fn yuv444_is_rejected_with_decode_error() {
    assert_rejected(include_bytes!("../fixtures/video/clip_64x64_yuv444p.h265"));
}

#[test]
fn ten_bit_is_rejected_with_decode_error() {
    assert_rejected(include_bytes!(
        "../fixtures/video/clip_64x64_yuv420p10le.h265"
    ));
}
