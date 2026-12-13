# EVAL-03: HASM 3D Visualizer & Graph Rendering Test Specification

This document defines the comprehensive test matrix, acceptance criteria, and traceability mapping for validating state guard interceptions, 3D Git-like timeline layout calculations across multiple time-scale modes, background worker progress streaming via Watchdog protection, pointer raycasting tooltips, and entity detail navigation (`SEQ-03` / `REQ-03`).

Tests are structured across three distinct test levels: **Desktop App Level (E2E / System Integration)**, **React Level (Frontend Three.js Canvas & Progress State)**, and **Tauri Level (Rust Domain Engine & Worker Thread Layout)**.

Automated React and IPC coverage for this specification runs through `npm run test:eval-03`; Rust layout unit coverage runs through `cargo test --lib visualizer_commands` from `src-tauri`, and registered Tauri invoke coverage runs through `cargo test --test eval03_visualizer_ipc`. The browser geometry smoke test is skipped by default and runs only when `HASM_RUN_VISUALIZER_GEOMETRY=1` is set.

## Automated Test Inventory

### Local search and effect area

| Test ID | Trace Requirement ID | Test Type | Test name / evidence |
| --- | --- | --- | --- |
| `TC-03-SEARCH-001` | `REQ-03-RULE-025`, `REQ-03-RULE-026` | Positive (GUI / IPC) | `test/eval-03-ipc.test.js`: submit through the real API wrapper, show effect graph, restore full graph and open typed detail with full model. |
| `TC-03-SEARCH-002` | `REQ-03-RULE-025` | Negative (GUI) | `test/eval-03-ipc.test.js`: empty query, rejected search and incomplete-search warnings remain visible. |
| `TC-03-SEARCH-003` | `REQ-03-RULE-025` | Negative (Abandoned Request) | `test/eval-03-ipc.test.js`: an old result cannot replace a newer search after query editing. |
| `TC-03-SEARCH-004` | `REQ-03-RULE-025` | Negative (Timeout) | `test/eval-03-ipc.test.js`: no timeout at 29,999ms, explicit failure at 30,000ms, and search can be retried. |
| `TC-03-SEARCH-GRAPH-001` | `REQ-03-RULE-027` | Positive (2D Graph) | `test/visualizer-search.test.jsx`: matches do not change the graph; selection strengthens emphasis; result scope and previous scope restore. |
| `TC-03-SEARCH-GRAPH-002` | `REQ-03-RULE-027` | Positive (Tables and XY) | `test/visualizer-search.test.jsx`: independent 2D table toggles and XY match and selection emphasis. |
| `TC-03-SEARCH-GRAPH-003` | `REQ-03-RULE-027` | Negative (Scope) | `test/visualizer-search.test.jsx`: absent IDs and unrelated LINKs are excluded without mutating the model. |
| `TC-03-SEARCH-GRAPH-004` | `REQ-03-RULE-027` | Positive (3D Graph) | `test/visualizer-camera.test.jsx`: 3D matches and selected matches receive distinct emphasis and reset correctly. |
| `TC-03-SEARCH-GRAPH-005` | `REQ-03-RULE-027` | Positive (GUI / IPC) | `test/eval-03-ipc.test.js`: result scoping reaches the registered layout API wrapper and search receives the full model. |
| `TC-03-SEARCH-GRAPH-006` | `REQ-03-RULE-027` | Negative (Provider) | `test/visualizer-search.test.jsx`: malformed provider responses show an explicit error. |
| `TC-03-SEARCH-GRAPH-007` | `REQ-03-RULE-027` | Positive (2D LINK) | `test/visualizer-search.test.jsx`: LINK matches and selection use distinct emphasis and reset correctly. |
| `TC-03-EFFECT-001` | `REQ-03-RULE-026` | Positive (Model) | `test/eval-03-ipc.test.js`: descendants, FACTs, incident LINK endpoints, ancestor context and source immutability. |
| `TC-03-EFFECT-002` | `REQ-03-RULE-026` | Negative (Model) | `test/eval-03-ipc.test.js`: cyclic ancestry terminates, unrelated/transitively linked entities stay excluded and missing selection rejects. |
| `TC-03-EFFECT-003` | `REQ-03-RULE-026` | Negative (Reload) | `test/eval-03-ipc.test.js`: an unavailable saved selection reports an alert and restores the full graph rather than crashing. |
| `TC-03-SEARCH-NATIVE-001` | `REQ-03-RULE-025` | Positive (Registered Native IPC) | `entity_search_through_registered_invokes` in `src-tauri/tests/model_initialization_ipc.rs`: all entity types, Markdown aliases, nested filename and UTF-8 asset contents. |
| `TC-03-SEARCH-NATIVE-002` | `REQ-03-RULE-025` | Negative (Registered Native IPC) | `entity_search_rejects_and_reports_incomplete_reads` in `src-tauri/tests/model_initialization_ipc.rs`: empty query, missing files, oversized text, binary exclusion, and outside-workspace Markdown. |

Run `npm run test:eval-03` and, from `src-tauri`,
`cargo test --test model_initialization_ipc entity_search`.

The result-scope anchor selection is currently heuristic. These tests do not
establish that every resulting scope is globally minimal, as required by
`REQ-03-RULE-027`.

### Entity type marks

| Test ID | Trace Requirement ID | Test Type | Test name / evidence |
| --- | --- | --- | --- |
| `TC-03-ICON-001` | `REQ-03-RULE-023` | Positive (Visualizer) | `test/visualizer-view.test.jsx`: all four accessible marks replace bracketed labels in 3D hover and the standalone inspector. |
| `TC-03-ICON-002` | `REQ-03-RULE-023` | Negative (Unknown Type) | `test/visualizer-view.test.jsx`: unknown types remain visible text rather than a misleading icon. |
| `TC-08-ICON-001` | `REQ-03-RULE-023` | Positive (Host) | `test/seq08.test.jsx`: creation controls use icon-only type labels and retain accessible names and switching. |
| `TC-03-ICON-003` | `REQ-03-RULE-023` | Positive (Independent Host Build) | `test/entity-icons.test.js`: a temporary host containing only the visualizer, its nested logo assets and sibling dependencies builds the real component and all four icons. |
| `TC-03-ICON-004` | `REQ-03-RULE-023` | Positive (Independent Graph) | `test/visualizer-view.test.jsx`: the standalone sample renders an interactive 2D graph using the JavaScript layout without Tauri. |
| `TC-03-ICON-005` | `REQ-03-RULE-023` | Positive and Negative (3D Badge) | `test/visualizer-view.test.jsx`: a FACT tooltip shows the decorative EXPERIENCE mark for its matching line, and no badge when no EXPERIENCE matches. |
| `TC-03-ICON-006` | `REQ-03-RULE-024` | Positive (Icon-first chrome) | `test/seq03.test.jsx`: the Create New Entity toolbar control is icon-only but retains its accessible name; FACT and legend labels retain accessible names and entity marks. |
| `TC-03-ICON-007` | `REQ-03-RULE-024` | Negative (Meaningful text retained) | `test/seq03.test.jsx`: scope summaries and interaction instructions remain visible when icons alone would be ambiguous. |

### Interval FACT endpoints

