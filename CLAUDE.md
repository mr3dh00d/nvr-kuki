# nvr-kuki

NVR local y liviano para las cámaras IP de la familia. App de escritorio nativa en Rust con egui (sin navegador), compatible con Windows 7/8/10. Los principios están en `.specify/memory/constitution.md`; el stack está en `specs/001-camaras-descubrimiento-vista-vivo/plan.md` (Rust 1.77.2 fijado por Windows 7, workspace `nvr-domain` / `nvr-infra` / `nvr-app`). La feature 002 agrega H.265: libde265 1.0.19 vendorizada en `third_party/` (LGPL-3.0) y compilada por `crates/libde265-sys`; plan en `specs/002-soporte-h265/plan.md`.

## Flujo de trabajo: SDD + TDD

Spec Kit define **qué** construir; TDD define **cómo** se implementa.

1. `/speckit-constitution`: principios del proyecto (una vez; luego solo se ajusta)
2. `/speckit-specify`: spec de la feature (qué y por qué, sin tecnología)
3. `/speckit-clarify`: opcional, resolver ambigüedades antes de planificar
4. `/speckit-plan`: plan técnico (aquí se decide el stack)
5. `/speckit-tasks`: lista de tareas → dispara `/speckit-tdd-plan` (lista de tests desde los criterios de aceptación)
6. `/speckit-implement`: ejecuta antes, de forma obligatoria, `/speckit-tdd-run` (ciclo rojo-verde-refactor)
7. `/speckit-tdd-verify`: auditoría de disciplina TDD y fuerza de los tests

`/speckit-tdd-setup` se ejecuta **una vez**, cuando ya exista el entorno Docker y un runner de tests, para registrar los comandos verificados en `.specify/memory/tdd-profile.md`.

## Reglas de TDD (no negociables)

- Nunca escribir código de producción sin un test que falle y que lo justifique.
- Un test a la vez: **rojo**, con la falla vista y por la razón correcta; **verde**, con el cambio mínimo; **refactor**, solo con todo en verde.
- No modificar ni borrar un test para que pase. Si el test está mal, se corrige el test explícitamente y se explica por qué.
- No mockear la lógica que se está probando. Los mocks son solo para límites externos (red, reloj, aleatoriedad, email).
- Nunca hacer commit en rojo.

## Docker

- Todo el código de la app se ejecuta y se testea **dentro de Docker**. No se instalan runtimes del lenguaje en el host.
- El plan (`/speckit-plan`) debe incluir un `Dockerfile` y un `compose.yaml` con el código montado como volumen, para que los tests vean los cambios sin rebuild.
- Los tests se ejecutan con `docker compose run --rm <servicio> <comando de test>`, y ese es el comando que debe quedar en `tdd-profile.md`.
- Las herramientas de desarrollo del host (uv/`specify`, Claude Code) quedan fuera de Docker.

## Git

- Trabajar en ramas de feature (Spec Kit las crea con `/speckit-specify`). No hacer push ni merge sin que lo pida el usuario.
