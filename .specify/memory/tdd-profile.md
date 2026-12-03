---
detected_at: bc0926e # el workspace de T002–T008 aún no está commiteado
ecosystems: [rust]
default: rust
stacks:
  rust:
    cwd: . # raíz del workspace; todo corre dentro de Docker (servicio dev)
    runner: cargo test (Rust 1.77.2)
    single: >-
      docker compose run --rm -T dev bash -c 'out=$(cargo test --locked --workspace -- --exact "{name}" 2>&1); rc=$?;
      echo "$out" | grep -q "^test {name} \.\.\. " || { echo "TDD: ningun test coincide con {name}"; exit 3; };
      echo "$out"; exit $rc'
    file: null # cargo no ejecuta "un archivo"; ver notas
    suite: docker compose run --rm dev cargo test --locked --workspace
    watch: null
    coverage: null
    mutation: docker compose run --rm dev cargo mutants -p nvr-domain --file {files} --output /tmp
    acceptance: docker compose run --rm dev cargo test --locked -p nvr-tests --test acceptance
    property: null
    approval: null
    contract: null
    lint: docker compose run --rm lint
    test_glob: "crates/*/src/**/*.rs (#[cfg(test)] mod tests), tests/acceptance/*.rs, tests/integration/*.rs"
    exemplar: # aún no existe ningún test; ver notas
      unit: null
      acceptance: null
      integration: null
    helpers: []
verified: [suite, mutation]
suite_baseline: green # 0 tests, 9 targets en verde
suite_seconds: 1 # en caliente; la primera compilación en frío tarda minutos
---

# TDD Stack Profile

## Conventions to match

- Un solo ecosistema: workspace Rust con `crates/nvr-domain` (puro), `crates/nvr-infra`, `crates/nvr-app` y el
  crate de pruebas `tests/` (`nvr-tests`).
- **Tests unitarios**: módulo `#[cfg(test)] mod tests` al final del mismo archivo de `crates/nvr-domain/src/`.
  Su `{name}` es la ruta completa dentro del crate, p. ej. `camera::tests::password_debug_is_redacted`.
- **Tests de aceptación**: `tests/acceptance/<historia>.rs`, declarados como `mod` en `tests/acceptance/main.rs`
  (un solo binario de test). `{name}` es, p. ej., `us1_discovery::three_cameras_listed_once`.
- **Tests de integración**: `tests/integration/<adaptador>.rs`, declarados en `tests/integration/main.rs`, contra
  servidores falsos en loopback.
- Aserciones con `assert!`/`assert_eq!`/`matches!` de std; no hay librería de mocks. Los dobles son structs a
  mano que implementan los traits de `crates/nvr-domain/src/ports.rs`, y solo para los límites externos (red,
  reloj, aleatoriedad, sistema de archivos, protección de secretos). Irán en `tests/acceptance/doubles.rs` (T015).
- Reloj y aleatoriedad siempre inyectados (`Clock`, `Rng`): ningún test duerme ni depende de la hora real.
- Fixtures de protocolo en `tests/fixtures/onvif/*.xml` y video en `tests/fixtures/video/`.
- Nombres de tests en inglés snake_case o español sin tildes, consistentes dentro de cada archivo.

## Notes and constraints

- **Comando de un solo test**: `cargo test` con un filtro que no coincide con nada **termina en 0 sin correr
  nada** (verificado). Por eso `single` envuelve la llamada y sale con código 3 si la salida no contiene la línea
  `test {name} ... `. El caso negativo está verificado (salida 3); el positivo **no** se pudo verificar porque el
  repositorio aún no tiene ningún test. Por eso `single` no está en `verified`. Tras el primer ciclo de
  `/speckit-tdd-run`, ejecutar `/speckit-tdd-setup refresh` para verificarlo y registrar los ejemplares.
- **`file: null`**: cargo ejecuta targets, no archivos. Equivalentes: `cargo test -p nvr-domain --lib` (unitarios
  del dominio), `cargo test -p nvr-tests --test acceptance`, `cargo test -p nvr-tests --test integration`.
- **Mutación**: `cargo-mutants` 24.11.2 está en la imagen. Corrido sobre `crates/nvr-domain/src/lib.rs` (vacío):
  termina en menos de 1 s con "0 mutants". Para varios archivos se repite `--file` o se usa un glob
  (`--file 'crates/nvr-domain/src/*.rs'`). `--output /tmp` evita dejar `mutants.out/` en el repo. Objetivo de la
  constitución: ≥ 80 % en `nvr-domain`. El tiempo real con código se medirá en el primer uso.
- **Cobertura: ausente** (`cargo-llvm-cov`/`tarpaulin` no instalados). La constitución no exige porcentaje de
  cobertura; la auditoría usa trazabilidad criterio → test y mutación.
- **Property-based: ausente**. El default del ecosistema es `proptest`; agregarlo es decisión aparte (y debe tener
  MSRV ≤ 1.77). Mientras tanto, las invariantes se prueban con ejemplos en ambos lados de cada borde.
- **Sin CI**: no hay `.github/` ni otra configuración; el comando de suite de arriba es el de referencia.
- El suite completo tarda ~1 s en caliente, así que correrlo en cada ciclo es viable. La primera compilación en
  frío (volumen `cargo-target` vacío) tarda varios minutos por `openh264`.
- El adaptador DPAPI (`cfg(windows)`) no se ejecuta en Docker/Linux: se valida con el quickstart en Windows.
- Los contenedores corren como `${UID:-1000}:${GID:-1000}`; si el UID del host no es 1000, exportar `UID`/`GID`.
