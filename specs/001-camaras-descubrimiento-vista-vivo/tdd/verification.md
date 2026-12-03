---
feature: 001-camaras-descubrimiento-vista-vivo
verdict: FAIL
standard: .specify/extensions/tdd/templates/tdd-test-quality-rubric.md # rubric graded against (no override/preset found)
verified_at: 74f0394 # short SHA audited; tree clean except untracked spike/
behaviors: 160
proven: 0
likely: 130
test_after: 30
no_test: 0
high_smells: 1 # A29 conditional logic / cannot detect FR-005 violation; plus 5 HIGH survivor findings inside DONE behaviors (F2, F3, F5, F6, F7)
criteria_total: 18 # spec.md acceptance scenarios (US1.1-US4.2); EC-1..8 and FR/SC traced separately below
criteria_covered: 18 # each has a test at the declared entry point (domain use case / screen state); 5 only weakly (see Traceability)
mutation_score: 99 # nvr-domain, whole crate, cargo-mutants 24.11.2: 319 caught + 3 timeouts, 0 missed, 35 unviable of 357. nvr-infra: 60.6 (66/109 viable, scope --test-workspace). nvr-app (5 screen/support files): 21 (15/71)
mutants_survived: 0 domain / 43 infra / 56 app # infra and app triaged in "Mutation results"
suite: 171 passed, 0 failed (9 app + 113 domain + 1 infra + 36 acceptance + 12 integration), ~2.4 s wall hot; lint exit 0
---

# TDD Verification: Descubrimiento de camaras y vista en vivo

**Verdict: FAIL.** 30 of 160 behaviors are `TEST_AFTER` (rubric FAIL condition) and mutation testing of the
adapter and screen crates found surviving mutants inside behaviors marked DONE (U96, U98/U99/U108, U116, A11, A27),
plus one HIGH smell in A29. The domain core (`nvr-domain`) is strong: 0 missed of 357 mutants, 0 weakened tests.

Independence: the auditor did not write this code; every test file cited was re-read from the working tree at
`74f0394`. Smell pass done directly (no subagent): all acceptance, integration and app tests read in full; domain unit
tests read for `messages`, `session` and by a scripted scan (no assertion-free tests, none with 8 or more assertions)
for the rest.

## Test-first evidence

Git history cannot corroborate ordering: the feature landed as four phase commits (`a3885c4` alone is 60 files,
12,232 lines, and includes `cycle-log.md` and `test-list.md` themselves), reviewed and committed per phase. Under the
rubric's fail-closed rule nothing can be `PROVEN`; a behavior with a red recorded in the cycle log is `LIKELY`.
The cycle log is the only evidence, and it is self-reported.

| Class | Count | Behaviors |
| --- | --- | --- |
| PROVEN | 0 | none: no per-cycle commits, order within a phase commit is not verifiable |
| LIKELY | 130 | every behavior not listed below. Red command and failure output recorded in the cycle log. U74 is mixed (one of its two tests is test-after, cycle 124) |
| TEST_AFTER | 30 | see table |
| NO_TEST | 0 | every list row has at least one existing test (verified mechanically: 161 listed test names, 0 missing in source) |
| NOT_APPLICABLE | 0 | no characterization baseline (the base commit `3778c8d` had no code) |

`TEST_AFTER` behaviors (each judged per the rubric: no red recorded, or code existed first):

| Behavior | Cycle | Evidence |
| --- | --- | --- |
| U100, U101, U102, U103 | 13, 42-44 | log: "test-after admitted"; written to kill cargo-mutants survivors |
| U110, U111, U112, U113 | 93-96 | same, "test-after admitido" |
| U124 | 141 | log: "test-after"; mutant-killer |
| U115 | 99 | passed first, "validado por cargo-mutants" (no red) |
| U25, U35, U44, U46, U49, U56, U61, U62 | 24, 51, 60, 62, 65, 72, 78, 79 | "paso a la primera", validated with a deliberate mutant only |
| U77, U78, U82, U83, U84, U87, U90 | 147, 114, 118-120, 136, 91 | same pattern (passed first; mutant check) |
| U93, U107 | 84 | log: "test-after respecto del codigo de U92" |
| U96 | 142-143 | adapter written first in a scratch copy (cycle 142), then re-applied with a staged marker red (143): code-first in substance |
| A18, A19 | 144, 146 | outer acceptance tests that passed on first run (inner units already existed); mutant-validated only |

