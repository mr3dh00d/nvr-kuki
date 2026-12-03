---
feature: 001-camaras-descubrimiento-vista-vivo
verdict: FAIL
standard: .specify/extensions/tdd/templates/tdd-test-quality-rubric.md # rubric graded against (no override/preset found)
verified_at: 77e9982 # short SHA audited; tree clean except untracked spike/
behaviors: 190 # test-list rows (160 at the previous audit + 30 added by T110-T120)
proven: 0
likely: 130 # original rows with a red in the log, order not verifiable from history
retro_red: 30 # previous TEST_AFTER; retroactive red recorded and independently reproduced (see Test-first evidence)
characterization_mutant_red: 26 # new rows A37, U129-U153: tests of existing code, red = hand-applied mutant (rows labelled plain DONE)
test_after: 3 # A35, A36, U127: rows added in T119, no red recorded anywhere in the cycle log
not_applicable: 1 # U128 (explicit characterization, green by definition)
no_test: 0
high_smells: 1 # N1 udp.rs:129-150 conditional assertion (the previous F4/A29 is resolved)
criteria_total: 18
criteria_covered: 18
mutation_score: nvr-domain 100 (319 caught + 3 timeouts / 322 viable, 0 missed, 357 total); nvr-infra 100 on measurable code (98 caught + 2 timeouts / 100; 11 missed are all cfg(windows) dpapi.rs, unmeasurable on Linux; 100/111 = 90.1 % raw); nvr-app 87.6 (78/89 viable, 11 missed, all egui drawing glue). cargo-mutants 24.11.2
mutants_survived: 0 domain / 11 infra (all dpapi.rs) / 11 app (all draw/ui glue)
suite: 215 passed, 0 failed (33 app + 113 domain + 17 infra + 37 acceptance + 15 integration), ~2.3 s wall hot; lint exit 0
---

# TDD Verification: Descubrimiento de camaras y vista en vivo

**Verdict: FAIL.** All HIGH mutation findings of the previous audit (F2-F7) are closed and verified by a fresh mutation run,
but two blocking conditions remain: one HIGH smell (N1: a conditional assertion that asserts nothing on a host without a
private IPv4 address, `crates/nvr-infra/src/udp.rs:146`) and three behaviors (A35, A36, U127, added by T119) with no red
recorded anywhere, which the rubric classes `TEST_AFTER`. With those two cleared the verdict would be `PASS_WITH_GAPS`
(gaps: no `PROVEN` behavior, 56 behaviors proven only by a retroactive or mutant red, DPAPI never executed, screen drawing
glue unmeasured).

Independence: the auditor did not write this code; every file cited was re-read from the tree at `77e9982`. The smell pass
was done directly (no subagent) over every test file changed in `74f0394..HEAD` plus the previous audit's full reads; the
domain unit tests not touched by the remediation were graded by the whole-crate mutation run (0 missed).

## Previous audit

`74f0394`: verdict **FAIL** (30 `TEST_AFTER`, surviving mutants inside DONE behaviors U96, U98/U99/U108, U116, A11, A27, one
HIGH smell in A29), findings F1-F15, tasks T110-T120. Superseded by this report; git history keeps it.

