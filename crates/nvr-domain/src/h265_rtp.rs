//! Despaquetizado H.265 sobre RTP (RFC 7798, sin DONL): paquetes RTP a unidades de acceso Annex-B
//! (contracts/h265-rtp.md). Puro: sin red ni reloj.

use crate::ports::AccessUnit;

/// Reconstruye unidades de acceso Annex-B a partir de paquetes RTP H.265.
#[derive(Debug, Default)]
pub struct H265Depacketizer {
    /// Unidad en curso, en Annex-B.
    current: Vec<u8>,
    /// Timestamp RTP de la unidad en curso.
    timestamp: Option<u32>,
    /// Último número de secuencia visto.
    last_seq: Option<u16>,
    /// La unidad en curso perdió datos: se descarta al cerrarse.
    damaged: bool,
    /// NAL fragmentada en reconstrucción (cabecera original + datos).
    fragment: Option<Vec<u8>>,
}

const START_CODE: [u8; 4] = [0, 0, 0, 1];
const TYPE_AP: u8 = 48;
const TYPE_FU: u8 = 49;

impl H265Depacketizer {
    pub fn new() -> Self {
        H265Depacketizer::default()
    }

    /// Un paquete RTP (cabecera ya separada): número de secuencia, timestamp, marker y payload.
    /// Devuelve las unidades de acceso completas que este paquete cierra (0, 1 o 2).
    pub fn push(
        &mut self,
        seq: u16,
        timestamp: u32,
        marker: bool,
        payload: &[u8],
    ) -> Vec<AccessUnit> {
        let mut out = Vec::new();
        let gap = self
            .last_seq
            .map_or(false, |last| seq != last.wrapping_add(1));
        self.last_seq = Some(seq);
        if gap {
            self.damaged = true;
            self.fragment = None;
        }
        if self.timestamp.map_or(false, |t| t != timestamp) {
            out.extend(self.close());
            self.damaged = gap;
        }
        self.timestamp = Some(timestamp);
        self.absorb(payload);
        if marker {
            out.extend(self.close());
        }
        out
    }

    /// Cierra la unidad en curso: la entrega si está íntegra y no vacía.
    fn close(&mut self) -> Option<AccessUnit> {
        let complete = !self.damaged && self.fragment.is_none() && !self.current.is_empty();
        let unit = std::mem::take(&mut self.current);
        self.damaged = false;
        self.fragment = None;
        self.timestamp = None;
        complete.then_some(AccessUnit(unit))
    }

    fn add_nal(&mut self, nal: &[u8]) {
        self.current.extend_from_slice(&START_CODE);
        self.current.extend_from_slice(nal);
    }

    fn absorb(&mut self, payload: &[u8]) {
        if payload.len() < 2 {
            return;
        }
        match (payload[0] >> 1) & 0x3f {
            0..=47 => self.add_nal(payload),
            TYPE_AP => self.absorb_aggregation(&payload[2..]),
            TYPE_FU => self.absorb_fragment(payload),
            _ => {}
        }
    }

    fn absorb_aggregation(&mut self, mut rest: &[u8]) {
        let mut nals = Vec::new();
        while !rest.is_empty() {
            let Some(size) = rest
                .get(..2)
                .map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
            else {
                return;
            };
            let Some(nal) = rest.get(2..2 + size) else {
                return;
            };
            nals.push(nal);
            rest = &rest[2 + size..];
        }
        for nal in nals {
            self.add_nal(nal);
        }
    }