| Test ID | Trace Requirement ID | Test Type | Test name / evidence |
| --- | --- | --- | --- |
| `TC-03-INTERVAL-001` | `REQ-03-RULE-022` | Positive (IPC Host / SVG) | `test/fact-interval.test.jsx`: all three time modes through the real visualizer host/API wrapper, distinct start/end Y coordinates, direct and ancestor markers, alpha 0.22 spans, two distinct LINK paths and endpoint-to-ticket navigation. |
| `TC-03-INTERVAL-002` | `REQ-03-RULE-022` | Negative (Legacy / Budget / Invalid Bounds) | `test/fact-interval.test.jsx`: legacy Instant remains one point without a span, two intervals emit four LINK segments, atomic node budgeting leaves no partial pair/orphan span, and invalid bounds fail JS layout. |
| `TC-03-INTERVAL-003` | `REQ-03-RULE-022` | Positive (Native Layout IPC) | `fact_interval_round_trip_through_registered_invokes` in `src-tauri/tests/model_initialization_ipc.rs`: persisted dates reach registered layout dispatch and produce two correctly ordered endpoint nodes, one span and two LINKs in all time scales. |
| `TC-03-INTERVAL-004` | `REQ-03-RULE-022` | Negative (Invalid Layout IPC) | `fact_interval_legacy_and_invalid_bounds_through_registered_invokes` in `src-tauri/tests/model_initialization_ipc.rs`: registered native layout rejects corrupt/reversed intervals instead of returning success-shaped geometry. |
| `TC-03-INTERVAL-005` | `REQ-03-RULE-022` | Positive (Three.js Geometry) | `test/fact-interval.test.jsx`: actual Three.js scene contains both endpoint meshes on direct/ancestor lanes and duration tubes with alpha 0.22, transparency and disabled depth writes; only the GPU renderer is mocked. |

Run with `npm run test:eval-03` and
`cargo test --manifest-path src-tauri/Cargo.toml --test model_initialization_ipc fact_interval`.
Manually check installed desktop 2D/3D appearance, focus, themes and dense
overlapping intervals; automated scene tests do not claim real-GPU validation.

