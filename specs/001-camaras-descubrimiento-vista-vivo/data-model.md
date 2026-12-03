# Data Model: Descubrimiento de cámaras y vista en vivo

**Feature**: `001-camaras-descubrimiento-vista-vivo` | Todo vive en `nvr-domain` salvo lo marcado.

## Entidades

### DiscoveredCamera (en memoria, no se persiste)

| Campo | Tipo | Reglas |
|---|---|---|
| `device_id` | `DeviceId` | Identificador estable: UUID de la dirección WS-Discovery (`urn:uuid:…`) o, si falta, MAC/serial de `GetDeviceInformation`. **Clave de deduplicación (FR-003)**. |
| `display_name` | `String` | Nombre informado (scope `onvif://www.onvif.org/name/…` o modelo); si no hay, `"Cámara <ip>"`. |
| `address` | `Ipv4Addr` + puerto | URL de servicio ONVIF (`XAddrs`). Debe ser una IP de la LAN (FR-002); si no, se descarta. |
| `already_saved` | `bool` | Derivado: `true` si `device_id` coincide con una `SavedCamera` (escenario 1.4). |

### SavedCamera (se persiste)

| Campo | Tipo | Reglas |
|---|---|---|
| `device_id` | `DeviceId` | Único dentro del almacén. |
| `name` | `String` | Editable por el usuario. 1–60 caracteres, sin saltos de línea. Puede repetirse (se distingue por IP). |
| `service_url` | `Url` | Se actualiza si la cámara cambia de IP (caso límite). |
| `credentials` | `Credentials` | Obligatorio; solo se guarda si fue validada (FR-006). |
| `streams` | `StreamSelection` | `grid` (sub-stream) y `full` (stream principal), con su URL RTSP **sin** credenciales. |

### Credentials

| Campo | Tipo | Reglas |
|---|---|---|
| `username` | `String` | No vacío; acepta Unicode. |
| `password` | `Password` | Tipo opaco: `Debug`/`Display` muestran `***`; nunca se serializa en claro; vacío permitido (algunas cámaras). |

### StreamSelection

| Campo | Tipo | Reglas |
|---|---|---|
| `grid_uri` | `RtspUri` | Perfil con menor resolución. |
| `full_uri` | `RtspUri` | Perfil con mayor resolución. Si hay un solo perfil, ambos coinciden. |
| `codec` | `Codec` | `H264` o `Unsupported(String)`; solo `H264` se muestra (research R5). |

### CameraStatus (en memoria, por cámara en la vista en vivo)

Máquina de estados:

```text
Connecting ──ok──▶ Live ──fallo──▶ NoSignal ──reintento──▶ Connecting
     │                                   ▲
     └────────── fallo ──────────────────┘
Connecting/Live ──códec no soportado──▶ Unsupported   (terminal hasta cambiar la cámara)
Connecting ──401/credenciales──▶ AuthFailed           (terminal; pide nuevas credenciales)
```

- Reintentos con espera exponencial con tope (1 s, 2 s, 4 s … máx. 15 s) y *jitter* (SC-005: vuelve en < 30 s).
- `AuthFailed` no reintenta solo (evita bloquear la cuenta de la cámara por intentos repetidos).

### LiveViewLayout

Función pura `grid_for(count, window_w, window_h, aspect) -> (cols, rows, cell_size)` que elige la
cuadrícula que maximiza el área de los recuadros manteniendo proporción 16:9 (FR-010, escenario 3.4).

## Reglas de validación (de los requisitos)

| Regla | Origen |
|---|---|
| Descartar respuestas de descubrimiento cuya IP no sea privada/LAN | FR-002 |
| Deduplicar por `device_id`, incluso si una cámara responde por varias interfaces | FR-003 |
| Validar credenciales con una llamada autenticada real antes de guardar | FR-006 |
| Nunca probar credenciales que no ingresó el usuario | FR-005 |
| Redactar contraseñas en `Debug`/`Display`/logs; quitar credenciales de URLs al registrar | FR-008 |
| Máximo 16 cámaras guardadas (límite de v1) | Spec, Assumptions |

## Persistencia

Ver [`contracts/config-file.md`](./contracts/config-file.md). El almacén se carga al iniciar y se guarda de
forma atómica en cada cambio (agregar, renombrar, actualizar credenciales, eliminar).
