<p align="center">
  <img src="assets/logo/kuki-mascota.svg" alt="Kuki, el yorkshire terrier de la familia" width="180">
</p>

<h1 align="center">kuki</h1>

<p align="center">
  Un NVR liviano para ver las cámaras IP de la casa, sin nube y sin complicaciones.<br>
  <sub>A lightweight, local NVR for your home IP cameras. Native Windows desktop app, no cloud, MIT licensed.</sub>
</p>

---

**kuki** es una aplicación de escritorio para Windows que encuentra las cámaras IP de tu red local y las muestra
todas en vivo en una cuadrícula. Está pensada para personas sin conocimientos técnicos: se abre, busca las cámaras,
pide usuario y contraseña una vez, y desde ahí va directo a la vista en vivo.

Se llama así por Kuki, el yorkshire terrier de la familia: el guardián de la casa ahora también vigila por las
cámaras.

## Qué hace

- **Busca las cámaras de la red local** con ONVIF (WS-Discovery), sin duplicados y con opción de cancelar.
- **Agrega cámaras por IP** cuando la búsqueda no las encuentra, incluidas cámaras sin ONVIF que sí entregan
  video RTSP (por ejemplo, Yoosee).
- **Guarda las contraseñas cifradas** con la protección de datos de Windows (DPAPI). Nunca quedan en texto plano,
  ni en la configuración ni en los registros.
- **Muestra todas las cámaras en vivo** en una cuadrícula (H.264 o H.265 por RTSP). Si una cámara se desconecta, marca
  "Sin señal", las demás siguen funcionando y se reconecta sola.
- **Todo en español claro** y todo local: no hay cuentas, servidores ni nube de por medio.

## Requisitos

- Windows 7 SP1, 8 o 10 (64 bits).
- Cámaras IP en la misma red que el computador (ONVIF o RTSP con H.264 o H.265).

Es un solo `.exe` y no necesita instalación. La configuración queda en `%APPDATA%\nvr-kuki`.

## Compilar

Todo se compila y se prueba dentro de Docker; no hace falta instalar Rust en el equipo.

```sh
docker compose run --rm build      # genera dist/nvr-kuki.exe (x86_64-pc-windows-gnu, Rust 1.77.2)
```

## Desarrollo

```sh
docker compose run --rm dev cargo test --locked --workspace   # tests unitarios, de aceptación e integración
docker compose run --rm lint                                  # rustfmt + clippy con warnings como errores
docker compose run --rm dev cargo mutants -p nvr-domain       # mutation testing del dominio
```

El proyecto usa desarrollo guiado por especificaciones ([Spec Kit](https://github.com/github/spec-kit)) y TDD
estricto. La especificación, el plan y las tareas están en [`specs/`](specs/001-camaras-descubrimiento-vista-vivo/).

| Crate | Qué contiene |
|---|---|
| `crates/nvr-domain` | Lógica pura: descubrimiento, credenciales, sesiones de video. Sin red ni disco. |
| `crates/nvr-infra` | Adaptadores: UDP, HTTP/SOAP (ONVIF), RTSP, H.264 (openh264), H.265 (libde265), disco, DPAPI. |
| `crates/nvr-app` | La interfaz (egui) y el armado de la aplicación. |
| `tests` | Tests de aceptación e integración contra cámaras falsas en loopback. |

## Estado

Las funciones principales están implementadas y probadas de forma automática. Falta validarlas en Windows 7, 8 y
10 con cámaras reales y medir el consumo con 8 cámaras.

## El logo

La mascota es Kuki dibujada en SVG. Las fuentes están en [`assets/logo/`](assets/logo/): `build.py` genera los SVG
y `build_icons.py` genera el ícono de Windows (`assets/icon/kuki.ico`) y el de la ventana. Ambos usan el mismo
licenciamiento que el código.

## Licencias de terceros

- **libde265** (decodificador H.265), versión 1.0.19, copyright struktur AG: licencia **GNU LGPL-3.0**. Su código
  fuente sin modificar está en [`third_party/libde265/`](third_party/libde265/) (con su `COPYING`) y se enlaza de
  forma estática desde `crates/libde265-sys`. Quien reciba el ejecutable puede reconstruirlo con otra versión de
  libde265 sustituyendo ese directorio y recompilando. Fuente original: <https://github.com/strukturag/libde265>.

## Licencia

[MIT](LICENSE): úsalo, modifícalo y compártelo libremente.