| Test IDs covered | Executable test file / command | CI job |
| --- | --- | --- |
| `TC-03-TOUR-001` and `002` | `test/seq03.test.jsx` via `npm run test:eval-03` | Demo tour steps, replay, normal workspace and failed layout |
| `TC-NAV-TOUR-001` | `test/navigation-robustness.test.jsx` via `npm run test:robustness` | Demo create/load/verify/layout wrappers, tour and detail navigation |
| `TC-03-REACT-001` to `TC-03-REACT-004`, `TC-03-REACT-SCOPE-001` to `TC-03-REACT-SCOPE-003`, visualizer guards, node-to-ticket route handoff | `test/seq03.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| SEQ-03 IPC contract | `test/eval-03-ipc.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-SCOPE-001` to `TC-03-SCOPE-005`, `TC-03-BUDGET-001`, `TC-03-BUDGET-002` | `test/visualizer-scope.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-BUDGET-003`, `TC-03-BUDGET-004` both-view pre-layout budget and oversized-scope guard | `test/visualizer-view.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-E2E-001` canvas smoke | `test/visualizer-geometry.test.js`, opt-in with `HASM_RUN_VISUALIZER_GEOMETRY=1` | Skipped by default |
| `TC-03-RUST-005` to `TC-03-RUST-007` | `src-tauri/src/hasm/visualizer_commands.rs` via `cargo test --lib visualizer_commands` | Rust: EVAL-03 Rust visualizer tests |
| `TC-03-REACT-SCOPE-004`, `TC-03-REACT-SCOPE-005`, `TC-03-REACT-2D-001`, `TC-03-REACT-2D-002`, `TC-03-ZSCALE-001` | `test/seq03.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-SCOPE-006`, `TC-03-SCOPE-007` | `test/visualizer-scope.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-IPC-002` GUI controls through real API wrapper to mocked Tauri invoke | `test/eval-03-ipc.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-IPC-003` IPC payload through real host and 2D SVG renderer: six dashed segments for four mixed FACT/EXPERIENCE endpoints, hover emphasis, shared LINK ticket navigation | `test/eval-03-ipc.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-IPC-005` GUI time-mode changes through real IPC wrapper and SVG renderer: optional table, chronological scaled Y, simultaneous/reflected FACT alignment, date ticks, hover, native scrolling, ticket navigation, SequentialIndex restoration | `test/eval-03-ipc.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-VIEW-007` populated, empty and unnamed 2D EXPERIENCE lane buttons open the real detail page through its JS IPC wrapper | `test/visualizer-view.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-2D-TIME-001` empty/simultaneous timelines, exact distance ratios, and 0.5x/2x timeline scaling | `node --test src/hasm_visualizer/test/twoCommitGraph.test.js` | Local shared-package regression |
| `TC-03-IPC-004` native generated invoke returns all six supported pairs, matching endpoint coordinates and original LINK identity, ignoring PERSON and duplicate IDs | `visualizer_commands_link_endpoints_through_registered_invoke` in `src-tauri/tests/entity_editor_commands_ipc.rs` via `cargo test --test entity_editor_commands_ipc visualizer_commands_link_endpoints_through_registered_invoke` | Rust: EVAL-03 Rust visualizer tests |
| `TC-03-LINK-MULTI-JS` and shared SVG regression | `node --test src/hasm_visualizer/test/linkGeometry.test.js src/hasm_visualizer/test/twoCommitGraph.test.js` | Local shared-package regression |
| `TC-03-REACT-TOOLBAR-001` compact controls, collapsed scope panel, persistent selection, accessible expanded/pressed states, Done/Escape/outside dismissal without extra layout | `test/seq03.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-REACT-005` to `TC-03-REACT-011`, `TC-03-REACT-SCOPE-006`, `TC-03-REACT-TOOLBAR-002`, `TC-03-REACT-2D-003` guard recovery, subscription disposal, watchdog liveness, scene survival, scope-prompt and toolbar behavior | `test/seq03.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-IPC-006` failed 2D time-mode switch preserves the previous axis through the real IPC wrapper | `test/eval-03-ipc.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-SCOPE-008` scope helpers tolerate unknown ids, missing scopes, and shapeless entities | `test/visualizer-scope.test.js` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-HOVER-001`, `TC-03-HOVER-002`, `TC-03-COLOR-001` to `TC-03-COLOR-003`, `TC-03-XY-001`, `TC-03-XY-002` visible-model colors, full-wheel palette, hierarchical positions, hover highlighting and WCAG contrast | `test/visualizer-view.test.jsx` via `npm run test:eval-03`; Rust XY regression in `visualizer_commands.rs` via `cargo test --lib visualizer_commands` | Frontend: EVAL-03 React and IPC tests; Rust: EVAL-03 layout tests |
| `TC-03-RUST-008` to `TC-03-RUST-014` fallback, cycle, LINK-exclusion, person-name, and payload-contract unit tests | `src-tauri/src/hasm/visualizer_commands.rs` via `cargo test --lib visualizer_commands` | Rust: EVAL-03 Rust visualizer tests |
| `TC-03-RUST-IPC-001`, `TC-03-RUST-IPC-002`, `TC-03-IPC-007` registered-invoke rejection, progress-contract streaming, and hierarchical intimacy coordinates | `src-tauri/tests/eval03_visualizer_ipc.rs` via `cargo test --test eval03_visualizer_ipc` | Rust: EVAL-03 Rust visualizer tests |
| `TC-03-CAMERA-001` to `TC-03-CAMERA-003` fitted camera, empty graph and IPC-backed top-view control | `test/visualizer-camera.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |
| `TC-03-DISTRIBUTION-001`, `TC-03-DISTRIBUTION-002` XY projection and empty/unprojectable endpoints | `test/visualizer-camera.test.jsx` via `npm run test:eval-03` | Frontend: EVAL-03 React and IPC tests |

| Test ID | Requirement | Test Type | Automated target and expected result |
| --- | --- | --- | --- |
| `TC-03-TOUR-001` | `REQ-03-RULE-021` | Positive (Joyride tour) | `test/seq03.test.jsx`, test `TC-03-TOUR-001 presents the demo tour after layout and supports back, finish, and replay`: the tour waits for layout, explains all four topics, supports navigation and replay, and does not reopen on return. |
| `TC-03-TOUR-002` | `REQ-03-RULE-021` | Negative (Other workspace or layout failure) | `test/seq03.test.jsx`, test `TC-03-TOUR-002 never opens the tour for a different workspace or a failed layout`: neither scenario automatically opens a tour. |
| `TC-NAV-TOUR-001` | `REQ-03-RULE-021` | Positive (GUI and IPC bridge) | `test/navigation-robustness.test.jsx`, test `TC-NAV-TOUR-001 opens the demo tour after real create, load, verify and layout wrappers`: the real frontend routes and wrappers reach the tour, open a FACT ticket and its graph, then return without reopening the tour. Native transport is mocked. |
| `TC-03-CAMERA-001` | `REQ-03-FUNC-304` | Positive (Camera Framing) | `test/visualizer-camera.test.jsx` checks that increasing Z projects upward and a tall timeline occupies at least 75% of a wide viewport; it also checks geometry visibility, resize refitting, manual zoom and camera restoration. |
| `TC-03-CAMERA-002` | `REQ-03-FUNC-304` | Negative (Empty Graph) | `test/visualizer-camera.test.jsx` fits an empty graph and its top view without invalid camera coordinates or clipping the origin. |
| `TC-03-CAMERA-003` | `REQ-03-FUNC-304` | Positive (GUI and IPC) | `test/visualizer-camera.test.jsx` supplies a layout through the host's real JS invoke wrapper, activates the enabled 3D top-view button, and checks camera direction and fitted geometry; the control is absent in 2D. WebGL rasterization and native dispatch are mocked. |
| `TC-03-DISTRIBUTION-001` | `REQ-03-FUNC-513` | Positive (Projected LINK and IPC) | `test/visualizer-camera.test.jsx` uses the real host and JS invoke wrapper to check XY EXPERIENCEs, parent links, distinct direct and multi-EXPERIENCE FACT-projected LINKs including loops, keyboard ticket navigation, and restoration. |
| `TC-03-DISTRIBUTION-002` | `REQ-03-FUNC-513` | Negative (Empty and Unprojectable) | `test/visualizer-camera.test.jsx` checks that an empty view and FACTs without visible EXPERIENCEs produce no nodes or LINK controls. |
| `TC-03-IPC-OWNER-001` | `REQ-03-RULE-007` `REQ-03-RULE-010` | Positive (Inherited Owners) | `eval03_inherits_all_experience_owners_through_registered_invoke`: the native invoke returns both distinct ancestor names in the existing `personName` field. |
| `TC-03-IPC-OWNER-002` | `REQ-03-RULE-007` `REQ-03-RULE-010` | Negative (Missing and Cyclic Parents) | The same native invoke resolves an owner in a cycle and returns null for an ownerless missing-parent branch. |
| `TC-03-OWNER-SCOPE-001` | `REQ-03-RULE-010` `REQ-03-RULE-015` | Positive (Scoped Owner Context) | `test/seq03.test.jsx` retains ancestor PERSON context in scoped layout without restoring unrelated FACTs. |
| `TC-03-VIEW-OWNER-001` | `REQ-03-RULE-010` | Positive (2D Tooltip) | `test/visualizer-view.test.jsx` renders owner names from the real JS invoke payload when a 2D trunk is hovered, and omits the line for ownerless branches. |
| `TC-03-VIEW-OWNER-002` | `REQ-03-RULE-010` | Positive (3D Tooltip) | `test/visualizer-view.test.jsx` shows owner names received by the 3D hover callback. |
| `TC-03-VIEW-OWNER-003` | `REQ-03-RULE-010` `REQ-03-RULE-016` | Positive (Budgeted Owner Context) | `test/visualizer-view.test.jsx` retains ancestor EXPERIENCEs and their PERSON context while limiting FACT layout input in 2D, 3D, and EXPERIENCE distribution modes. |

`TC-03-IPC-003` supplies measured element bounds in jsdom and mocks only the native
transport; it does not mock the host or SVG renderer. `TC-03-IPC-004` separately
checks the actual native command's serialized response. These tests cover the
endpoint-ID contract on both sides, but are not an installed-desktop visual test
or a 3D GPU rendering test. The shared-package tests also check all three pair
types, viewport-aware attachment, camelCase IDs, original LINK identity,
duplicate/missing/PERSON exclusion, and six SVG paths for a multi-endpoint LINK.

Desktop rows requiring an installed GUI driver remain acceptance scenarios.

Toolbar browser acceptance measures actual bounds at 1280, 768, 390, and 320
CSS-pixel viewport widths. Controls and the scope overlay must remain inside
the viewport, with no page-level horizontal overflow. Opening scope must not
change toolbar height or graph position. Verify sample and externally supplied
models, long scope option names, keyboard dismissal/focus restoration, and that
time/Z-scale controls and host actions remain reachable without page scrolling.
Only the bounded scope panel and graph may require their own content scrolling.

### Bounded Navigation Robustness in CI

Run `npm run test:robustness`. The Frontend CI job executes it with a hard
`timeout-minutes: 3`; each test/hook is limited to five seconds and one worker is
used. The suite uses fake time, controlled promises, actual page components,
protected routes, the real 2D FACT table click handler, and the real JS IPC
wrappers. Only the native `invoke`/event transport and unused 3D renderer are
mocked. No GPU, browser download, network, or real-time sleeps are required.

| Test ID | Requirement | Test Type | Test name / expected result |
| --- | --- | --- | --- |
| `TC-NAV-001` | `REQ-03-RULE-018` | Negative (Late Progress) | Progress after layout completion cannot rearm the watchdog or produce a model error. |
| `TC-NAV-002` | `REQ-03-RULE-018`, `REQ-03-RULE-019` | Positive (Repeat Navigation) | Twelve graph -> real FACT ticket -> graph cycles under StrictMode leave no timers/listeners and require no package reload. |
| `TC-NAV-003`, `TC-NAV-004` | `REQ-03-RULE-018`, `REQ-04-RULE-013` | Negative (Late Errors) | Late ticket/layout errors cannot replace the current route. |
| `TC-NAV-005` | `REQ-03-RULE-018` | Negative (Late Listener) | Late graph listener registration is immediately disposed. |
| `TC-NAV-006`, `TC-NAV-007` | `REQ-02-RULE-011` | Negative (Abandoned Loader) | Abandoned/partially failed loader subscriptions release resources and never start a lock check. |
| `TC-NAV-008` | `REQ-04-RULE-013` | Positive (Save Round Trip) | Save -> Back -> protected guard -> load -> verify -> graph succeeds automatically without leaking listeners. |
| `TC-NAV-009`, `TC-NAV-010` | `REQ-02-RULE-011`, `REQ-03-RULE-018` | Negative (Genuine Stall) | Genuine stalled requests still fail; progress extends only an active watchdog; a late load completion cannot override its error. |
| `TC-NAV-011`, `TC-NAV-012` | `REQ-03-RULE-018`, `REQ-04-RULE-013` | Negative (Superseded Failure) | Superseded layout failures and late Markdown refresh errors cannot invalidate a returned graph. |
| `TC-NAV-013` | `REQ-02-RULE-006` | Negative (Corruption) | Genuine storage corruption still routes to the error page. |
| `TC-NAV-IPC-001` | `REQ-02-RULE-010`, `REQ-03-RULE-019` | Negative (Robustness) | Native Tauri dispatch repeats save/load/verify/layout 12 times across all four entity types; lock remains writable, saved metadata persists, Markdown remains intact, and actual missing storage is rejected. |

The native regression is `entity_editor_commands_navigation_robustness` in
`src-tauri/tests/entity_editor_commands_ipc.rs`. It runs in the existing
EVAL-04 Rust CI step (`cargo test entity_editor_commands`), now limited to three
minutes, after the earlier Rust steps have compiled the test targets. Its own
runtime budget is 120 seconds. Local measurement: frontend command approximately
10 seconds including npm/Vitest startup; native integration tests below one
second excluding compilation. These measurements are evidence, not a promise
of hosted-runner speed; CI enforces the hard limits.

Before the lifecycle fix, the first eight deterministic frontend cases all
failed, including a rendered graph being sent to `/error-model` ten simulated
seconds after a late progress event. These tests reproduce application races,
not a diagnosis of a particular user's workspace corruption.

### Adaptive 2D and Selection Regression Acceptance

| Test ID | Requirement | Test Type | Expected result |
| --- | --- | --- | --- |
| `TC-03-REACT-SCOPE-004` | `REQ-03-FUNC-501` | Negative (Single-PERSON Boundary) | A single-PERSON model hides PERSON selection but keeps EXPERIENCE selection. |
| `TC-03-REACT-SCOPE-005` | `REQ-03-FUNC-501`, `REQ-03-FUNC-503` | Positive (Search and Compose) | Opening the single badge field exposes dropdown-first search; title search filters eligible EXPERIENCEs; selection and badge removal compose with PERSON scope and update FACTs. |
| `TC-03-REACT-SCOPE-006` | `REQ-03-FUNC-502` | Negative (Out-of-set Drop) | Selecting a PERSON drops a previously selected EXPERIENCE outside the new PERSON set from the scope and its badge (`test/seq03.test.jsx`). |
| `TC-03-SCOPE-006` | `REQ-03-FUNC-503` | Negative (Sibling Exclusion) | Selecting a child retains ancestors and its descendants but excludes siblings. |
| `TC-03-SCOPE-007` | `REQ-03-FUNC-503` | Negative (FACT Exclusion) | Explicit EXPERIENCE scope excludes unrelated FACTs even if their PERSON is selected; PERSON-only scope still retains PERSON-owned FACTs. |
| `TC-03-SCOPE-008` | `REQ-03-FUNC-504`, `REQ-03-FUNC-508`, `REQ-03-FUNC-502` | Negative (Hostile Shapes) | Unknown ids narrow to a valid empty model, missing scopes/models pass through, a PERSON without EXPERIENCEs offers no options, and shapeless entities never crash (`test/visualizer-scope.test.js`). |
| `TC-03-REACT-2D-001` | `REQ-03-FUNC-509` | Positive (Lane Geometry) | Pane and SVG widths use the same lane geometry and shrink after EXPERIENCE selection. |
| `TC-03-REACT-2D-002` | `REQ-03-FUNC-510` | Negative (Failed Update Reversion) | Changing the slider scales both row CSS and SVG FACT spacing at 0.5x and 2x; a failed layout update preserves the previous row height, spacing, and scale. |
| `TC-03-REACT-2D-003` | `REQ-03-FUNC-509`, `REQ-03-RULE-005` | Negative (Width Reversion) | A failed layout update after EXPERIENCE selection keeps the previous lane-based pane and SVG widths (`test/seq03.test.jsx`). |
| `TC-03-ZSCALE-001` | `REQ-03-FUNC-510` | Positive (Z Scaling) | Client layout scales Z coordinates in Linear, Logarithmic, and SequentialIndex modes. The Rust scale-mode test also asserts scaled node and trunk endpoint coordinates. |
| `TC-03-IPC-002` | `REQ-03-FUNC-503`, `REQ-03-FUNC-510`, `REQ-03-RULE-017` | Positive (IPC Contract) | GUI EXPERIENCE selection and Z-scale changes reach `compute_visualizer_layout` through the real API wrapper with the narrowed model and a filter carrying exactly `timeScaleMode`/`zScaleFactor` (scope never enters `LayoutFilterRequest`). |

Browser acceptance additionally checks actual table row centers against SVG FACT centers at
0.5x, 1x, and 2x in SequentialIndex, verifies alignment while vertically scrolling, and verifies the FACT/Time
table follows the last lane on narrow screens through horizontal scrolling. These are real
browser measurements, not coverage provided by the opt-in placeholder geometry smoke test.
For Linear and Logarithmic, verify the optional FACT table is independent of the timeline, simultaneous FACTs share a
horizontal level, dates follow the Y-axis and remain aligned while scrolling, hover shows
the FACT name/date, and switching back restores the original SequentialIndex presentation.

---

## 1. Desktop App Level Tests (E2E / System Integration)

These integration tests verify end-to-end user flows for entering `/visualizer`, state guard interceptions (`ERR_NO_ACTIVE_MODEL` / `ERR_MODEL_NOT_VERIFIED`), background layout calculation progress streaming, Three.js 3D graph rendering, interactive raycasting, and clicking nodes to enter entity detail ticket views.

| Test ID | Trace Requirement ID | Test Type | Test Scenario | Test Steps | Expected Result |
| --- | --- | --- | --- | --- | --- |
| **TC-03-E2E-001** | `REQ-03-RULE-001``REQ-03-RULE-002``REQ-03-RULE-003``REQ-03-FUNC-101``REQ-03-FUNC-108` | Positive (Normal Render) | Full Visualizer Load with Progress Streaming & Render | 1. Ensure verified model is loaded.2. Navigate to `/visualizer`. | 1. Background worker thread calculates 3D layout without UI lock.2. Smooth progress bar updates via progress events.3. Three.js canvas renders 3D Git-like timeline nodes/splines upon completion. |
| **TC-03-E2E-002** | `REQ-03-RULE-001``REQ-03-FUNC-102` | Negative (Missing Model) | Visualizer Access Without Active Model | 1. Clear active model in Rust memory.2. Navigate directly to `/visualizer`. | 1. Rust intercepts with `ERR_NO_ACTIVE_MODEL`.2. React Router automatically falls back to `/select`. |
| **TC-03-E2E-003** | `REQ-03-RULE-001``REQ-03-FUNC-103` | Negative (Unverified) | Visualizer Access With Unverified Model | 1. Set in-memory model flag `is_verified = false`.2. Navigate to `/visualizer`. | 1. Rust intercepts with `ERR_MODEL_NOT_VERIFIED`.2. React Router redirects to `/loading-model` passing `{ returnTo: '/visualizer' }`. |
| **TC-03-E2E-004** | `REQ-03-FUNC-201``REQ-03-FUNC-202` | Positive (Filter Update) | Switch Time Scale Mode to `SequentialIndex` | 1. Render 3D view.2. Switch `TimeScaleMode` dropdown to `SequentialIndex`. | 1. Triggers `compute_visualizer_layout`.2. Lightweight progress overlay displays.3. Z-coordinates re-render with equal chronological commit spacing. |
| **TC-03-E2E-005** | `REQ-03-FUNC-301``REQ-03-FUNC-302` | Positive (Interactivity) | Hover and Click 3D Node Mesh | 1. Hover mouse pointer over a FACT commit node.2. Click the node. | 1. Floating 2D tooltip displays node metadata.2. Clicking navigates to `/entity-detail/FACT/:fact_id`. |
| **TC-03-E2E-007** | `REQ-03-FUNC-304` | Positive (Navigation) | Canvas Orbit, Pan, and Zoom | 1. Open the visualizer.<br/>2. Use wheel, left-drag, and right-drag over the canvas. | 1. Wheel zooms the camera.<br/>2. Left-drag orbits and right-drag pans without page scrolling or canvas failure. |

---

## 2. React Level Tests (Frontend Three.js Canvas & Progress State)

These unit and component tests focus on `VisualizerPage.tsx`, Watchdog Timer protection during layout calculation, progress event listener updates (`visualizer-layout-progress`), Three.js scene instantiation, and filter timeout fallback handling.

| Test ID | Trace Requirement ID | Test Type | Component / Target | Test Steps | Expected Result |
| --- | --- | --- | --- | --- | --- |
| **TC-03-REACT-001** | `REQ-03-RULE-004``REQ-03-FUNC-104``REQ-03-FUNC-106``REQ-03-FUNC-108` | Positive (Progress UI) | `VisualizerPage.tsx` | 1. Render page.2. Emit mock `visualizer-layout-progress` event `{ current: 40, total: 100, percentage: 40.0, message: "Positioning EXPERIENCE..." }`. | 1. React Watchdog Timer resets to 0ms.2. UI progress overlay smoothly renders 40% state with message text.3. Resolving the payload hides the overlay and instantiates the Three.js scene. |
| **TC-03-REACT-002** | `REQ-03-RULE-004``REQ-03-FUNC-104``REQ-03-FUNC-106``REQ-03-FUNC-107` | Negative (Watchdog) | `VisualizerPage.tsx` | 1. Invoke `compute_visualizer_layout`.2. Simulate zero progress events for >10,000ms. | 1. The Watchdog Timer armed at invocation fires because no progress event reset it.2. Sets `renderError = "Layout calculation stalled"`.3. React Router navigates to `/error-model`. |
| **TC-03-REACT-003** | `REQ-03-RULE-005``REQ-03-FUNC-201``REQ-03-FUNC-203``REQ-03-FUNC-108` | Negative (Filter Timeout) | `VisualizerPage.tsx` | 1. Change time scale filter (triggers re-calculation).2. Simulate Watchdog timeout (>10,000ms). | 1. Displays error toast ("Filter update timed out. Reverting view.").2. Retains previous 3D scene state without canvas crash or scene re-instantiation. |
| **TC-03-REACT-004** | `REQ-03-FUNC-109` | Positive (Warning Toast) | `VisualizerPage.tsx` | 1. Resolve `compute_visualizer_layout` returning `RenderPayload` with `warnings = ["Unreferenced folder detected"]`. | 1. Renders warning toast/banner displaying unreferenced storage folder message. |
| **TC-03-REACT-005** | `REQ-03-RULE-005``REQ-03-FUNC-201``REQ-03-FUNC-202``REQ-03-FUNC-203` | Positive (Recovery) | `test/seq03.test.jsx` :: `TC-03-REACT-005 recovers the scene with a fresh overlay after a failed filter update` | 1. Render and fail one filter update.2. Issue a further filter change that succeeds. | 1. The reverted scene stays mounted after the failure.2. The next update shows the non-modal progress overlay, re-renders the scene, and clears the notice. |
| **TC-03-REACT-006** | `REQ-03-RULE-001``REQ-03-FUNC-102``REQ-03-FUNC-103``REQ-03-DATA-004` | Positive (Guard Routing) | `test/seq03.test.jsx` :: `TC-03-REACT-006 routes documented error payloads to their recovery pages` | 1. Resolve layout with the `ERR_NO_ACTIVE_MODEL` error payload.2. Repeat with `ERR_MODEL_NOT_VERIFIED`. | 1. The documented error payload variants route to `/select` and `/loading-model` respectively.2. `/loading-model` receives `{ returnTo: '/visualizer' }` with the workspace state intact. |
| **TC-03-REACT-007** | `REQ-03-RULE-018``REQ-03-FUNC-101``REQ-03-FUNC-106` | Negative (Subscription Disposal) | `test/seq03.test.jsx` :: `TC-03-REACT-007 disposes progress subscriptions on unmount including late registration` | 1. Unmount before the progress subscription resolves.2. Unmount after it resolved. | 1. A listener registered late is disposed immediately.2. A live listener is disposed exactly once on unmount, so no late event can mutate state. |
| **TC-03-REACT-008** | `REQ-03-RULE-015``REQ-03-FUNC-505``REQ-03-FUNC-506` | Negative (Unscoped Large Package) | `test/seq03.test.jsx` :: `TC-03-REACT-008 never requests layout for an unscoped large package even after filter changes` | 1. Render a model above the scope threshold without a scope.2. Change time scale and Z scale. | 1. The scope prompt is shown and `compute_visualizer_layout` is never invoked, even by filter changes.2. No scoped-of-total summary is displayed while unscoped. |
| **TC-03-REACT-009** | `REQ-03-RULE-004``REQ-03-FUNC-106``REQ-03-FUNC-107` | Positive (Watchdog Liveness) | `test/seq03.test.jsx` :: `TC-03-REACT-009 keeps an active layout alive while progress streams and stays quiet after completion` | 1. Stream progress every 6 simulated seconds for 18 seconds (fake timers).2. Resolve the layout and advance 30 more seconds. | 1. Each progress event resets the watchdog, so the page never navigates away.2. After completion the stale watchdog cannot fire. |
| **TC-03-REACT-010** | `REQ-03-RULE-005``REQ-03-FUNC-108``REQ-03-FUNC-304` | Negative (Scene Survival) | `test/seq03.test.jsx` :: `TC-03-REACT-010 keeps the 3D scene and node navigation alive through a failed filter update` | 1. Render the 3D scene.2. Fail a filter update.3. Click a node through the renderer callback. | 1. The existing scene is neither disposed nor re-instantiated.2. Node click navigation to `/entity-detail/FACT/:id` keeps working after the failure. |
| **TC-03-REACT-011** | `REQ-03-FUNC-109` | Negative (No Warning) | `test/seq03.test.jsx` :: `TC-03-REACT-011 renders no warning banner when the payload carries no warnings` | 1. Resolve a payload with `warnings = []`. | 1. No warning banner element is rendered. |
| **TC-03-REACT-SCOPE-001** | `REQ-03-RULE-014``REQ-03-FUNC-501``REQ-03-FUNC-503``REQ-03-FUNC-505` | Positive (PERSON Scope) | `VisualizerPage.tsx` + `HasmVisualizerComponent` | 1. Render with a two-PERSON model.<br/>2. Select one PERSON in the PERSON scope control. | 1. `compute_visualizer_layout` is re-invoked with only that PERSON, their EXPERIENCE, and their FACT.<br/>2. The toolbar reports the scoped-of-total entity count. |
| **TC-03-REACT-SCOPE-002** | `REQ-03-FUNC-501``REQ-03-FUNC-503` | Positive (EXPERIENCE Scope) | `HasmVisualizerComponent` | 1. Render with a two-EXPERIENCE model.<br/>2. Select one EXPERIENCE in the EXPERIENCE scope control. | 1. `compute_visualizer_layout` receives only that EXPERIENCE and the FACTs registered on it. |
| **TC-03-REACT-SCOPE-003** | `REQ-03-RULE-015``REQ-03-FUNC-506` | Positive (Large Package Guard) | `HasmVisualizerComponent` | 1. Render with a model above the scope threshold and no scope.<br/>2. Then select a PERSON. | 1. The scope prompt is displayed and `compute_visualizer_layout` is never invoked.<br/>2. After the selection, layout is invoked. |
| **TC-03-SCOPE-001** | `REQ-03-FUNC-504` | Positive (Passthrough) | `modelScope.scopeModel` | 1. Call with an empty scope. | 1. The same model instance is returned unchanged. |
| **TC-03-SCOPE-002** | `REQ-03-FUNC-503` | Positive (Narrowing) | `modelScope.scopeModel` | 1. Scope to one PERSON in a model with a cross-scope LINK. | 1. Only that PERSON, their EXPERIENCE subtree and FACTs remain.<br/>2. The LINK reaching outside the scope is dropped. |
| **TC-03-SCOPE-003** | `REQ-03-FUNC-503` | Positive (Topology) | `modelScope.scopeModel` | 1. Scope to a child EXPERIENCE, then to its root. | 1. Both directions retain the ancestor and the descendant, so branch and merge lines stay connected. |
| **TC-03-SCOPE-004** | `REQ-03-FUNC-502` | Positive (Composed Options) | `modelScope.listExperienceOptions` | 1. Request EXPERIENCE options with and without a PERSON selection. | 1. Without a selection all EXPERIENCEs are offered.<br/>2. With a selection only that PERSON's EXPERIENCEs are offered. |
| **TC-03-SCOPE-005** | `REQ-03-FUNC-508` | Positive (Shape Support) | `modelScope.scopeModel` | 1. Scope a snake_case sample-package model. | 1. Narrowing succeeds identically to the camelCase Tauri shape. |
| **TC-03-BUDGET-001** | `REQ-03-RULE-016``REQ-03-FUNC-507` | Positive (Within Budget) | `threeCommitGraph.limitRenderedNodes` | 1. Pass a payload smaller than the budget. | 1. The payload is returned untouched with no warning. |
| **TC-03-BUDGET-002** | `REQ-03-RULE-016``REQ-03-FUNC-507` | Negative (Over Budget) | `threeCommitGraph.limitRenderedNodes` | 1. Pass a payload exceeding the budget. | 1. Every EXPERIENCE node is kept and surplus FACT nodes are trimmed to the budget.<br/>2. The warning names how many FACT nodes were withheld. |
| **TC-03-BUDGET-003** | `REQ-03-RULE-015``REQ-03-RULE-016` | Positive (Pre-Layout Budget) | `test/visualizer-view.test.jsx` :: `TC-03-BUDGET-003 / TC-03-VIEW-OWNER-003 applies the layout FACT budget in all views and preserves owner context` | 1. Mount 2D, 3D, and EXPERIENCE distribution views with a FACT budget smaller than the scoped model. | 1. Every layout callback receives only the budgeted FACTs, their EXPERIENCE ancestors, and required owner PERSON context. |
| **TC-03-BUDGET-004** | `REQ-03-RULE-015``REQ-03-RULE-016` | Negative (Oversized Scoped Model) | `test/visualizer-view.test.jsx` :: `TC-03-BUDGET-004 does not calculate layout for an oversized selected EXPERIENCE scope` | 1. Select an EXPERIENCE branch whose retained PERSON/EXPERIENCE/LINK records exceed the scope threshold. | 1. The narrower-scope prompt appears and no layout callback is invoked. |
| **TC-03-REACT-TOOLBAR-001** | `REQ-03-FUNC-501``REQ-03-FUNC-511` | Positive (Compact Toolbar) | `test/seq03.test.jsx` :: `TC-03-REACT-TOOLBAR-001 keeps scope lists collapsed and preserves selection across dismissal` | 1. Render the toolbar.<br/>2. Open Scope, select an EXPERIENCE, dismiss via Escape, Done, and outside pointer. | 1. Scope lists stay collapsed by default, controls expose expanded/pressed states, and selections persist across every dismissal path with trigger focus restored. |
| **TC-03-REACT-TOOLBAR-002** | `REQ-03-FUNC-501``REQ-03-FUNC-511` | Negative (No Layout On Dismissal) | `test/seq03.test.jsx` :: `TC-03-REACT-TOOLBAR-002 opens and dismisses the scope panel without requesting layout` | 1. Open the Scope panel and the EXPERIENCE list.<br/>2. Press Escape twice, then reopen and press Done. | 1. Escape first closes only the open EXPERIENCE list, then the panel with trigger focus restored.<br/>2. No open/close/dismiss interaction ever requests a layout. |
| **TC-03-HOVER-001** | `REQ-03-RULE-013` | Positive (Hover Highlight) | `test/visualizer-view.test.jsx` :: `TC-03-HOVER-001 highlights the hovered FACT, its linked FACT, and parent trunks` | 1. Render the shared 2D renderer.<br/>2. Hover a linked FACT. | 1. The hovered FACT, its linked FACT, its own trunk, and its parent EXPERIENCE trunk all take the highlight color; the incident LINK segment is emphasized. |
| **TC-03-HOVER-002** | `REQ-03-RULE-013``REQ-03-FUNC-301` | Negative (Unrelated Unemphasized) | `test/visualizer-view.test.jsx` :: `TC-03-HOVER-002 leaves unrelated geometry unemphasized and restores base state on leave` | 1. Hover a FACT with no LINKs.<br/>2. Leave the FACT. | 1. Unrelated LINK segments and FACTs keep their base emphasis.<br/>2. Pointer leave clears the hover callback (tooltip) and restores every base color. |
| **TC-03-COLOR-001** | `REQ-03-RULE-009` | Positive (Lineage and Intimacy Color Mapping) | `test/visualizer-view.test.jsx` :: `TC-03-COLOR-001 maps lineage hue and visible intimacy to readable EXPERIENCE colors` | 1. Build colors for multiple parent/child lineages with different visible relationship density and depth. 2. Add duplicate, missing, and off-scope relationships, then calculate a scoped subset. | 1. Visible EXPERIENCE colors occupy a wide hue range; parent-connected lineages occupy deterministic palette segments. 2. Relationship density and hierarchy depth change HSL-derived colors; duplicate/missing/off-scope relationships do not inflate the result. 3. FACT tints remain related, and every color meets WCAG AA (>= 4.5). |
| **TC-03-COLOR-002** | `REQ-03-RULE-009` | Negative (Clashing Surface) | `test/visualizer-view.test.jsx` :: `TC-03-COLOR-002 adjusts clashing hues up to AA contrast on a dark surface` | 1. Build color maps with a hostile theme whose anchors all sit on a dark background. | 1. Every derived trunk and FACT color is adjusted to >= 4.5 contrast and never equals the surface color. |
| **TC-03-COLOR-003** | `REQ-03-RULE-009` | Positive (Full-Wheel Palette) | `test/visualizer-view.test.jsx` :: `TC-03-COLOR-003 distributes a single visible lineage across the hue wheel` | 1. Build colors for 12 visible EXPERIENCEs in one parent-connected lineage. | 1. All 12 receive distinct colors spanning more than 270 degrees of hue while retaining WCAG AA contrast. |
| **TC-03-XY-001** | `REQ-03-RULE-007` | Positive (Hierarchical Weighted Barycenter) | `test/visualizer-view.test.jsx` :: `TC-03-XY-001 centers children on their parents and contracts lanes for stronger links`; Rust `places_linked_experiences_near_each_other_within_their_generation` | 1. Create two parent lineages with child EXPERIENCEs and add repeated LINKs between one sibling pair. 2. Calculate positions in JavaScript and Rust. | 1. X follows parent depth, child-layer mean Y matches the parent-centroid mean, and more accumulated LINK weight produces a smaller adjacent lane gap. 2. Both implementations retain the relationship topology and deterministic positions. |
| **TC-03-XY-002** | `REQ-03-RULE-007` | Negative (Malformed Hierarchy) | `test/visualizer-view.test.jsx` :: `TC-03-XY-002 keeps malformed hierarchy positions finite and deterministic`; Rust `survives_cyclic_and_missing_parent_references` | 1. Calculate positions for cyclic parents and a missing parent reference. 2. Repeat the layout. | 1. The calculation terminates and all EXPERIENCE coordinates are finite. 2. Repeated calculations return the same coordinates without adding nodes for missing parents. |
| **TC-03-IPC-003** | `REQ-03-RULE-012``REQ-03-RULE-013` | Positive (LINK Segments) | `test/eval-03-ipc.test.js` :: `TC-03-IPC-003 renders all six mixed-type IPC LINK segments in 2D and opens their shared ticket` | 1. Deliver six mixed FACT/EXPERIENCE LINK segments through the real IPC payload.<br/>2. Hover endpoints and click a segment. | 1. All six segments render with endpoint IDs, hovering an endpoint emphasizes its incident segments, and clicking any segment opens the shared LINK ticket. |
| **TC-03-IPC-005** | `REQ-03-RULE-008``REQ-03-FUNC-204``REQ-03-FUNC-301``REQ-03-FUNC-305``REQ-03-FUNC-512` | Positive (Adaptive Time Axis) | `test/eval-03-ipc.test.js` :: `TC-03-IPC-005 switches real 2D time axes through invoke...` | 1. Switch Linear/Logarithmic/SequentialIndex through the real IPC wrapper. | 1. The axis ticks and date labels derive from the rendered FACT coordinates and re-render per mode without an xy grid; chronological ordering and distance ratios are retained; hover shows FACT name/date. |
| **TC-03-IPC-006** | `REQ-03-RULE-008``REQ-03-FUNC-202``REQ-03-FUNC-204``REQ-03-FUNC-305``REQ-03-FUNC-512` | Negative (Axis Reversion) | `test/eval-03-ipc.test.js` :: `TC-03-IPC-006 preserves the previous 2D time axis when a mode switch fails` | 1. Render the Linear axis.<br/>2. Fail the switch back to SequentialIndex. | 1. The previous Linear axis, geometry, and FACT table are preserved with the error notice shown.<br/>2. No progress overlay lingers after the failure. |
| **TC-03-IPC-007** | `REQ-03-RULE-007` | Positive (Invoke-Backed Relationship Layout) | `src-tauri/tests/eval03_visualizer_ipc.rs` :: `eval03_applies_parent_centroid_and_link_weight_through_registered_invoke` | 1. Invoke the registered layout command with two roots and two linked children. 2. Add a second LINK between the children and invoke again. | 1. Child-layer mean Y matches the parent centroid and coordinates remain finite. 2. The accumulated LINK weight reduces the linked siblings' Y gap through the actual Tauri invoke. |

---

## 3. Tauri Level Tests (Rust Domain Engine & Worker Thread Layout)

These unit and integration tests verify Rust background worker thread execution (`tokio::task::spawn_blocking`), chunked progress event emissions, state guard checks against in-memory `HasmModel`, and 3D geometry coordinate calculation using `cargo test`.

| Test ID | Trace Requirement ID | Test Type | Rust Module / Function | Test Steps | Expected Result |
| --- | --- | --- | --- | --- | --- |
| **TC-03-RUST-001** | `REQ-03-DATA-001``REQ-03-DATA-002``REQ-03-DATA-003` | Positive (Contract) | `models::visualizer_payload` | 1. Instantiate `LayoutFilterRequest`, `LayoutProgressPayload`, and `RenderPayload`.2. Serialize and deserialize JSON. | 1. All fields serialize/deserialize with 100% type safety. |
| **TC-03-RUST-002** | `REQ-03-RULE-003``REQ-03-FUNC-105` | Positive (Worker & Emit) | `compute_visualizer_layout` | 1. Populate mock model with 1,000 FACTs.2. Invoke `compute_visualizer_layout`. | 1. Executes calculation on background thread (`tokio::task::spawn_blocking`).2. Emits `visualizer-layout-progress` events periodically during processing chunks. |
| **TC-03-RUST-003** | `REQ-03-RULE-001``REQ-03-FUNC-102` | Negative (No Model) | `compute_visualizer_layout` | 1. Ensure `HASM_MODEL` mutex is `None`.2. Invoke `compute_visualizer_layout`. | 1. Rejects with `Err(VisualizerError::NoActiveModel)`. |
| **TC-03-RUST-004** | `REQ-03-RULE-001``REQ-03-FUNC-103` | Negative (Unverified) | `compute_visualizer_layout` | 1. Set `HASM_MODEL.is_verified = false`.2. Invoke `compute_visualizer_layout`. | 1. Rejects with `Err(VisualizerError::ModelNotVerified)`. |
| **TC-03-RUST-005** | `REQ-03-RULE-002` | Positive (Z-Axis Math) | `compute_visualizer_layout` | 1. Run layout calculation testing `Linear`, `Logarithmic`, and `SequentialIndex` modes. | 1. Correctly calculates Z-coordinates according to selected mathematical mode formulas. |
| **TC-03-RUST-006** | `REQ-03-RULE-006``REQ-03-RULE-007``REQ-03-RULE-011``REQ-03-RULE-012``REQ-03-FUNC-303``REQ-03-FUNC-306` | Positive (Topology and Relationship Layout) | `compute_visualizer_layout` | 1. Seed parent, sibling child, and grandchild EXPERIENCE records plus FACTs with ordered `occurred_at` timestamps.<br/>2. Add a LINK between two same-depth siblings plus FACT-to-FACT and mixed/multi-endpoint LINKs.<br/>3. Compute `SequentialIndex` layout. | 1. Earlier FACT receives lower Z than later FACT.<br/>2. Related EXPERIENCEs occupy successive $x = 6d$ generations, lanes do not overlap, and LINK-related siblings are adjacent.<br/>3. Each EXPERIENCE trunk is straight only from its first FACT to its final FACT; an empty EXPERIENCE has no trunk.<br/>4. Curved `BRANCH_OUT` and `BRANCH_MERGE` geometries exist for the declared parent-child relationship.<br/>5. A direct FACT is marked direct and its inherited projection is marked non-direct.<br/>6. The multi-endpoint LINK emits exactly six distinct pairs with the original LINK ID and resolvable endpoint IDs; PERSON endpoints and duplicates add no segments.<br/>7. The child FACT is also placed on its parent trunk. |
| **TC-03-RUST-008** | `REQ-03-RULE-002``REQ-03-RULE-006``REQ-03-FUNC-204` | Negative (Fallback) | `falls_back_for_unknown_mode_and_malformed_timestamps` via `cargo test --lib visualizer_commands` | 1. Compute a layout with an unknown `TimeScaleMode` and malformed `occurred_at` strings. | 1. The unknown mode falls back to the Linear formula and malformed timestamps to the earliest time, producing finite Z values.<br/>2. SequentialIndex keeps the deterministic chronological sort despite the bad data. |
| **TC-03-RUST-009** | `REQ-03-RULE-003``REQ-03-RULE-007``REQ-03-FUNC-303` | Negative (Fault Tolerance) | `survives_cyclic_and_missing_parent_references` via `cargo test --lib visualizer_commands` | 1. Compute a layout with cyclic `parent_experience_ids`, a dangling parent ID, and a FACT-less EXPERIENCE. | 1. The worker computation terminates instead of hanging.<br/>2. The FACT-less EXPERIENCE renders no trunk and no connector references the missing parent.<br/>3. Cyclic reflection places each FACT once per cyclic EXPERIENCE. |
| **TC-03-RUST-010** | `REQ-03-RULE-012``REQ-03-FUNC-306` | Negative (Endpoint Exclusion) | `emits_no_link_segments_for_person_missing_or_duplicate_endpoints` via `cargo test --lib visualizer_commands` | 1. Add LINKs whose related IDs are only PERSONs, missing entities, or duplicates, plus one eligible pair. | 1. Only the eligible pair emits a segment; PERSON-only, missing-only, duplicate, and single-eligible LINKs emit none.<br/>2. An unlinked FACT carries empty linked-entity metadata. |
| **TC-03-RUST-011** | `REQ-03-RULE-010` | Negative (Unknown Owner) | `omits_person_name_for_unknown_owner_without_person_geometry` via `cargo test --lib visualizer_commands` | 1. Compute a layout for an EXPERIENCE whose `person_id` matches no PERSON. | 1. The EXPERIENCE node carries no person name and no PERSON node or lifeline geometry is produced. |
| **TC-03-RUST-012** | `REQ-03-DATA-001``REQ-03-DATA-003``REQ-03-RULE-017` | Negative (Contract Violations) | `rejects_malformed_payload_json_and_keeps_filter_contract_minimal` via `cargo test --lib visualizer_commands` | 1. Deserialize filter/render JSON with missing or wrong-typed fields.<br/>2. Serialize a filter. | 1. Malformed filter and render payload JSON are rejected by serde.<br/>2. The serialized filter carries exactly `timeScaleMode` and `zScaleFactor` — no scope fields enter the IPC contract. |
| **TC-03-RUST-013** | `REQ-03-DATA-001``REQ-03-DATA-003` | Positive (Contract Round Trip) | `round_trips_layout_payload_contracts` via `cargo test --lib visualizer_commands` | 1. Round-trip `LayoutFilterRequest` and `RenderPayload` through JSON. | 1. All documented camelCase fields (`nodes3d`, `lines3d`, `fromId`, `toId`, `isDirectFact`, ...) serialize and deserialize losslessly. |
| **TC-03-RUST-014** | `REQ-03-RULE-007``REQ-03-RULE-010` | Positive (Owning PERSON) | `attaches_owning_person_name_to_experience_nodes_and_skips_person_lines` via `cargo test --lib visualizer_commands` | 1. Compute a layout for a PERSON-owned EXPERIENCE. | 1. The EXPERIENCE node carries its owning PERSON's name for hover/click exposure, while PERSON renders no node, mesh, or line of its own. |
| **TC-03-RUST-IPC-001** | `REQ-03-RULE-001``REQ-03-DATA-002``REQ-03-DATA-004``REQ-03-FUNC-105` | Negative (Empty Model) | `eval03_rejects_empty_model_through_registered_invoke_without_progress` in `src-tauri/tests/eval03_visualizer_ipc.rs` via `cargo test --test eval03_visualizer_ipc` | 1. Invoke the registered `compute_visualizer_layout` with an empty model, then with a missing filter. | 1. The empty model is rejected with the documented `ERR_NO_ACTIVE_MODEL` error payload and the missing filter by serde.<br/>2. Neither failure path emits any `visualizer-layout-progress` event. |
| **TC-03-RUST-IPC-002** | `REQ-03-DATA-002``REQ-03-DATA-003``REQ-03-FUNC-105` | Positive (Progress Contract) | `eval03_streams_progress_payload_contract_through_registered_invoke` in `src-tauri/tests/eval03_visualizer_ipc.rs` via `cargo test --test eval03_visualizer_ipc` | 1. Invoke the registered command with a populated fixture model while listening to `visualizer-layout-progress`. | 1. Chunked progress events carry the documented `current`/`total`/`percentage`/`message` fields ending at 100%.<br/>2. The response matches the documented `RenderPayload` shape. |
## Automated view regression additions

Run `npm run test:eval-03` for `test/visualizer-view.test.jsx`:

| Test ID | Trace Requirement ID | Test Type | Expected result |
| --- | --- | --- | --- |
| `TC-03-VIEW-001` | `REQ-03-RULE-020`, `REQ-03-RULE-011`, `REQ-03-RULE-014`, `REQ-03-FUNC-302` | Negative (Standalone Renderer) | Repeated same-line projections render once, with direct precedence and the ancestor reflection retained as a distinct hollow marker; the shared renderer invoked without a selection callback renders noninteractive labels with no click navigation. |
| `TC-03-VIEW-002` | `REQ-03-FUNC-201`, `REQ-03-RULE-023` | Positive (Filter Retention) | Real layout invokes retain filters through graph-ticket-return without resetting controls; selected EXPERIENCE scope badges display the decorative mark. |
| `TC-03-VIEW-003` | `REQ-03-RULE-009`, `REQ-03-RULE-023` | Positive (Badge Colors) | Hover shows one exact-line EXPERIENCE badge with matching branch color and decorative mark; FACT table uses an inline direct EXPERIENCE name badge with the mark followed by a space and title, without a color-only dot, while graph circles remain. |
| `TC-03-VIEW-006` | `REQ-03-FUNC-302` | Positive (Badge Navigation) | EXPERIENCE table badge opens its EXPERIENCE rather than the containing FACT and preserves workspace context and view state on return. |
| `TC-03-VIEW-004` | `REQ-03-RULE-014`, `REQ-03-FUNC-304` | Positive (Camera Restore) | 3D mode and camera snapshot restore through ticket return via the shared renderer's view-state contract. |
| `TC-03-VIEW-005` | `REQ-03-RULE-001`, `REQ-03-FUNC-103` | Positive (Guard Round Trip) | Verification guard routes to `/loading-model` with `returnTo`, and model reload returns to the visualizer retaining view filters and EXPERIENCE scope. |
| `TC-03-VIEW-007` | `REQ-03-RULE-020` | Positive (Lane Activation) | Populated, empty, and unnamed 2D EXPERIENCE lane buttons are activatable and open the real detail page through its JS IPC wrapper. |

Browser acceptance checks all modes, scopes, scroll/camera positions, and
graph-ticket-return after metadata save/re-verification. Hover direct and reflected
FACTs separately, check only the exact line name appears, and measure table/marker
alignment across Z scale and narrow/wide widths. Native geometry and persisted
schemas are unchanged.