| Previous finding | Status at `77e9982` | Evidence re-checked |
| --- | --- | --- |
| F1 30 `TEST_AFTER` | Partially resolved: retro red recorded and real, but ordering cannot be proven (see below) | cycles 158-187; 11 reproduced by this audit |
| F2 A27 drop/join | Resolved | `Drop::drop -> ()` no longer in the app MISSED list; test waits on `Disconnected` channel, not a sleep |
| F3 password widget wiring | Resolved | `hide_password()` seam; app run has no `delete !` survivor |
| F4 A29 `||` | Resolved | rewritten with `Username == "papa"` and `PasswordDigest == password_digest(...)`, no `||`; plus independent fixed digest (A37) |
| F5 U96 avcC / SPS-PPS | Resolved | `rtsp.rs`: 0 missed (infra run); in-band-less fake server case present |
| F6 U116 interface enumeration | Resolved for the logic; the real-enumeration test is itself flawed (N1) | `udp.rs`: 0 missed |
| F7 U98/U99/U108 logging | Resolved | `logging.rs`: 0 missed |
| F8 screen glue untested | Mostly resolved: logic extracted and killed; 11 survivors remain, all drawing (F8b) | app run |
| F9 DPAPI never executed | Open by design (T117), see Findings | 11 `dpapi.rs` mutants unmeasured |
| F10 redundant A11/U89/U90 | Resolved: merged, no assertion lost (initial value, both toggle directions, plus labels) | `credentials.rs:306-318` |
| F11 acceptance double re-uses `password_digest` | Resolved by A37 (digest computed with hashlib/openssl, pinned) | `us2_credentials.rs` `the_first_authenticated_request_carries_a_digest_computed_independently` |
| F12 real sleeps | Unchanged, accepted (external-boundary doubles, suite 2.3 s) | |
| F13 process notes | Historical, not actionable | |
| F14 test-list bookkeeping | Resolved for names (all 194 backticked test names exist, 0 missing); `updated_at` still stale (N3) | |
| F15 duplicated JARGON/verbs, magic count | Resolved with a caveat (N4) | `messages.rs:9-26`, `us4_non_technical.rs` |

## Test-first evidence

Git history still cannot corroborate order: the feature is four phase commits plus the remediation commits `66d3b93`
(tests and production changes of T110-T115, T119, T120 together), `8130620` (T118) and `77e9982` (T116, log and list only).
Under fail-closed nothing is `PROVEN`.

| Class | Count | Behaviors |
| --- | --- | --- |
| PROVEN | 0 | no per-cycle commits |
| LIKELY | 130 | original rows with a red recorded before their code (cycles 1-157) |
| LIKELY, retroactive red | 30 | U100-U103, U110-U113, U124, U115, U25, U35, U44, U46, U49, U56, U61, U62, U77, U78, U82, U83, U84, U87, U90, U93, U107, U96, A18, A19 (cycles 158-187) |
| Characterization, mutant red | 26 | A37, U129-U153 (cycles 152-157): production code existed (or was extracted first), the red is a hand-applied mutant |
| NOT_APPLICABLE | 1 | U128 (labelled characterization) |
| TEST_AFTER | 3 | A35 (`the_seventeenth_camera_is_rejected`), A36 (`renaming_with_an_invalid_name_is_rejected_and_changes_nothing`), U127 (`load_warnings_have_spanish_messages_with_a_suggested_action`): rows added by T119, no cycle-log entry, no red anywhere |
| NO_TEST | 0 | all listed test names exist |

**Judgment on the 30 retroactive reds (T116).** The rubric defines `TEST_AFTER` as "no red recorded, or history shows the
source landing before its test". A red is now recorded, and history cannot show order, so the literal criteria move them to
`LIKELY`. This audit does not read that as proof of test-first: the cycle log itself says each test was written after the
code, and nothing can change that. What the entries do prove is that the test fails when the named behavior is broken, which
is the question Q3 asks. I checked this rather than trusting the log: in a scratch copy (host tree untouched) I re-applied,
one at a time with restore between, mutants for 11 of the 30 and ran the named test with the guarded exact filter. All 11
failed for the logged reason and at the logged line: U100 (`camera.rs:226`), U124 (`layout.rs:145`), U78 (`layout.rs:58`),
U87 (`frames.rs:52`), U90 (`credentials.rs:316`), A18 (`us4_non_technical.rs:54`), U103 (`messages.rs:171`), U93
(`soap_http.rs:89`), U107 (`soap_http.rs:77`), U77 (`session.rs:732`), U96 (`rtsp_decode.rs:306`). The other 19 entries were
read: each names an existing test, a minimal, behavior-matching production change and a failure message from the test's own
assertion, with no compile error, and the whole-crate mutation run (0 missed in domain, infra non-DPAPI) corroborates the
domain ones. The unmutated copy ran 215/215 green after each restore. If the project reads the rubric as "any behavior
whose test came after the code fails", this class keeps the verdict at `FAIL` forever; the report records it as the main
judgment call and `LIKELY` is the strictest reading history permits.

