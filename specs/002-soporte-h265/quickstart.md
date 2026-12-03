# Quickstart: validar el soporte H.265

## 1. Prototipo en el PC Windows (antes de cablear; research R6)

1. Descargar `h265-probe.exe` (lo genera `docker compose run --rm dev cargo build --release --locked --target x86_64-pc-windows-gnu -p nvr-infra --example h265_probe`).
2. En una consola de Windows: `set NVR_PASS=<contraseña>` y luego
   `h265-probe.exe rtsp://192.168.1.171:554/onvif2 admin 60` y lo mismo con `/onvif1`.
3. Esperado: códec `h265`, resolución de la cámara, y en el resumen fps ≥ 10 y CPU ≤ 50 % para `/onvif2`
   (SC-002/SC-003). Anotar CPU y núcleos del equipo que imprime el resumen.

## 2. App completa

| # | Escenario | Esperado |
|---|---|---|
| 1 | Agregar la Yoosee por IP (`192.168.1.171`, usuario `admin`) | Se guarda, sin "formato compatible" (US1.1) |
| 2 | Abrir la vista en vivo | Recuadro con video en movimiento, nombre y estado (US1.2) |
| 3 | Clic en el recuadro | Ampliada en `/onvif1`, volver funciona (US1.3) |
| 4 | Junto a una cámara H.264 (si hay) | Ambas en vivo a la vez (US1.4) |
| 5 | Desenchufar la Yoosee 1 min y volver a enchufarla | "Sin señal" y vuelve sola en < 30 s (US1.5, SC-006) |
| 6 | Administrador de tareas con la cuadrícula abierta | CPU ≤ 50 %, clics responden en < 1 s (SC-002/003) |
| 7 | Archivo `cameras.json` de v1.0.x | Las cámaras guardadas siguen funcionando (FR-008) |

Tests automáticos: `docker compose run --rm dev cargo test --locked --workspace`.
