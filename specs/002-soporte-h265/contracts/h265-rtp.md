# Contrato: despaquetizado H.265 (RFC 7798)

API pura en `nvr-domain::h265_rtp`:

```rust
pub struct H265Depacketizer { /* estado */ }
impl H265Depacketizer {
    pub fn new() -> Self;
    /// Un paquete RTP (cabecera ya separada): número de secuencia, timestamp, marker y payload.
    /// Devuelve las unidades de acceso Annex-B completas que este paquete cierra (0 o 1, a veces 2 si el
    /// timestamp cambia sin marker).
    pub fn push(&mut self, seq: u16, timestamp: u32, marker: bool, payload: &[u8]) -> Vec<AccessUnit>;
}
```

Reglas:

- Cabecera de NAL H.265: 2 bytes; tipo = `(payload[0] >> 1) & 0x3F`. Payload < 2 bytes → se descarta.
- Tipos 0–47: NAL única → se agrega a la unidad en curso.
- Tipo 48 (AP): secuencia de `[tamaño u16 BE][NAL]`; cada NAL se agrega; un tamaño que excede el payload descarta el
  paquete entero.
- Tipo 49 (FU): byte 3 = `S|E|tipo(6)`. `S` reconstruye la cabecera original (tipo del FU, mismos `F`, `LayerId`,
  `TID`) y empieza un fragmento; los siguientes se concatenan; `E` lo cierra y lo agrega a la unidad. Un fragmento
  sin `S` previo, o con salto de secuencia en medio, descarta el fragmento y **toda la unidad en curso**.
- Tipo 50 (PACI) y 51–63: se descartan.
- Salto de número de secuencia (con envoltura u16) fuera de un FU: la unidad en curso se marca dañada y se descarta al
  cerrarse.
- Cierre de unidad: `marker = true`, o llega un paquete con timestamp distinto (se cierra la anterior antes de
  procesar el nuevo). Una unidad vacía no se emite.
- Salida: cada NAL precedida de `00 00 00 01`, en orden de llegada.
- Sin DONL (`sprop-max-don-diff` = 0), único modo usado por cámaras.

Selección de perfiles: ver `data-model.md`.