**Characterization rows (T110-T115, T118, T120).** The cycle log says openly that these tests "caracterizan codigo
existente" and that the reds are mutants. That is legitimate hardening of known mutation survivors, but `test-list.md`
labels A37 and U129-U153 as `example`/`DONE`, not `characterization`/`DONE (test-after)`, so the list overstates (N2).

**Existing tests (diff `74f0394..HEAD`, `tests/` and `crates/`).** No assertion removed or loosened, no `#[ignore]`/skip,
no `should_panic`, no config exclusion, no `mutants.toml`, no threshold change. Removed lines were each checked:
- `search.rs` `probes < 3` replaced by `Disconnected` channel check plus the same `< 3` (stronger).
- `credentials.rs` three `is_password_visible` tests merged into one that keeps every assertion and adds the labels.
- `us2_credentials.rs` A29 `unauthenticated || ...admin` replaced by per-request username and digest equality, user `papa`
  instead of `admin`, non-empty guard on authenticated requests, password-not-sent assertion kept (stronger).
- `doubles.rs` `authorized` refactored into `wsse_token` with identical logic.
- `messages.rs` / `us4_non_technical.rs`: `ACTION_VERBS`/`JARGON` unified as the union; the domain test now rejects 14
  jargon words (was 7) and also accepts `Elimina` as an action verb (was not accepted there). Net stricter, one inert
  loosening, see N4.
None is a weakened test.

`tasks.md` vs `test-list.md`: T110-T116, T118-T120 ticked and backed by DONE rows; T117 unticked (open); T001, T002,
T080-T082 unticked and non-behavioral. No ticked task lacks DONE evidence; no DONE behavior has an unticked task.

## Findings