Mutant-killer tests (U100-U103, U110-U113, U124) are legitimate practice, but the rubric classifies them `TEST_AFTER`
and the skill says not to excuse them. This audit's own full-domain mutation run shows all of the domain ones are
now effective (0 missed), so the remaining risk is process, not strength; see F1 and T116.

Tests that existed before the feature: none. `git diff a3885c4..HEAD -- tests crates` shows no assertion removed or
loosened, no `#[ignore]`, no skip, no mutation/coverage threshold or exclusion config (no `mutants.toml` exists).
In-loop edits to not-yet-green tests are documented in the log (cycle 4 `.unwrap()` for a signature change; cycle
110 helper step cap 100 to 1000; cycle 118 U82 data corrected before it ever passed; cycle 107 A14 strengthened
before the code). None weakened. `tasks.md` vs `test-list.md`: all 160 behaviors are DONE; every ticked behavioral
task maps to DONE rows; the 5 unticked tasks (T001, T002, T080-T082) are not behavioral. Discrepancy: `test-list.md`
frontmatter `planned_at`/`updated_at` are still `bc0926e` (stale).

## Findings

| # | Severity | Finding | Evidence |
| --- | --- | --- | --- |
| F1 | HIGH | 30 behaviors are `TEST_AFTER` (table above); 0 are `PROVEN`. Rubric FAIL condition. | `cycle-log.md` cycles 13, 24, 42-44, 51, 60, 62, 65, 72, 78, 79, 84, 91, 93-96, 99, 114, 118-120, 136, 141, 142-144, 146, 147 |
| F2 | HIGH | **A27 does not prove cancellation or thread release.** Mutant `replace <impl Drop for SearchWorker>::drop with ()` survives. The test asserts `probes < 3` immediately after `drop(worker)` with a 150 ms real sleep per probe, so the probe count is still 1-2 whether or not `drop` cancels or joins. Should assert, after drop returns, that the thread has ended (e.g. the transport's probe counter is frozen after a further wait, or a channel closed by thread exit) | `crates/nvr-app/src/screens/search.rs:74` (impl), `:218-231` (test) |
| F3 | HIGH | **A11/U89/U90 pin a boolean, not the hidden password field.** Mutants `delete !` at `credentials.rs:195` (`let hidden = !self.form.is_password_visible()` feeding `TextEdit::password(hidden)`), `:181` and `:207` survive: removing the `!` shows the password in clear by default and no test fails. FR-008 / US2.6. The wiring from flag to widget needs a pure seam (e.g. `fn hide_password(&self) -> bool` used by the UI) that the test asserts | `crates/nvr-app/src/screens/credentials.rs:195,181,207`; tests `:292,304,309` |
| F4 | HIGH | **A29 (FR-005) has conditional logic and cannot detect the violation it names.** It loops over requests and asserts `unauthenticated \|\| body.contains("<wsse:Username>admin</wsse:Username>")`. The entered user is `admin`, so a regression that additionally tries default credentials with user `admin` (the classic guess) passes; it never checks that the digest in each request matches the digest of the password the user typed, nor that no unrelated username appears. Should assert, per authenticated request, `Username == entered user` and `PasswordDigest == password_digest(nonce, created, entered password)` (or use a user other than `admin`) with no `\|\|` | `tests/acceptance/us2_credentials.rs:194-215` |
| F5 | HIGH | **U96 RTSP adapter: SPS/PPS-from-avcC path is unverified (22 survivors).** `avcc_parameter_sets -> None`, `-> Some(vec![])` and every arithmetic mutant on offsets (`+`/`*`/`-`, `&`/`\|`, `+=`) survive, because the fake server's clip already carries SPS+PPS in-band in its first access unit (`rtsp_decode.rs:242`), so the out-of-band parameters are redundant. A real camera that sends SPS/PPS only out-of-band would give no video (US3.1 on real hardware). Needs a fake-server case with no in-band SPS/PPS, and a unit test of `avcc_parameter_sets` with a known avcC | `crates/nvr-infra/src/rtsp.rs:152-166`; `tests/integration/rtsp_decode.rs` |
| F6 | HIGH | **U116 / US1: real interface enumeration is untested.** `local_lan_interfaces -> vec![]` and `UdpDiscoveryTransport::local_interfaces -> vec![]` survive. If either returned empty in production, every search would end "red no disponible" (FR-001 dead) with all tests green. The test-list row for U116 describes `local_interfaces` via `if-addrs` but has no test name; the only test is the pure filter `lan_ipv4_only` | `crates/nvr-infra/src/udp.rs:18,83`; `test-list.md` U116 |
| F7 | HIGH | **U98/U99/U108 (FR-008) logging survivors.** `redact_urls` `\|\|` to `&&` at `logging.rs:14` (authority end detection) survives: only one URL-then-end-of-line shape is tested, so a URL followed by whitespace and later text containing `@` is untested. `RotatingFile::append` `&&` to `\|\|` and `+` to `*` at `:57` survive: the rotation boundary is only tested far from the limit. `FileLogger::log/enabled/init` (`:96,106,110`) survive: nothing proves log lines reach the redacting file writer | `crates/nvr-infra/src/logging.rs:14,57,96,106,110`; tests U98 (`:127`), `log_rotation.rs` |
| F8 | MED | Screen glue is untested and the end-to-end claim is weaker than it reads. `GridScreen`/`Tile` (30 survivors, e.g. `set_zoom` `==` to `!=` at `grid.rs:245`, `Tile::drop` at `:171`, `Tile::start` at `:95`, all layout arithmetic `:219-230`), `SearchScreen` (11), `CredentialsScreen` (15). US3.2/3.4/3.6, US1.3 (cancel button) and US2.x screens are verified only at the domain/state level the test list declares ("estado de pantalla"); the list admits this, the quickstart (T082, unticked) is the only check. `frames.rs` and `notices.rs`: 0 survivors | `grid.rs`, `search.rs`, `credentials.rs` |
| F9 | MED | `DpapiProtector` (the only production `SecretProtector`; FR-007/SC-007 depend on it) is `cfg(windows)` and executed by no automated test. 11 mutants there are unkillable on Linux; they are "unmeasured", not passing. Declared out of scope in the test list, validated only by quickstart scenario 6 (T082, unticked) | `crates/nvr-infra/src/dpapi.rs`; `test-list.md` "Out of scope" |
| F10 | MED | Redundant tests: `password_field_starts_hidden_and_the_show_button_toggles_it` (A11), `the_password_field_starts_hidden` (U89) and `show_makes_the_password_visible_and_toggling_again_hides_it` (U90) pin the same boolean at the same level; one bug fails all three | `credentials.rs:292,304,309` |
| F11 | MED | Re-implemented expectation: the acceptance double `FakeCamera::authorized` validates the digest with production `password_digest`, so a wrong digest function passes every acceptance test (mitigated by U33 known WS-Security vector and U35). A15's oracle `best_cell_area` re-derives the production cell-fit formula (mitigated by the independent 16:9/containment assertions) | `tests/acceptance/doubles.rs:11,314`; `us3_live_view.rs` `best_cell_area` |
| F12 | MED | Real sleeps: 150 ms per probe (A27 test double) and a 1.5 s server stall (U93). Documented as external-boundary uses and the suite is still fast (~2.4 s), but they are why A27's assertion is racy-by-design (F2) | `search.rs:200`; `tests/integration/soap_http.rs:83` |
| F13 | MED | Process notes beyond F1: U125's implementation was written before its test and reverted to a marker to see red (cycle 148); the integration test `skipping_decodes_keeps_the_inter_frame_references...` passed immediately (no red); cycles 83 and 85 wrote 2-3 tests before the first red. None invalidates a result, but they are the order-of-work evidence the history cannot give | `cycle-log.md` 83, 85, 148, 149 |
| F14 | LOW | Traceability bookkeeping: `test-list.md` rows U114, U115, U116, U117, U126 have an empty `test` column (tests exist: `media_calls_go_to_the_media_xaddr_from_get_capabilities`, `without_a_media_xaddr_media_calls_use_the_device_url`, `only_private_ipv4_addresses_are_kept_from_an_interface_list`, `a_media_xaddr_outside_the_lan_is_ignored_in_favor_of_the_device_url`, `at_a_reduced_fps_a_frame_before_the_interval_is_decoded_but_not_converted_or_delivered` and two companions); four more tests are in no row (`the_seventeenth_camera_is_rejected`, `renaming_with_an_invalid_name_is_rejected_and_changes_nothing`, `load_warnings_have_spanish_messages_with_a_suggested_action`, `at_15_fps_every_frame_is_delivered_...`); stale `planned_at`/`updated_at` | `test-list.md:140-143,249` |
| F15 | LOW | Magic/duplicated values: `5 + 12 + 2 + 4` message count in A19; `JARGON`/`ACTION_VERBS` lists duplicated in `messages.rs` tests and `us4_non_technical.rs` and already drifted (4 vs 5 verbs, 7 vs 14 words). 5 mutants are "caught" only by timeout (infinite loop), not by an assertion | `us4_non_technical.rs:134`; `messages.rs:123-124`, `us4_non_technical.rs:73-74` |

Suite properties: deterministic apart from the documented sleeps; isolated (loopback servers on ephemeral ports,
no shared state); fast (171 tests in about 2.4 s hot); failure messages carry context (`{case}`, `{text}`). Tests
assert behavior at public APIs; no private-state or exact-log-string coupling found. Loops over case tables
(messages, layouts) are data-driven with labelled assertions, not conditional logic.

## Mutation results

Tool: cargo-mutants 24.11.2 inside the `dev` image, tree mutated in a scratch copy, repo left clean
(`git status`: only untracked `spike/`). Whole-crate scope per crate, so scores are comparable with the log's
cycle 148-149 runs.

| Scope | Command | Result |
| --- | --- | --- |
| `nvr-domain` (all files) | `cargo mutants -p nvr-domain --output /tmp/...` (profile command) | 357 mutants: 319 caught, 3 timeouts, 0 missed, 35 unviable. 5m41s. Reproduces the log's cycle 149 figure exactly. Constitution V (>= 80 %) met |
| `nvr-infra` (all files) | `cargo mutants -p nvr-infra --test-workspace=true` | 123 mutants: 64 caught, 2 timeouts, 43 missed, 14 unviable. 66/109 viable = 60.6 % |
| `nvr-app` (`frames`, `notices`, `screens/{credentials,grid,search}`) | `cargo mutants -p nvr-app --file ...` | 84 mutants: 15 caught, 56 missed, 13 unviable. 15/71 = 21 % |

The profile and constitution only measure `nvr-domain`; `nvr-infra` and `nvr-app` were outside any recorded mutation run.

Domain timeouts (3): `discovery.rs:103,107` (`percent_decode` index mutants) and `session.rs:143` (`run` `||` to `&&`):
infinite loops, detected by hang; judged caught but weak (LOW, F15).

Survivors, triaged:

| Mutant(s) | Behavior | Survived | Judgment |
| --- | --- | --- | --- |
| `search.rs:74` `Drop::drop -> ()` | A27 | Yes | Real: test does not observe cancel/join (F2) |
| `credentials.rs:181,195,207` `delete !`; `:168` `form_ui -> true/false`; `:88` `has_target` | A11, U89, U90, US2.2 | Yes | `:195` real (F3). The rest are render/flow glue (F8) |
| `rtsp.rs:152` `avcc_parameter_sets -> None/Some(vec![])`; 20 offset/arithmetic mutants `:154-166` | U96 | Yes (22) | Real, not equivalent: out-of-band SPS/PPS path unobserved (F5) |
| `udp.rs:18` `local_lan_interfaces -> vec![]`; `:83` `local_interfaces -> vec![]` | U116, US1 | Yes | Real (F6) |
| `logging.rs:14` `\|\|` to `&&`; `:57` `&&`/`+` | U98, U99 | Yes | Real: redaction/rotation boundaries (F7) |
| `logging.rs:96,106,110` (`init`, `enabled`, `log`) | U108 | Yes | Real-but-glue: logger wiring untested (F7) |
| `dpapi.rs:25,29,34,67` (11) | none in list | Yes | Unmeasurable on Linux: `cfg(windows)` code not compiled (F9) |
| `grid.rs` (30), `search.rs` UI/`take_picked`/`progress`/`outcome`/`set_saved` (10), `credentials.rs` flow methods (14) | U123 only | Yes | UI glue with no harness in egui 0.28; real gap (F8). `Tile::drop`, `GridScreen::set_zoom`, `SearchWorker::progress/outcome` are logic, not pure rendering |
| `http.rs:20` `delete !` (timeout), `rtsp.rs:184` `+= -> *=` (timeout) | A32 / U96 | Timeout | Detected by hang; counted as caught (F15) |

Deliberate hand mutants were not needed: a mutation tool is in the profile and covered every changed file, so the
skill's no-tool fallback does not apply. No mutant was left in the tree.

## Traceability

Entry point declared by the test list: domain use cases and screen state (no UI harness in egui 0.28). "End to end"
means "through that declared entry". Criteria whose real behavior lives in untested screen glue are marked Partial.

| Criterion | Tests | End to end |
| --- | --- | --- |
| US1.1 | A1, U24, U116 | Yes (use case); real interface enumeration unverified (F6) |
| US1.2 | A2, U102, U103 | Yes |
| US1.3 | A3, A4, U29, U30 | Partial: cancel button / progress bar are glue (F8) |
| US1.4 | A5, U26 | Yes |
| US2.1 | A6, U104 | Yes |
| US2.2 | A7, U38, U39, U62 | Yes (message shown by `credentials.rs` glue, F8) |
| US2.3 | A8, U48-U50, U57 | Yes |
| US2.4 | A9, U62 | Yes |
| US2.5 | A10 | Yes |
| US2.6 | A11, U89, U90 | Partial and weak: flag only; widget wiring survives mutation (F3) |
| US3.1 | A12, U64, U75, U96, U97 | Yes (sessions); `GridScreen` and real SPS/PPS path unverified (F5, F8) |
| US3.2 | A13, U65, U118, U123 | Yes (state); tile rendering glue (F8) |
| US3.3 | A14, U67-U71 | Yes |
| US3.4 | A15, U78-U84, U124 | Yes (layout math); rendering glue (F8) |
| US3.5 | A16, U63 | Yes |
| US3.6 | A17, U74 | Partial: session switches stream; `set_zoom` wiring survives (F8) |
| US4.1 | A18, U63 | Yes (`initial_screen`); `App::new` use verified by reading only |
| US4.2 | A19, U85, U109, U123 | Yes |
| EC-1..EC-8 | A20, A21, A22, A23, A24, A25, A26, A27 (+U105, U25, U31/32, U46, U126) | Yes, except EC-8 Partial (F2) |
| FR-005 | A29, A34, U73 | A29 weak (F4) |
| FR-007/008, SC-007 | A8, A28, U48/49, U98, U99, U108 | Partial: DPAPI never executed (F9); log wiring (F7) |
| FR-002, FR-019 | A30, A32, U11-U14, U20-U22, U125 | Yes |

Untested criteria (no test at all): none among the 18 acceptance scenarios, EC-1..8 and FR-001..019 (FR-017 only
manual). Tests tracing to nothing: none (the four unlisted tests in F14 trace to T037/T064 behaviors). Items by design
manual and not audited: SC-001, SC-002 timing on real hardware, SC-003, SC-004, SC-008, FR-017 (quickstart T082).

## What was not audited

- Real-hardware behavior: Windows 7/8/10, DPAPI, real ONVIF cameras, real multicast (loopback unicast only), egui
  rendering, window resize/full screen, and SC-001/003/004/005/008 timings. Quickstart T082 is still unticked.
- `spike/` (untracked, scratch), `Dockerfile`/`compose.yaml`, `rust-toolchain.toml`, `Cargo.lock` contents and the
  `build` service output were not audited; `lint` was run and is clean, `build` was not re-run.
- `nvr-app/src/main.rs` and `app.rs` (wiring, threads per session, `SystemRng`, `config_dir`) were read for context
  only; they have no tests and were outside the mutation scope (F8).
- Domain unit tests of `camera`, `discovery`, `onvif`, `store`, `layout`, `xml` were not read line by line; they were
  scanned mechanically (assertion counts, loops, real-time use) and graded by mutation (0 missed of 357), which is
  stronger evidence for them than reading but is not a smell review.
- Performance/load beyond the fps-degradation logic (U76/U77/U126) and memory/CPU: no criterion, no test.
- Coverage: not available (`coverage: null` in the profile); not substituted.
- Test-first ordering within each phase commit cannot be known; the cycle log is unverified self-report.