    fn absorb_fragment(&mut self, payload: &[u8]) {
        let Some(&fu_header) = payload.get(2) else {
            return;
        };
        let (start, end) = (fu_header & 0x80 != 0, fu_header & 0x40 != 0);
        let data = &payload[3..];
        if start {
            // Un inicio con otro fragmento abierto es que se perdió su cierre.
            if self.fragment.is_some() {
                self.damaged = true;
            }
            let header = [(payload[0] & 0x81) + ((fu_header & 0x3f) << 1), payload[1]];
            self.fragment = Some([&header[..], data].concat());
        } else if let Some(fragment) = self.fragment.as_mut() {
            fragment.extend_from_slice(data);
        } else {
            self.damaged = true;
            return;
        }
        if end {
            if let Some(nal) = self.fragment.take() {
                self.add_nal(&nal);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SC: [u8; 4] = [0, 0, 0, 1];

    #[test]
    fn single_nal_with_marker_yields_one_annex_b_unit() {
        let mut d = H265Depacketizer::new();
        let nal = [0x26, 0x01, 0xaa, 0xbb];

        let units = d.push(10, 1000, true, &nal);

        assert_eq!(units, vec![AccessUnit([&SC[..], &nal[..]].concat())]);
    }

    fn annex_b(nals: &[&[u8]]) -> AccessUnit {
        AccessUnit(nals.iter().flat_map(|n| [&SC[..], n].concat()).collect())
    }

    /// Paquete de agregación (tipo 48) con las NAL dadas.
    fn ap(nals: &[&[u8]]) -> Vec<u8> {
        let mut out = vec![48 << 1, 1];
        for nal in nals {
            out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
            out.extend_from_slice(nal);
        }
        out
    }

    /// Fragmento FU (tipo 49) de una NAL de tipo `nal_type` con F/LayerId/TID tomados de `first`.
    fn fu(first: u8, tid: u8, start: bool, end: bool, nal_type: u8, data: &[u8]) -> Vec<u8> {
        let mut out = vec![(first & 0x81) | (49 << 1), tid];
        out.push(u8::from(start) << 7 | u8::from(end) << 6 | nal_type);
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn an_aggregation_packet_is_split_into_its_nals() {
        let mut d = H265Depacketizer::new();
        let (vps, sps) = ([0x40, 0x01, 1, 2], [0x42, 0x01, 3]);

        let units = d.push(1, 50, true, &ap(&[&vps, &sps]));

        assert_eq!(units, vec![annex_b(&[&vps, &sps])]);
    }

    #[test]
    fn an_aggregation_packet_with_an_oversized_length_is_dropped_whole() {
        let mut d = H265Depacketizer::new();
        let mut packet = ap(&[&[0x40, 0x01, 1], &[0x42, 0x01, 2]]);
        packet[2 + 2 + 3 + 1] = 9; // el segundo tamaño excede lo que queda

        assert_eq!(d.push(1, 50, true, &packet), vec![]);
    }

    #[test]
    fn an_ap_whose_last_size_field_is_cut_short_is_dropped_whole() {
        let mut d = H265Depacketizer::new();
        let mut packet = ap(&[&[0x40, 0x01, 1]]);
        packet.push(0); // un solo byte de un campo de tamaño

        assert_eq!(d.push(1, 50, true, &packet), vec![]);
    }

    #[test]
    fn fragments_rebuild_the_original_header_and_concatenate() {
        let mut d = H265Depacketizer::new();
        // IDR_W_RADL (19), F = 1, LayerId = 1 (bit 0 del byte 0), TID = 3
        let first = 0x80 | (19 << 1) | 1;
        let tid = 3;

        assert_eq!(
            d.push(1, 7, false, &fu(first, tid, true, false, 19, &[1, 2])),
            vec![]
        );
        assert_eq!(
            d.push(2, 7, false, &fu(first, tid, false, false, 19, &[3])),
            vec![]
        );
        let units = d.push(3, 7, true, &fu(first, tid, false, true, 19, &[4, 5]));

        assert_eq!(units, vec![annex_b(&[&[first, tid, 1, 2, 3, 4, 5]])]);
    }

    #[test]
    fn a_single_packet_fragment_with_start_and_end_is_a_whole_nal() {
        let mut d = H265Depacketizer::new();

        let units = d.push(1, 7, true, &fu(0x26, 1, true, true, 19, &[9]));

        assert_eq!(units, vec![annex_b(&[&[(19 << 1), 1, 9]])]);
    }

    #[test]
    fn a_fragment_without_start_drops_the_unit_in_progress() {
        let mut d = H265Depacketizer::new();
        d.push(1, 7, false, &[0x40, 0x01, 1]);
        d.push(2, 7, false, &fu(0x26, 1, false, false, 19, &[1]));

        assert_eq!(d.push(3, 7, true, &[0x26, 0x01, 2]), vec![]);
        // la siguiente unidad sale entera
        assert_eq!(
            d.push(4, 8, true, &[0x02, 0x01, 3]),
            vec![annex_b(&[&[0x02, 0x01, 3]])]
        );
    }

    #[test]
    fn a_sequence_gap_inside_a_fragment_drops_the_unit() {
        let mut d = H265Depacketizer::new();
        d.push(1, 7, false, &fu(0x26, 1, true, false, 19, &[1]));

        // falta el 2
        assert_eq!(
            d.push(3, 7, true, &fu(0x26, 1, false, true, 19, &[3])),
            vec![]
        );
        assert_eq!(
            d.push(4, 8, true, &[0x02, 0x01, 3]),
            vec![annex_b(&[&[0x02, 0x01, 3]])]
        );
    }

    #[test]
    fn a_sequence_gap_outside_fragments_drops_the_unit_when_it_closes() {
        let mut d = H265Depacketizer::new();
        d.push(1, 7, false, &[0x40, 0x01, 1]);

        assert_eq!(d.push(3, 7, true, &[0x26, 0x01, 2]), vec![]);
        assert_eq!(
            d.push(4, 8, true, &[0x02, 0x01, 3]),
            vec![annex_b(&[&[0x02, 0x01, 3]])]
        );
    }

    #[test]
    fn consecutive_sequence_numbers_are_not_a_gap() {
        let mut d = H265Depacketizer::new();
        d.push(1, 7, false, &[0x40, 0x01, 1]);

        let units = d.push(2, 7, true, &[0x26, 0x01, 2]);

        assert_eq!(units, vec![annex_b(&[&[0x40, 0x01, 1], &[0x26, 0x01, 2]])]);
    }

    #[test]
    fn a_timestamp_change_without_marker_closes_the_previous_unit() {
        let mut d = H265Depacketizer::new();
        assert_eq!(d.push(1, 7, false, &[0x02, 0x01, 1]), vec![]);

        let units = d.push(2, 8, false, &[0x02, 0x01, 2]);

        assert_eq!(units, vec![annex_b(&[&[0x02, 0x01, 1]])]);
        // y la nueva unidad sigue abierta
        assert_eq!(
            d.push(3, 8, true, &[0x02, 0x01, 3]),
            vec![annex_b(&[&[0x02, 0x01, 2], &[0x02, 0x01, 3]])]
        );
    }

    #[test]
    fn a_timestamp_change_plus_marker_can_yield_two_units() {
        let mut d = H265Depacketizer::new();
        d.push(1, 7, false, &[0x02, 0x01, 1]);

        let units = d.push(2, 8, true, &[0x02, 0x01, 2]);

        assert_eq!(
            units,
            vec![annex_b(&[&[0x02, 0x01, 1]]), annex_b(&[&[0x02, 0x01, 2]])]
        );
    }

    #[test]
    fn paci_reserved_types_and_tiny_payloads_are_discarded() {
        let mut d = H265Depacketizer::new();
        assert_eq!(d.push(1, 7, true, &[50 << 1, 1, 9]), vec![]); // PACI
        assert_eq!(d.push(2, 8, true, &[51 << 1, 1, 9]), vec![]); // primer reservado
        assert_eq!(d.push(3, 9, true, &[63 << 1, 1, 9]), vec![]); // último reservado
        assert_eq!(d.push(4, 10, true, &[0x26]), vec![]); // 1 byte
        assert_eq!(d.push(5, 11, true, &[]), vec![]);
        // el tipo 47 (último de NAL única) sí pasa
        assert_eq!(
            d.push(6, 12, true, &[47 << 1, 1]),
            vec![annex_b(&[&[47 << 1, 1]])]
        );
        // el tipo 0 también
        assert_eq!(d.push(7, 13, true, &[0, 1]), vec![annex_b(&[&[0, 1]])]);
    }

    #[test]
    fn the_sequence_wrap_from_65535_to_0_is_not_a_gap() {
        let mut d = H265Depacketizer::new();
        d.push(65535, 7, false, &[0x40, 0x01, 1]);

        let units = d.push(0, 7, true, &[0x26, 0x01, 2]);

        assert_eq!(units, vec![annex_b(&[&[0x40, 0x01, 1], &[0x26, 0x01, 2]])]);
    }

    #[test]
    fn a_unit_without_nals_is_not_emitted() {
        let mut d = H265Depacketizer::new();

        assert_eq!(d.push(1, 7, true, &[50 << 1, 1, 9]), vec![]);
        assert_eq!(d.push(2, 8, false, &[0x02, 0x01, 1]).len(), 0);
    }

    #[test]
    fn a_new_fragment_start_over_an_open_one_drops_the_unit() {
        let mut d = H265Depacketizer::new();
        d.push(1, 7, false, &fu(0x26, 1, true, false, 19, &[1]));
        d.push(2, 7, false, &fu(0x26, 1, true, false, 19, &[2]));

        assert_eq!(
            d.push(3, 7, true, &fu(0x26, 1, false, true, 19, &[3])),
            vec![]
        );
    }
}