| # | Severity | Finding | Evidence |
| --- | --- | --- | --- |
| N1 | HIGH | **Conditional assertion in the real-enumeration test (new, from T114).** The test only asserts `!found.is_empty()` inside `if system.iter().any(private)`, and its only other checks run in `for addr in &found`; on a host with no private IPv4 address (for example a container with `network_mode: none`) it asserts nothing. This is the rubric's "conditional logic in the test" (fixed severity HIGH). Practical impact is low (the injected-enumerator tests carry the logic, and in the dev container eth0 is private, which is why `system_addresses -> vec![]` is killed today), but the guarantee is environmental, not unconditional. Should either assert unconditionally (require a private address and fail with a clear message) or be restricted to the injected form and drop the real-interface test | `crates/nvr-infra/src/udp.rs:129-150` |
| N2 | MED | **Three behaviors with no red anywhere (rubric `TEST_AFTER`), and a mislabelled list.** A35, A36, U127 were promoted to rows by T119 without a cycle-log entry or a mutant red; mutation shows the code they cover is well killed (domain 0 missed), but no failure was ever recorded for those tests. Separately, A37 and U129-U153 (26 rows) are test-after in substance but labelled `example`/plain `DONE` | `test-list.md` rows A35, A36, U127, A37, U129-U153; `cycle-log.md` has no entry for A35/A36/U127 |
| F8b | MED | Residual screen glue, 11 survivors in app: `GridScreen::ui`, `SearchScreen::ui`, `CredentialsScreen::ui/form_ui/show_error/saved_list_ui` replaced by `()`/constants, `Tile::draw -> bool`, `grid.rs:218` label offset `+` to `-`, and `search.rs:187` `can_add(camera) && ui.button("Agregar").clicked()` `&&` to `||` (would remove the Add button: US1.4 wiring). No UI harness exists in egui 0.28; the first group is rendering and acceptable as unmeasured, but `form_ui`'s Cancel-closes-form return value and the Agregar condition are flow logic, not pixels | `crates/nvr-app/src/screens/search.rs:187`, `credentials.rs:177`, `grid.rs:194,218` |
| F9 | MED | `DpapiProtector` (only production `SecretProtector`; FR-007/SC-007) still has no automated execution; 11 mutants unkillable on Linux. Open by design as T117 (Windows only); capped at "mutation unmeasured" | `crates/nvr-infra/src/dpapi.rs`; T117 |
| N3 | LOW | `test-list.md` frontmatter `updated_at: 6e42b8e` ("sin commit aun") is stale: the list changed in `66d3b93`, `8130620`, `77e9982` | `test-list.md:9` |
| N4 | LOW | Test vocabulary lives in production code: `ACTION_VERBS`/`JARGON` are `pub const` in `nvr-domain::messages` (used only by tests). Sharing is the right fix for F15, but the cost is test-only data in the public API of the pure crate; and the domain test's verb list gained `Elimina` (no domain message uses it, so inert today) | `crates/nvr-domain/src/messages.rs:9-26` |
| F12 | LOW | Unchanged: real sleeps (150 ms per probe in A27's double, 1.5 s server stall in U93) at external boundaries | `search.rs:200`, `soap_http.rs:83` |

Suite properties: deterministic apart from the documented sleeps and the environment dependence in N1; isolated (loopback
ephemeral ports, per-process temp dirs, one test installs the global logger and says so); fast (215 tests in about 2.3 s
hot); failure messages carry context. New wait loops (`wait_for_outcome`, `wait_until_idle`, A27's drain loop) are
condition polls with a 5 s deadline and an assertion, not sleeps-then-hope; they contain no asserting conditionals. Magic
values: grid rect literals (`2.0, 2.0, 798.0, 448.0`...) are hand-computed independent oracles, acceptable.

## Mutation results

Tool: cargo-mutants 24.11.2 in the `dev` image (copies the tree itself; repo left clean, `git status` shows only
untracked `spike/`). One cargo command at a time. Whole-crate scope for domain and infra; app limited to the same five
files as the previous audit so numbers are comparable.

| Scope | Command | Result | Previous (`74f0394`) |
| --- | --- | --- | --- |
| `nvr-domain` (all files) | `cargo mutants -p nvr-domain` | 357 mutants: 319 caught, 3 timeouts, 0 missed, 35 unviable (5m40s) | identical |
| `nvr-infra` (all files) | `cargo mutants -p nvr-infra --test-workspace=true` | 127 mutants: 98 caught, 2 timeouts, 11 missed, 16 unviable (8m53s). All 11 missed are `dpapi.rs` | 60.6 % (43 missed) |
| `nvr-app` (`frames`, `notices`, `screens/{credentials,grid,search}`) | `cargo mutants -p nvr-app --file ...` | 104 mutants: 78 caught, 11 missed, 15 unviable (5m14s) = 87.6 % | 21 % (56 missed) |

Constitution V (>= 80 % in `nvr-domain`) met. Timeouts (5): `discovery.rs:103,107` and `session.rs:143` (domain), `rtsp.rs:184`
and `http.rs:20` (infra): infinite loops or hangs, judged caught but weak (carried from F15).

Survivors triaged:

| Mutant(s) | Behavior | Judgment |
| --- | --- | --- |
| `dpapi.rs:25,29,34,67` (11) | none automated | Unmeasurable on Linux (`cfg(windows)` body never exercised): F9 / T117 |
| `credentials.rs:157,177 (x3),227,259` ui/form_ui/show_error/saved_list_ui | US2.x screen | Drawing glue; `form_ui -> bool` carries the Cancel flow (F8b) |
| `grid.rs:194 (x2),218,252` `Tile::draw`, `GridScreen::ui` | US3.x | Drawing glue; `:218` is a cosmetic label offset (equivalent for behavior) |
| `search.rs:164,187` `SearchScreen::ui`, `&&` to `||` | US1.4 | Rendering, except `:187` which removes the Add button (F8b) |

No survivor sits inside a behavior's logic: every previous HIGH survivor (A27 `Drop`, password `!` x3, 22 avcC, `udp.rs:18,83`,
`logging.rs:14,57,96,106,110`, grid `set_zoom`/`Tile::drop`/layout arithmetic) is now caught. Deliberate mutants: not
needed for coverage (tool covers all changed files); the 11 reproductions above were done for the retro-red check only,
in a scratch copy, each restored and the suite re-run green.

## Traceability

Unchanged from the previous audit except as noted (entry point is the domain use case or screen state; no UI harness).

| Criterion | Tests | End to end |
| --- | --- | --- |
| US1.1 | A1, U24, U116 | Yes (use case); real enumeration covered by injected tests, real-interface test flawed (N1) |
| US1.2 | A2, U102, U103 | Yes |
| US1.3 | A3, A4, U29, U30, U150, U151 | Yes (state); cancel button rendering unmeasured |
| US1.4 | A5, U26, U152 | Yes (state); Add button condition in glue (F8b) |
| US2.1-2.5 | A6-A10, U38, U39, U48-U50, U57, U62, U104, U153 | Yes |
| US2.6 | A11, U89/U90 (merged), `hide_password` | Yes: the widget argument is now the asserted value |
| US3.1 | A12, U64, U75, U96, U97, U136 | Yes (sessions, incl. out-of-band SPS/PPS) |
| US3.2-3.6 | A13-A17, U65-U71, U74, U78-U84, U118, U123, U124, U144-U149 | Yes (state and layout math); drawing unmeasured |
| US4.1, US4.2 | A18, A19, U63, U85, U109, U123 | Yes |
| EC-1..EC-8 | A20-A27 (+U105, U25, U31/32, U46, U126) | Yes (EC-8 now observed: A27 asserts the thread ended) |
| FR-005 | A29 (rewritten), A34, A37, U73 | Yes |
| FR-007/008, SC-007 | A8, A28, U48/49, U98, U99, U108, U137-U143 | Partial: DPAPI never executed (F9) |
| FR-002, FR-019 | A30, A32, U11-U14, U20-U22, U125 | Yes |

Untested criteria: none among the 18 acceptance scenarios, EC-1..8 and FR-001..019 (FR-017 manual). All 194 test names
in `test-list.md` exist and run. Tests tracing to nothing: none. Manual by design: SC-001, SC-002 timing on real hardware,
SC-003, SC-004, SC-008, FR-017 (quickstart T082).

## What was not audited

- Real-hardware behavior: Windows 7/8/10, DPAPI, real ONVIF cameras, real multicast (loopback only), egui rendering,
  window resize, SC-001/003/004/005/008 timings. Quickstart T082 still unticked; T117 open.
- `spike/` (untracked scratch), `Dockerfile`/`compose.yaml`, `rust-toolchain.toml`, `Cargo.lock`, and the `build` service
  (`lint` was run: clean; `build` was not).
- `nvr-app/src/main.rs` and `app.rs` (wiring, threads, `SystemRng`, `config_dir`): read for context only, no tests, outside
  the mutation scope.
- Domain unit tests not touched by the remediation (`camera`, `discovery`, `onvif`, `store`, `layout`, `xml`, `session`
  bodies) were not re-read line by line; graded by whole-crate mutation (0 missed of 357).
- 19 of the 30 retroactive reds were read, not re-executed (11 were re-executed). Test-first ordering within a phase commit
  is unknowable; the cycle log remains self-reported.
- Performance/load beyond the fps-degradation logic; coverage (`coverage: null` in the profile, not substituted).

## Anexo (líder, 2026-12-03): cierre de T121–T125

Comprobación del líder, no una nueva auditoría independiente:

- T121 (N1): el test de enumeración real ya no tiene condicional; compara contra `if_addrs` y falla con el mutante
  `system_addresses -> vec![]`.
- T122: A35, A36 y U127 tienen rojo retroactivo registrado (ciclos 188–194) y quedan `DONE (test-after)`.
- T123–T125 cerrados. Suite 217/217, lint limpio, build release OK, `nvr-domain` 0 mutantes escapados.

Con los dos bloqueantes cerrados, el veredicto que corresponde según los criterios de esta auditoría es
**PASS_WITH_GAPS**. El hueco que impide PASS es T117 (DPAPI solo se ejecuta en Windows), junto con la validación
manual en Windows de T001 y T082.
