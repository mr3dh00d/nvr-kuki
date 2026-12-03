# Quickstart: validar la feature de punta a punta

**Feature**: `001-camaras-descubrimiento-vista-vivo`. Referencias: [contratos](./contracts/), [modelo de datos](./data-model.md).

## Prerrequisitos

- Docker y Docker Compose en el equipo de desarrollo (Linux). No se instala Rust en el host.
- Para la validación final: un equipo (o VM) con **Windows 7 SP1** y una o más cámaras ONVIF en la misma red.

## A. Pruebas automáticas (dentro de Docker)

```sh
docker compose run --rm dev cargo test --locked --workspace   # unitarias + aceptación + integración con servidor ONVIF/RTSP falso
docker compose run --rm dev cargo mutants -p nvr-domain       # mutation score del dominio, objetivo ≥ 80 %
docker compose run --rm build                                 # compila nvr-kuki.exe (x86_64-pc-windows-gnu, Rust 1.77.2)
```

**Resultado esperado**: tests en verde; `target/x86_64-pc-windows-gnu/release/nvr-kuki.exe` generado, un solo archivo.

## B. Spike de compatibilidad (T001, antes de escribir lógica)

1. Compilar un `hello` con eframe + glow, `retina`, `openh264` y DPAPI usando el toolchain fijado.
2. Copiar el `.exe` a Windows 7 SP1 (VM sin aceleración 3D). Debe abrir una ventana.
3. Si la ventana no abre por OpenGL: repetir con el `opengl32.dll` de Mesa junto al exe ("modo compatible").
4. Decodificar un clip H.264 de prueba y medir CPU a 8 recuadros de 640×360.

**Resultado esperado**: se registra en `research.md` qué ruta (glow nativo o modo compatible) funciona y el consumo medido.
Si algo falla, se aplica el plan B de R1 antes de seguir.

## C. Escenarios manuales con cámaras reales (Windows 7/8/10)

| # | Pasos | Resultado esperado | Spec |
|---|---|---|---|
| 1 | Abrir la app sin configuración | Pantalla de bienvenida con "Buscar cámaras" | US3.5 |
| 2 | Pulsar "Buscar cámaras" | Lista sin duplicados en < 15 s | US1, SC-002 |
| 3 | Elegir una cámara, ingresar credenciales incorrectas | Mensaje en español; no se guarda | US2.2 |
| 4 | Ingresar credenciales correctas | Cámara guardada y lista | US2.1 |
| 5 | Cerrar y reabrir la app | Va directo a la cuadrícula, sin pedir contraseña | US2.3, US4.1 |
| 6 | Revisar `cameras.json` y `logs\` | Ninguna contraseña legible | SC-007, FR-008 |
| 7 | Desenchufar una cámara, esperar, volver a conectarla | "Sin señal", las demás siguen, reaparece sola en < 30 s | US3.2/3.3, SC-005 |
| 8 | Redimensionar / pantalla completa; clic en un recuadro | La cuadrícula se reacomoda; ampliar y volver | US3.4/3.6 |
| 9 | Con 8 cámaras, observar CPU y respuesta de la UI | Fluido; clics responden en < 1 s | SC-004 |
| 10 | Corromper `cameras.json` a propósito y abrir | Aviso en español, arranca vacío, deja copia `.bak` | Casos límite |
