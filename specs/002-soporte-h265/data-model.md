# Data Model: Soporte de cámaras con video H.265

Cambios sobre el modelo de v1 (`specs/001-camaras-descubrimiento-vista-vivo/data-model.md`).

## Codec

| Valor | Persistido (`codec` en `cameras.json`) | Significado |
|---|---|---|
| `H264` | `"h264"` | igual que v1 |
| `H265` | `"h265"` | **nuevo** |
| `Unsupported(nombre)` | el nombre en minúsculas | se rechaza (FR-007) |

Lectura: `"h264"` → `H264`, `"h265"` → `H265`, cualquier otro → `Unsupported`. Un archivo de v1 se lee igual (FR-008).

## StreamSelection

- `grid_uri`, `full_uri`: sin cambios.
- `codec`: códec del stream de **cuadrícula** al agregar la cámara. Es informativo: la sesión decide el decodificador
  por el códec que anuncia el stream al abrirse (contracts/video-ports.md). Solo `Unsupported` impide abrir.

## Selección de perfiles ONVIF (FR-001, FR-003)

- Candidatos: perfiles con códec `H264` o `H265`.
- `full` = candidato de mayor resolución (ancho × alto); a igual resolución, `H264`.
- `grid` = candidato de menor resolución; a igual resolución, `H264`.
- Sin candidatos → `NoCompatibleStream`.

## Sesión de cámara

Sin estados nuevos. `Unsupported` sigue siendo terminal; un `DecodeError` repetido se trata como en v1 (datos
dañados → reconexión con backoff). Abrir una pista H.265 crea un decodificador H.265 nuevo; reabrir tras reconexión
crea otro (sin estado arrastrado).
