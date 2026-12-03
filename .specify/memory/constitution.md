# Constitución de nvr-kuki

## Core Principles

### I. Liviano y local (NO NEGOCIABLE)

- La app MUST ser de escritorio y nativa, distribuida como un solo ejecutable.
- La app MUST NOT depender de un navegador, WebView ni runtime pesado (Electron, JVM, .NET
  no incluido en Windows 7, etc.).
- La app MUST funcionar sin internet. No hay servicios en la nube, cuentas ni telemetría.
- El consumo de CPU y RAM MUST mantenerse bajo; cualquier dependencia nueva MUST
  justificarse en la spec o el plan de la feature que la introduce.

**Razón**: se usará en un PC modesto y antiguo de una casa. Si la app es pesada o necesita
internet, el equipo no la podrá correr y el NVR dejará de servir.

### II. Compatibilidad con Windows 7/8/10 (NO NEGOCIABLE)

- La app MUST ejecutarse en Windows 7 SP1, 8, 8.1 y 10 (x86_64).
- Ninguna dependencia MUST exigir APIs de Windows 10 o superior sin una alternativa
  funcional en versiones antiguas.
- La UI MUST ser nativa con egui, con backend OpenGL y alternativa de render por software
  cuando no haya aceleración. No se usa rust-ui.com, Leptos, Tauri ni tecnología web.
- Rust oficial dejó de soportar Windows 7 tras la versión 1.77. El toolchain o target
  concreto (p. ej. `x86_64-win7-windows-msvc` o un toolchain fijado) MUST decidirse y
  fijarse en `/speckit-plan` y MUST verificarse en CI/Docker.

**Razón**: el objetivo es que el equipo existente de la familia no tenga que reemplazarse.

### III. Credenciales y red protegidas

- Las contraseñas de las cámaras las ingresa el usuario. MUST guardarse cifradas en reposo
  (DPAPI o equivalente disponible en Windows 7) y MUST NOT aparecer en logs, mensajes de
  error, URLs registradas ni archivos en claro.
- El descubrimiento (ONVIF WS-Discovery) MUST limitarse a la red local. MUST NOT escanear
  fuera de la LAN.
- La app MUST NOT probar credenciales por defecto ni hacer fuerza bruta: solo usa las que
  el usuario ingresa.
- Los datos que la app recolecta o persiste MUST ser los mínimos imprescindibles.

**Razón**: las cámaras muestran el interior de una casa; filtrar una contraseña o atacar
dispositivos ajenos tiene un costo de privacidad y legal desproporcionado.

### IV. Video sin transcodificar

- El stream (RTSP/ONVIF) MUST consumirse con el mínimo procesamiento posible; la app MUST NOT
  recodificar video salvo que una feature lo justifique explícitamente en su spec.
- ffmpeg MAY usarse como componente opcional y MUST NOT ser requisito para el
  funcionamiento básico.
- Alcance de v1: descubrir cámaras ONVIF, pedir credenciales y mostrar vista en vivo en
  cuadrícula. Grabación y reproducción quedan fuera de v1 y MUST pasar por su propia spec.

**Razón**: transcodificar consume la CPU que un equipo antiguo no tiene.

### V. Test-First / TDD (NO NEGOCIABLE)

- Nunca se escribe código de producción sin un test que falle y que lo justifique.
- Un test a la vez: **rojo** (falla vista y por la razón correcta), **verde** (cambio
  mínimo), **refactor** (solo con todo en verde).
- La falla observada en rojo se registra en `specs/<feature>/tdd/cycle-log.md`.
- En `tasks.md` cada test va antes de su implementación, y la implementación no empieza
  hasta ver el test en rojo.
- Un test MUST NOT modificarse ni borrarse para que pase. Si el test está mal, se corrige
  explícitamente y se explica por qué. Cuando test y código no coinciden, `spec.md` decide.
- Cada criterio de aceptación de `spec.md` tiene al menos un test de aceptación que ejercita
  el punto de entrada real.
- No se mockea la lógica bajo prueba. Los mocks se usan solo en límites externos: red,
  cámaras, reloj y sistema de archivos.
- La lógica de dominio (descubrimiento, parseo ONVIF, gestión de credenciales) MUST ser
  código puro, sin dependencia de egui ni de la red.
- La lógica de dominio MUST alcanzar un mutation score ≥ 80 % con `cargo-mutants`. No se
  exige porcentaje de cobertura global; la disciplina se audita con `/speckit-tdd-verify`.
- Nunca se hace commit en rojo.

**Razón**: no se puede probar a mano contra cámaras reales en cada cambio; los tests son la
única red de seguridad para una app que luego correrá desatendida.

### VI. Docker para build y tests

- El código MUST compilarse y testearse dentro de Docker, incluida la compilación cruzada a
  Windows. El plan MUST incluir `Dockerfile` y `compose.yaml` con el código montado como
  volumen.
- Los tests se ejecutan con `docker compose run --rm <servicio> <comando>`, y ese comando
  queda registrado en `.specify/memory/tdd-profile.md`.
- Las herramientas del host (uv/`specify`, Claude Code) quedan fuera de Docker.

**Razón**: el entorno reproducible evita instalar toolchains de Rust y de cruce en el host
y permite fijar el toolchain compatible con Windows 7.

## Restricciones técnicas

- Lenguaje: Rust. UI: egui. El resto del stack se decide en `/speckit-plan`.
- Plataforma objetivo: Windows 7 SP1+ (x86_64). El desarrollo y los tests corren en Linux
  dentro de Docker.
- Cada feature MUST declarar en su spec o plan el impacto en tamaño del ejecutable, consumo
  de CPU/RAM y compatibilidad con Windows 7.

## Flujo de desarrollo

- Spec Kit define **qué**; TDD define **cómo**: constitution → specify → (clarify) → plan →
  tasks → implement → `/speckit-tdd-verify`.
- Se trabaja en ramas de feature creadas por `/speckit-specify`. No se hace push ni merge
  sin que lo pida el usuario.
- Los commits siguen Conventional Commits.

## Governance

- Esta constitución prevalece sobre cualquier otra práctica del proyecto.
- Las enmiendas se documentan en un commit propio, con versión semver: MAJOR por
  eliminación o redefinición incompatible de principios, MINOR por principio o sección
  nueva, PATCH por aclaraciones.
- Cada plan y cada revisión MUST verificar el cumplimiento de estos principios; toda
  excepción MUST justificarse por escrito en el plan de la feature.
- La guía operativa diaria está en `CLAUDE.md`.

**Version**: 1.0.0 | **Ratified**: 2026-12-02 | **Last Amended**: 2026-12-02
