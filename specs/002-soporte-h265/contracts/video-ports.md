# Contrato: puertos de video (cambios sobre v1)

```rust
/// Stream abierto: informa su códec real (de la pista RTSP) además de entregar unidades Annex-B.
trait VideoStream {
    fn codec(&self) -> Codec;                       // NUEVO: H264 o H265
    fn next_access_unit(&mut self, timeout: Duration) -> Result<AccessUnit, StreamError>;
}

/// NUEVO: crea un decodificador para un códec. Error si el códec no es H264/H265.
trait DecoderFactory {
    fn decoder_for(&self, codec: &Codec) -> Result<Box<dyn FrameDecoder>, DecodeError>;
}
```

- `VideoSource::open` devuelve `Ok` para pistas `h264` y `h265`; cualquier otra → `StreamError::UnsupportedCodec`
  (igual que v1).
- `SessionEnv` reemplaza `decoder: &mut dyn FrameDecoder` por `decoders: &dyn DecoderFactory`; la sesión guarda el
  `Box<dyn FrameDecoder>` creado al abrir y lo descarta al cerrar o reconectar.
- `FrameDecoder` no cambia: `decode` → `Option<Frame>` RGBA, `decode_skipping` decodifica sin convertir.
- El plan B (`probe_rtsp_paths`) y `inspect_camera` guardan en `StreamSelection.codec` el códec real (plan B: el
  `codec()` del stream principal abierto; ONVIF: el del perfil de cuadrícula).
- `PortsFactory` de la app entrega una fábrica que crea `OpenH264Decoder` o `De265Decoder`.
