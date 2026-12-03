# Cycle Log: Soporte de cámaras con video H.265

Append only. Newest last. Every entry's `red` block is the evidence that the test
existed and failed before the implementation.

## Baseline

- suite: `docker compose run --rm dev cargo test --locked --workspace` -> 260 passed, 0 failed (40 app, 140 dominio, 17 infra, 19 integración, 44 aceptación)
- commit: `101cf9d`
- recorded: cycle 0, before any change
