# HASM Desktop Application - Directory Structure & Architecture Overview

This document outlines the complete directory layout, module responsibilities, file-to-function mapping, route guard architecture (Barrier 1), and test script locations for the HASM Desktop Application (Tauri v2 + React/JSX).

The overall application architecture, lifecycle, and sequence flows referenced below correspond to:
* [SEQ-01: App Launch & App Validation](./10-SEQ-01_AppLaunch_AppValidation.md)
* [SEQ-02: Model Loading & Storage Verification](./11-SEQ-02_HASM_Model_Load.md)
* [SEQ-03: HASM 3D Visualizer](./12-SEQ-03_Visualizer.md)
* [SEQ-04: Entity MetaData Editing & Saving](./13-SEQ-04_Entity_Editing.md)
* [SEQ-05: External Markdown App Invocation](./14-SEQ-05_Edit_on_HASM_Markdown.md)
* [SEQ-06: Error Fallback & Recovery Flow](./15-SEQ-06_Error_Fallback.md)
* [SEQ-07: Global Navigation & Environment Management](./16-SEQ-07_Others.md)

---

## Chapter 1: Directory Structure Overview

`src/hasm_visualizer/EntitySearch.jsx` and `searchModel.js` own the reusable
search interface, result tables and result-scoped model selection. The host
supplies workspace search and ticket callbacks. `entityEffectModel.js` extracts
the bounded relationship area without changing the loaded model.
`src-tauri/src/hasm/entity_search_commands.rs` owns contained Markdown/asset reads
on a worker through the registered `search_entities` command. The shared
visualizer exposes an optional view snapshot ref for reversible model switching.
See [SEQ-03 search](./12-SEQ-03_Visualizer.md#local-entity-search-and-effect-area-flow).

`src/pages/SelectModelPage.jsx` provides the example tutorial guide.
`src/pages/VisualizerPage.jsx` and its co-located CSS own the demo-only
product tour after graph layout.
`src-tauri/src/hasm/tutorial_commands.rs` owns the temporary workspace and
reuses the ordinary entity creation commands. `lib.rs` removes the tracked
workspace on main-window close; switching removes it before navigation.

Entity-ticket graph ownership: `src/features/entityTicket/entityGraphModel.js`
extracts related in-memory metadata, and `EntityCommitGraph.jsx` /
`EntityCommitGraph.css` host the compact page-bottom graph. They reuse the existing
`features/hasm/api.js` layout invoke and `hasm_visualizer/twoCommitGraph.js` renderer.
The shared `hasm_visualizer/threeCommitGraph.js` color map derives distinct,
full-wheel EXPERIENCE hues from the visible, scoped/budgeted graph. Parent-connected
lineages are ordered deterministically, with weighted relationship neighbors
receiving nearby palette positions; visible relationship density and depth adjust
tone. Every graph renderer and ticket badge reuses that map, so matching entities
and references share colors within each graph. See
[SEQ-04](./13-SEQ-04_Entity_Editing.md#compact-entity-extended-commit-graph).

Entity logo ownership: the nested `src/hasm_visualizer/hasm_logo` submodule
generates the canonical SVGs used directly by the visualizer and host creation,
ticket, graph, and preview surfaces. `src/components/EntityTypeMessage.jsx`
composes localized type-bearing action labels. Recursive submodule initialization supplies those assets to other hosts;
the visualizer still uses sibling color-pattern and logger modules.

`src/features/entityTicket/EntityDeleteDialog.jsx` owns confirmation and
relationship choices; `src-tauri/src/hasm/entity_deletion_commands.rs` owns
validated transactional deletion, archives and interrupted-operation recovery.
The host uses `delete_entity` through `features/hasm/api.js`.

`src/features/entityTicket/EntityConvertDialog.jsx` and its co-located CSS own
FACT/EXPERIENCE target review and keep/archive confirmation. It reuses
`ExperienceSelect.jsx` and `DateInput.jsx`; `EntityDetailPage.jsx` owns operation
lifetime and routes success to `LoadingModelPage.jsx` for verification before
opening the converted ticket. The `convertEntity` API wrapper invokes the
production-registered `convert_entity` in `entity_deletion_commands.rs`, sharing
its transactional archive engine and startup recovery rather than duplicating it.
Registered native coverage lives in `src-tauri/tests/model_initialization_ipc.rs`;
ticket-to-IPC and verified-navigation coverage lives in
`test/navigation-robustness.test.jsx`.

`src/features/entityTicket/EntityInfoPreview.jsx` and its co-located CSS own the
shared entity hover/focus information card. Mounted once in `App.jsx`, it covers
typed entity hyperlinks across routes, related-LINK buttons, and host ticket
graph callbacks through the existing single-entity read invoke. The preview
does not change the visualizer canvas tooltip; see
[SEQ-04](./13-SEQ-04_Entity_Editing.md#shared-entity-information-hover-card).

`src/hasm_visualizer/ExperienceMultiSelect.jsx` and its co-located CSS provide
the standalone searchable EXPERIENCE multi-picker, reused by creation and ticket
editing through `ExperienceSelect.jsx`. `EntityPicker.jsx` remains the LINK
endpoint picker. Host EXPERIENCE choices supply typed IDs for the shared preview
layer; picker lifecycle dismisses previews without changing IPC contracts.
`App.css` overrides Bootstrap's badge foreground for this picker to match the
active theme without changing the visualizer submodule.

`CreateExperienceForm.jsx` reuses `ExperienceMultiSelect.jsx` for optional
existing FACT multi-selection, with FACT-typed preview metadata. FACT and
EXPERIENCE share one badge field and a dropdown whose first row is search,
followed by filtered choices. `EntityPicker.jsx` remains specific to LINK
endpoints. `entity_creation_commands.rs` appends
the new EXPERIENCE UUID to selected FACT membership arrays in the same creation
transaction; the picker redesign does not change IPC or database schemas.

`src/components/DateInput.jsx` provides accessible native calendar-only controls
while preserving existing serialized time/offset suffixes.

`src/components/FactTimeFields.jsx` composes those calendars with the draft-only
Instant/Interval switch, shared by creation and ticket Details; its
`FactTimeFields.css` owns the switch layout.
`definitions/fact.rs` validates normalized interval bounds;
`service.rs` migrates and round-trips the optional end timestamp without
rewriting Markdown. Native layout and `hasm_visualizer/layoutCalculator.js`
expand interval events; shared 2D/3D renderers, row geometry and LINK resolution
retain their common ownership.

```

hasm-desktop/
├── src-tauri/                   # Rust Backend (Tauri Core Engine)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── tests/                   # Rust Integration Tests (Tauri Level)
│   │   ├── app_command_tests.rs
│   │   ├── model_command_tests.rs
│   │   ├── visualizer_tests.rs
│   │   └── entity_tests.rs
│   └── src/
│       ├── main.rs              # App entry point & Tauri builder
│       ├── lib.rs               # Library root & plugin setup
│       ├── commands/            # Tauri IPC Commands Facade Layer
│       │   ├── mod.rs
│       │   ├── app_commands.rs  # SEQ-01, SEQ-06
│       ├── hasm/splash_commands.rs # SEQ-01 splash window handoff (min. 5 s)
│       ├── hasm/model_commands.rs # SEQ-02 workspace lock and model load IPC
│       │   ├── visualizer_commands.rs # SEQ-03
│       │   └── entity_commands.rs    # SEQ-04, SEQ-05, SEQ-06
│       ├── domain/              # Core Domain Models & Invariants
│       │   ├── mod.rs
│       │   ├── models.rs        # HasmModel, Person, Experience, Fact, Link
│       │   ├── validation.rs    # Verifiable trait & EntityValidationError
│       │   └── errors.rs        # Unified Error Enums & Payloads
│       ├── repository/          # Data Access & Persistence Layer
│       │   ├── mod.rs
│       │   ├── sqlite_repo.rs   # SqliteRepository (hasm.db transactions)
│       │   └── storage_service.rs# FileStorageService (Folder existence & mtime)
│       └── services/            # Infrastructure & Process Services
│           ├── mod.rs
│           ├── markdown_runner.rs# Submodule Runner (hasm_markdown.exe verify/spawn)
│           └── layout_engine.rs # VisualizerLayoutEngine (3D Coordinate math)
│
├── tests/                       # E2E / Desktop Integration Tests (App Level)
│   ├── e2e/
│   │   ├── 01_app_launch.spec.js
│   │   ├── 02_model_loading.spec.js
│   │   ├── 03_visualizer.spec.js
│   │   ├── 04_entity_editing.spec.js
│   │   ├── 05_external_app.spec.js
│   │   ├── 06_error_recovery.spec.js
│   │   └── 07_global_navigation.spec.js
│   └── mocks/                   # Test fixtures & mock workspaces
│
└── src/                         # Frontend (React + JavaScript / JSX)
├── index.html
├── main.jsx                 # React root element & provider setups
├── App.jsx                  # Root router gate & Tauri window event listeners
├── assets/                  # Static assets (images, icons, styles)
├── components/              # Shared / Atomic UI Components
│   ├── common/              # Toast, Modal, Button, LoadingOverlay, GlobalNavbar
│   ├── visualizer/          # Three.js Canvas, ControlPanel, Tooltip
│   └── entity/              # TicketForm, MetaFields, RefreshButton
├── pages/                   # Page Components mapped to React Router
│   ├── AppBootGatePage.jsx       # Route: / (SEQ-01)
│   ├── SelectModelPage.jsx       # Route: /select (SEQ-02)
│   ├── LoadingModelPage.jsx      # Route: /loading-model (SEQ-02)
│   ├── VisualizerPage.jsx        # Route: /visualizer (SEQ-03)
│   ├── EntityDetailPage.jsx      # Route: /entity-detail/:entity_type/:entity_id (SEQ-04)
│   ├── ErrorAppPage.jsx          # Route: /error-app (SEQ-06)
│   ├── ErrorModelPage.jsx        # Route: /error-model (SEQ-06)
│   └── ErrorMarkdownPage.jsx     # Route: /error-markdown (SEQ-06)
├── routes/                  # React Router Configuration & Protection (Barrier 1)
│   ├── index.jsx            # Declarative Route definitions
│   └── ProtectedRoute.jsx   # Route Guard Wrapper (Model & Verification Enforcement)
├── hooks/                   # Custom React Hooks & Component Tests
│   ├── useTauriInvoke.js
│   ├── useTauriListen.js
│   ├── useWindowFocus.js
│   ├── useWindowCloseListener.js
│   ├── useThreeCanvas.js
│   └── **tests**/           # React Level Unit/Component Tests
│       ├── LoadingModelPage.test.jsx
│       ├── VisualizerPage.test.jsx
│       ├── EntityDetailPage.test.jsx
│       ├── ErrorPages.test.jsx
│       └── ProtectedRoute.test.jsx
├── services/                # IPC Call Wrappers & Mapper Services
│   ├── ipcBridge.js         # Centralized invoke() & listen() API calls
│   └── errorMapper.js       # Backend error code to UI message formatter
└── store/                   # Global State Management (Zustand / Context)
├── useWorkspaceStore.js # Active model path, isVerified, isReadOnly
├── useThemeStore.js     # Color palette selection (SEQ-07)
└── useAppConfigStore.js # App version, binary paths, UI settings

```

---

## Chapter 2: Rust Backend Mapping (`src-tauri/src/`)

### Chapter 2.1: Entry Point & Application Lifecycle (`main.rs`, `lib.rs`)

* **`main.rs`**
  * `main()`: Desktop entry point. Invokes `lib::run()`.
* **`lib.rs`**
  * `run()`: Initializes Tauri builder, configures plugins, attaches setup hooks, registers commands, and boots application.
  * Manages `SplashState` (process launch instant) and starts the splash fallback timer in `setup` ([SEQ-01](./10-SEQ-01_AppLaunch_AppValidation.md)).
  * `setup_app_environment(app: &mut App)`: Sets up thread-safe global state containers (`HasmModelHandle`, `WorkspaceLockState`).
  * `register_window_events(window: &Window)`: Attaches listener for `tauri://close-requested` event to run `release_workspace_lock` before exit ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md)).

---

### Chapter 2.2: App Commands (`src-tauri/src/commands/app_commands.rs`)

* `validate_hasm_markdown_app() -> Result<(), AppValidationError>`: Checks packaged `hasm_markdown.exe` existence ([SEQ-01](./10-SEQ-01_AppLaunch_AppValidation.md)).
* `validate_app_version() -> Result<AppVersionResponse, AppValidationError>`: Inspects package version and parses CLI arguments for `--path` ([SEQ-01](./10-SEQ-01_AppLaunch_AppValidation.md)).
* `validate_hasm_folder_path(path: String) -> Result<(), AppValidationError>`: Validates folder path existence on disk ([SEQ-01](./10-SEQ-01_AppLaunch_AppValidation.md)).
* `reboot_app(retain_path: Option<String>) -> Result<(), AppLaunchError>`: Spawns a new app instance carrying `--path {retain_path}` argument and terminates current process ([SEQ-06](./15-SEQ-06_Error_Fallback.md)).
* `exit_app() -> Result<(), AppLaunchError>`: Terminates current desktop process cleanly ([SEQ-06](./15-SEQ-06_Error_Fallback.md)).

### Chapter 2.2.1: Splash Commands (`src-tauri/src/hasm/splash_commands.rs`)

* `complete_app_launch(outcome: String) -> u64`: Called once by `AppBootGatePage` when SEQ-01 boot reaches a terminal route. Shows `main` and closes `splashscreen` after `MIN_SPLASH_DURATION` (5 s from launch) has elapsed; returns the remaining delay in ms. Repeated calls are ignored ([SEQ-01](./10-SEQ-01_AppLaunch_AppValidation.md)).
* `start_splash_fallback(app)`: Hands off after `SPLASH_FALLBACK_TIMEOUT` (30 s) when boot completion is never reported.
* `SPLASH_HANDOFF_EVENT` (`hasm://splash-handoff`): Emitted once with the handoff reason after `main` is shown.
* Splash assets are generated by `hasm_logo/scripts/generate_splash.py` (HASM family only) and copied to `public/splash/` by `scripts/sync-splash.mjs`; the window definition lives in `src-tauri/tauri.conf.json`.

---

### Chapter 2.3: Model Commands (`src-tauri/src/hasm/model_commands.rs`)

* `check_workspace_lock(path: String) -> Result<LockStatus, String>`: Inspects `.hasm/lock`, checks the OS process table for `holder_pid`, performs stale lock recovery if dead, and returns lock/read-only status ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md)).
* `release_workspace_lock(path: String) -> Result<(), String>`: Deletes `.hasm/lock` file for the current workspace ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md)).
* `load_hasm_model_db(app_handle: AppHandle, path: String) -> Result<ModelDatabase, String>`: Loads the existing populated workspace database and streams deterministic `model-load-progress` milestones for PERSON, EXPERIENCE, FACT, and LINK ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md)).
* `verify_hasm_storage(app_handle: AppHandle, path: String, model: ModelDatabase) -> Result<VerificationResult, String>`: Validates that every persisted entity description path resolves to a physical `main.md`, streams `model-verify-progress`, and rejects when a required file is missing ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md)).
* `switch_workspace_cleanly(current_model_path: String) -> Result<(), ModelLoadingError>`: Releases active workspace lock, flushes SQLite pools, and resets in-memory `HasmModel` to `None` before returning to `/select` ([SEQ-07](./16-SEQ-07_Others.md)).

---

### Chapter 2.4: Visualizer Commands (`src-tauri/src/commands/visualizer_commands.rs`)

* `compute_visualizer_layout(app_handle: AppHandle, filter: LayoutFilterRequest) -> Result<RenderPayload, VisualizerError>`: Spawns background worker thread (`tokio::task::spawn_blocking`), validates `is_verified == true`, calculates 3D coordinates based on `TimeScaleMode`, streams progress via `visualizer-layout-progress`, and returns render payload ([SEQ-03](./12-SEQ-03_Visualizer.md)).

---

### Chapter 2.5: Entity Commands (`src-tauri/src/commands/entity_commands.rs`)

* `load_entity_detail(entity_type: String, entity_id: Uuid) -> Result<EntityDetailPayload, EntityEditorError>`: Fetches entity metadata from Rust memory, computes dynamic timeout based on `main.md` file size, and runs `hasm_markdown.exe verify` ([SEQ-04](./13-SEQ-04_Entity_Editing.md)).
* `save_entity_metadata(entity_type: String, entity_id: Uuid, payload: SaveEntityMetadataRequest) -> Result<SaveResult, EntityEditorError>`: Instantiates domain entity, executes `entity.verify()`, persists to SQLite within a 5,000ms transaction timeout (`ROLLBACK` on error), and invalidates `is_verified = false` ([SEQ-04](./13-SEQ-04_Entity_Editing.md)).
* `check_entity_mtime(entity_type: String, entity_id: Uuid, last_loaded_mtime_ms: u64) -> Result<CheckMtimePayload, EntityEditorError>`: Fast file metadata inspection (<10ms) returning `is_modified` and `is_deleted` booleans ([SEQ-04](./13-SEQ-04_Entity_Editing.md)).
* `reload_entity_markdown(entity_type: String, entity_id: Uuid) -> Result<ReloadMarkdownPayload, EntityEditorError>`: Re-verifies syntax with `hasm_markdown.exe` using dynamic timeouts and reloads raw markdown body ([SEQ-04](./13-SEQ-04_Entity_Editing.md)).
* `launch_external_markdown_app(entity_type: String, entity_id: Uuid) -> Result<LaunchExternalAppPayload, ExternalEditorError>`: Verifies directory and binary existence, then spawns detached `hasm_markdown.exe` child process ([SEQ-05](./14-SEQ-05_Edit_on_HASM_Markdown.md)).
* `repair_missing_entity_folders(workspace_path: String, missing_entities: Vec<(EntityType, Uuid)>) -> Result<RepairResult, ModelLoadingError>`: Re-creates missing UUID directories, writes default `main.md` templates, and creates `assets/` subdirectories ([SEQ-06](./15-SEQ-06_Error_Fallback.md)).

---

## Chapter 3: Rust Domain & Infrastructure Layer (`src-tauri/src/`)

### Chapter 3.1: Domain Models (`src-tauri/src/domain/models.rs`)

* `HasmModel::new(local_path: PathBuf) -> Self`: Constructor.
* `HasmModel::add_person(&mut self, person: Person)`: Appends Person entity.
* `HasmModel::add_experience(&mut self, experience: Experience)`: Appends Experience entity.
* `HasmModel::add_fact(&mut self, fact: Fact)`: Appends Fact entity.
* `HasmModel::add_link(&mut self, link: Link)`: Appends Link entity.
* `HasmModel::verify_storage(&self) -> VerificationResult`: Scans filesystem to confirm existence of `{UUID}/main.md` directories and identifies unreferenced folders.
* `HasmModel::verify_domain_rules(&self) -> Vec<(EntityType, Uuid, EntityValidationError)>`: Runs `.verify()` on all loaded domain instances.
* `HasmModel::set_verified(&mut self, status: bool)`: Updates internal `is_verified` flag.

---

### Chapter 3.2: Domain Validation (`src-tauri/src/domain/validation.rs`)

* `Verifiable::verify(&self) -> Result<(), EntityValidationError>`: Trait definition.
* `Person::verify(&self)`: Validates non-empty name and security level ($0 \le \text{level} \le 5$).
* `Experience::verify(&self)`: Validates non-empty name and security level.
* `Fact::verify(&self)`: Validates non-empty name, security level, and time constraint ($t_{\text{start}} \le t_{\text{end}}$).
* `Link::verify(&self)`: Validates non-empty link type, security level, and self-loop prohibition (`source_id != target_id`).

---

### Chapter 3.3: Error Definitions (`src-tauri/src/domain/errors.rs`)

* `EntityValidationError`: Enum representing domain rule violations (`EmptyName`, `TimeInversion`, `SelfLoopLink`, `InvalidSecurityLevel`).
* `AppValidationError`, `ModelLoadingError`, `VisualizerError`, `EntityEditorError`, `ExternalEditorError`: IPC error response structures with JSON serialization support.

---

### Chapter 3.4: Database Repository (`src-tauri/src/repository/sqlite_repo.rs`)

* `SqliteRepository::open_db(path: &Path) -> Result<SqlitePool, DbError>`: Establishes SQLite pool and runs schema integrity checks.
* `SqliteRepository::load_all_records(pool: &SqlitePool) -> Result<RawDbRecords, DbError>`: Fetches records from `PERSON`, `EXPERIENCE`, `FACT`, `LINK`, and junction tables (`EXPERIENCE_TREE`, `FACT_EXPERIENCE`, `LINK_RELATION`).
* `SqliteRepository::save_entity_metadata_transaction(pool: &SqlitePool, entity_type: &str, entity_id: Uuid, payload: &SaveEntityMetadataRequest) -> Result<(), DbError>`: Executes explicit `BEGIN`, UPDATE query, and `COMMIT` within a 5,000ms timeout with `ROLLBACK` fallback.

---

### Chapter 3.5: Storage Service (`src-tauri/src/repository/storage_service.rs`)

* `FileStorageService::get_mtime(path: &Path) -> Result<u64, FsError>`: Returns UNIX epoch timestamp in milliseconds.
* `FileStorageService::check_directory_exists(path: &Path) -> bool`: Directory verification.
* `FileStorageService::create_entity_folder_structure(base_path: &Path, entity_type: EntityType, id: Uuid) -> Result<(), FsError>`: Creates `{UUID}/` folder, default `main.md`, and `assets/` subdirectory.

---

### Chapter 3.6: Markdown Process Runner (`src-tauri/src/services/markdown_runner.rs`)

* `MarkdownSubmoduleRunner::calculate_dynamic_timeout(file_size_kb: u64) -> u64`: Calculates $\min(3000 + \lfloor \text{SizeKB} / 100 \rfloor \times 1000, 15000)\text{ ms}$.
* `MarkdownSubmoduleRunner::verify_markdown_syntax(target_dir: &Path, timeout_ms: u64) -> Result<String, MarkdownError>`: Spawns `hasm_markdown.exe verify` child process with hard timeout and captures stdout/stderr.
* `MarkdownSubmoduleRunner::spawn_external_app(target_dir: &Path) -> Result<u32, ExternalEditorError>`: Spawns detached `hasm_markdown.exe` process ([SEQ-05](./14-SEQ-05_Edit_on_HASM_Markdown.md)).

---

### Chapter 3.7: Visualizer Layout Engine (`src-tauri/src/services/layout_engine.rs`)

* `VisualizerLayoutEngine::compute_3d_coordinates(model: &HasmModel, filter: &LayoutFilterRequest, progress_callback: impl Fn(usize, usize, f32, &str)) -> RenderPayload`:
  * `filter_entities()`: Filters entities by time range and security level.
  * `calculate_branch_xy_positions()`: Positions `EXPERIENCE` parallel lines on XY plane.
  * `calculate_fact_z_positions()`: Calculates Z-coordinates based on `Linear`, `Logarithmic`, or `SequentialIndex` formulas.
  * `generate_relationship_splines()`: Generates 3D connecting splines for `LINK` entities.

---

## Chapter 4: React Layer & Route Protection (`src/`)

### Chapter 4.1: Route Protection Guard - Barrier 1 (`src/routes/ProtectedRoute.jsx`)

* **`ProtectedRoute.jsx` (First Line of Defense / Route Guard Wrapper)**
  * **Role & Responsibility:** Wraps protected application pages (`/visualizer`, `/entity-detail/...`) inside `src/routes/index.jsx`. Intercepts direct URL navigation attempts, DevTools route manipulations, or improper state transitions prior to mounting page components or firing IPC calls to Rust ([SEQ-07](./16-SEQ-07_Others.md)).
  * `ProtectedRoute({ children, requireVerified = true })`:
    1. **Unloaded Model Interception:** Checks `activeModelPath` and `isModelLoaded` from `useWorkspaceStore`. If no HASM workspace is selected or loaded, it immediately redirects to `/select` using `<Navigate replace to="/select"/>` and passes `redirectReason` / `redirectType` in `location.state`.
    2. **Unverified Model Interception:** If `requireVerified === true` and `isVerified === false`, it redirects to `/loading-model` passing `{ returnTo: location.pathname, redirectReason, redirectType }` in router state to trigger re-verification ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md)).
    3. **Authorized Render:** Renders `children` page component only when all prerequisite workspace states are satisfied.

---

### Chapter 4.2: Route Configuration (`src/routes/index.jsx`)

* **`index.jsx`**
  * Defines declarative React Router mappings. Wraps operational views (`VisualizerPage`, `EntityDetailPage`) with `<ProtectedRoute>`, ensuring unauthenticated/unloaded requests are bounced back to `/select`. Catch-all fallback (`path="*"`) redirects unknown routes directly to `/select` passing a notification message ([SEQ-07](./16-SEQ-07_Others.md)).

---

### Chapter 4.3: IPC Bridge & Mappers (`src/services/`)

* **`src/services/ipcBridge.js`**
  * `validateHasmApp()`: Invokes `validate_hasm_app`.
  * `validateAppVersion()`: Invokes `validate_app_version`.
  * `validateHasmFolderPath(path)`: Invokes `validate_hasm_folder_path`.
  * `checkWorkspaceLock(path)`: Invokes `check_workspace_lock`.
  * `releaseWorkspaceLock(path)`: Invokes `release_workspace_lock`.
  * `loadHasmModelDb(path)`: Invokes `load_hasm_model_db`.
  * `verifyHasmStorage(model)`: Invokes `verify_hasm_storage`.
  * `switchWorkspaceCleanly(currentModelPath)`: Invokes `switch_workspace_cleanly` ([SEQ-07](./16-SEQ-07_Others.md)).
  * `computeVisualizerLayout(filter)`: Invokes `compute_visualizer_layout`.
  * `loadEntityDetail(entityType, entityId)`: Invokes `load_entity_detail`.
  * `saveEntityMetadata(entityType, entityId, payload)`: Invokes `save_entity_metadata`.
  * `checkEntityMtime(entityType, entityId, lastMtimeMs)`: Invokes `check_entity_mtime`.
  * `reloadEntityMarkdown(entityType, entityId)`: Invokes `reload_entity_markdown`.
  * `launchExternalMarkdownApp(entityType, entityId)`: Invokes `launch_external_markdown_app`.
  * `repairMissingEntityFolders(workspacePath, missingEntities)`: Invokes `repair_missing_entity_folders`.
  * `rebootApp(retainPath)`: Invokes `reboot_app`.
  * `exitApp()`: Invokes `exit_app`.
* **`src/services/errorMapper.js`**
  * `mapBackendErrorToUserMessage(errorCode, rawMessage)`: Converts backend error codes (`ERR_TIME_INVERSION`, `ERR_MARKDOWN_TIMEOUT`, etc.) into localized UI messages.

---

### Chapter 4.4: Custom React Hooks (`src/hooks/`)

* **`useTauriInvoke.js`**
  * `useTauriInvoke(commandName, hardTimeoutMs)`: Custom hook encapsulating IPC execution with frontend timeout protection.
* **`useTauriListen.js`**
  * `useTauriListen(eventName, onEvent, watchdogThresholdMs, onTimeout)`: Listens to Tauri `emit` streams (`model-load-progress`, `model-verify-progress`, `visualizer-layout-progress`), updates progress UI, and triggers Watchdog timeouts if streaming stalls.
* **`useWindowFocus.js`**
  * `useWindowFocus(onFocusCallback)`: Attaches window `focus` event listener to run non-blocking `check_entity_mtime` checks ([SEQ-04](./13-SEQ-04_Entity_Editing.md) Ch. 5).
* **`useWindowCloseListener.js`**
  * `useWindowCloseListener(activeModelPath, isReadOnly)`: Intercepts `tauri://close-requested` and invokes `releaseWorkspaceLock` before window termination ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md) Ch. 2).
* **`useThreeCanvas.js`**
  * `useThreeCanvas(containerRef, renderPayload, onNodeClick, onNodeHover, selectedPalette)`: Instantiates Three.js WebGLRenderer, PerspectiveCamera, Scene, OrbitControls, lighting, mesh geometries, raycasting, and dynamic material color updates ([SEQ-07](./16-SEQ-07_Others.md)).

---

### Chapter 4.5: State Stores (`src/store/`)

* **`useWorkspaceStore.js`**
  * State container managing `activeModelPath`, `isModelLoaded`, `isVerified` (synced with Rust backend), and `isReadOnly`.
* **`useThemeStore.js`**
  * State container managing active color palette (`primary`, `secondary`, `accent`) and applying root CSS variables ([SEQ-07](./16-SEQ-07_Others.md)).
* **`useAppConfigStore.js`**
  * State container managing `appConfig` (`version`, `hasmMarkdownBinPath`, etc.).

---

## Chapter 5: React Pages & UI Components (`src/pages/`, `src/components/`)

### Chapter 5.1: Router Pages (`src/pages/`)

* **`AppBootGatePage.jsx` (`/`)**
  * Runs `validateHasmApp()` and `validateAppVersion()`.
  * Directs flow to `/select` if no CLI path provided, or `/loading-model` if valid path present ([SEQ-01](./10-SEQ-01_AppLaunch_AppValidation.md)).
  * Navigates to `/error-app` on boot failure ([SEQ-06](./15-SEQ-06_Error_Fallback.md)).
* **`SelectModelPage.jsx` (`/select`)**
  * Form input, persisted verified workspace candidates, and native folder picker for selecting a workspace directory. `features/hasm/recentWorkspaces.js` owns history storage.
  * Runs debounced `validateHasmFolderPath(inputPath)`.
  * Displays Toast popup if navigated via `location.state.redirectReason` and clears state ([SEQ-07](./16-SEQ-07_Others.md)).
  * Submits path to navigate to `/loading-model` ([SEQ-01](./10-SEQ-01_AppLaunch_AppValidation.md)).
* **`LoadingModelPage.jsx` (`/loading-model`)**
  * Initial opens show a four-stage stepper and optional detail bars. Same-model visualizer returns show only a loading indicator and navigate automatically after re-verification.
  * Displays Info Toast popup if navigated via `location.state.redirectReason` and clears state ([SEQ-07](./16-SEQ-07_Others.md)).
  * Executes `checkWorkspaceLock(path)`. Renders toast on stale lock auto-recovery.
  * Executes `loadHasmModelDb(path)` monitored by 10,000ms Watchdog Timer.
  * Executes `verifyHasmStorage(model)` monitored by 10,000ms Watchdog Timer.
  * Offers Go to visualization after successful verification, preserving the model/read-only/warning context; empty models continue to initialization and failures to `/error-model` ([SEQ-02](./11-SEQ-02_HASM_Model_Load.md)).
* **`VisualizerPage.jsx` (`/visualizer`)**
  * Wrapped in `<ProtectedRoute requireVerified={true}>`.
  * Hosts the reusable `src/hasm_visualizer` package (`HasmVisualizerComponent`) rather than owning a Three.js scene of its own ([REQ-03-RULE-014](../req/12-REQ-03_Visualizer.md)).
  * Calls `computeVisualizerLayout(filter)` using `useTauriListen` for progress overlay.
  * Renders Three.js canvas via `useThreeCanvas`.
  * Provides filter controls (`Linear`, `Logarithmic`, `SequentialIndex`), PERSON/EXPERIENCE scope selection, and handles node click navigation ([SEQ-03](./12-SEQ-03_Visualizer.md)).
* **`EntityDetailPage.jsx` (`/entity-detail/:entity_type/:entity_id`)**
  * Wrapped in `<ProtectedRoute requireVerified={true}>`.
  * Owns in-memory English/Japanese and Small/Medium/Large display preferences; uses `features/entityTicket/ticketLanguage.js` for ticket-local interface translations without changing Markdown, metadata, or IPC.
  * Loads ticket metadata and markdown via `loadEntityDetail`.
  * Handles metadata field changes, "Save" (`saveEntityMetadata`), and "Cancel" modals ([SEQ-04](./13-SEQ-04_Entity_Editing.md)).
  * Invokes `launchExternalMarkdownApp` on "Edit Markdown in HASM App" click ([SEQ-05](./14-SEQ-05_Edit_on_HASM_Markdown.md)).
  * Uses `useWindowFocus` to highlight "Refresh Markdown" button in Amber (modified) or Red (deleted) ([SEQ-04](./13-SEQ-04_Entity_Editing.md) Ch. 5).
  * Handles manual refresh via `reloadEntityMarkdown`.
* **`ErrorAppPage.jsx` (`/error-app`)**
  * Displays system error context.
  * Provides "Retry Validation", "Reboot Application" (`rebootApp` with path retention), and "Exit Application" (`exitApp`) buttons ([SEQ-06](./15-SEQ-06_Error_Fallback.md)).
* **`ErrorModelPage.jsx` (`/error-model`)**
  * Displays workspace error context and formatted list of appended error reasons (`missing_entities`, `domain_validation_errors`).
  * Provides "Create Missing Folders" button calling `repairMissingEntityFolders`, "Retry Loading Model", and "Select Another Model" buttons ([SEQ-06](./15-SEQ-06_Error_Fallback.md)).
* **`ErrorMarkdownPage.jsx` (`/error-markdown`)**
  * Displays markdown syntax error context and parser `stderr` output.
  * Provides "Fix in HASM Markdown App" (`launchExternalMarkdownApp`), "Retry Validation" (`reloadEntityMarkdown`), and "Back to Visualizer" buttons ([SEQ-06](./15-SEQ-06_Error_Fallback.md)).

---

### Chapter 5.2: UI Components (`src/components/`)

* **`common/GlobalNavbar.jsx`**: Persistent top navigation bar displaying active HASM path, lock badge, theme selector dropdown, and "Switch Model" button calling `switchWorkspaceCleanly` ([SEQ-07](./16-SEQ-07_Others.md)).
* **`common/Toast.jsx`**: Renders temporary notifications (Info, Success, Amber Warning, Red Error).
* **`common/Modal.jsx`**: Modal dialog for edit cancellations, workspace switching confirmations, or repair confirmations.
* **`common/ProgressBar.jsx`**: Animated progress bar driven by `ProgressPayload`.
* **`visualizer/ThreeCanvas.jsx`**: WebGL canvas container element for Three.js viewport.
* **`visualizer/Tooltip.jsx`**: Floating 2D tooltip component displaying entity metadata on mesh hover.
* **`visualizer/ControlPanel.jsx`**: Filter control panel for `TimeScaleMode`, security level, and time sliders.

#### Reusable Visualizer Package (`src/hasm_visualizer/`)

Self-contained and portable: copying this folder alongside `src/hasm_color_pattern` and `src/hasm_logger` reproduces the same visualizer in another repository. It is the single owner of the graph surface; no duplicate implementation is kept under `src/features/`.

* **`HasmVisualizerComponent.jsx`**: Toolbar, PERSON/EXPERIENCE scope selection, 2D/3D switching, scene lifecycle, and render budgeting. Runs standalone over the bundled sample packages, or over a host model when given `model` and `computeLayout` props.
* **`modelScope.js`**: `scopeModel`, `listPersonOptions`, `listExperienceOptions`, and `countModelEntities`. Reads both camelCase (Tauri) and snake_case (sample) entity shapes.
* **`threeCommitGraph.js` / `twoCommitGraph.js`**: Three.js 3D and 2D scene ownership, node interaction, and `limitRenderedNodes` render budgeting.
* **`layoutCalculator.js`**: Client-side layout kept in parity with the Rust `calculate_layout`, used when no Tauri backend is available.
* **`layoutFilter.js`**, **`graph2DLayout.js`**, **`sampleModels.js`**, **`visualizer-design.css`**: Filter state, 2D row/lane math, bundled demo packages, and theme-variable styling.
* **`src/features/entityTicket/TicketForm.jsx`**: Ticket summary and external URL-array metadata form.
* **`src/features/entityTicket/ExternalLinksEditor.jsx`** and its co-located CSS: Shared URL-array editor and ticket display; HTTP(S) validation, async Tauri favicon lookup with local site-icon fallback, accessible controls, and OS browser opener error reporting.
* **`src-tauri/src/hasm/external_favicon_commands.rs`**: Bounded HTTP(S) page/icon retrieval, same-origin `rel=icon` parsing and redirects, public-address validation, Google hostname-only fallback, and data-URI response for ticket icons.
* **`src-tauri/src/hasm/service.rs`**: The shared `ensure_schema` initializer owns additive external URL column migration for both model loading and workspace creation. Typed getters/saves and whole-model persistence carry `link` separately from graph IDs.
* **`entity/RefreshButton.jsx`**: Dynamic refresh button component supporting normal, Amber pulsing, and Red danger visual states.

---

## Chapter 6: Test Script Architecture

* **`test/navigation-robustness.test.jsx`**: Cross-page SEQ-02/03/04 navigation
  regression using actual pages, protected routes, and JS IPC wrappers with
  controlled native transport, fake timers, and StrictMode replay. Run with
  `npm run test:robustness`; the dedicated CI step is capped at three minutes.
* **`src-tauri/tests/entity_editor_commands_ipc.rs`**:
  `entity_editor_commands_navigation_robustness` dispatches actual native
  load/verify/layout/ticket/save commands over a temporary populated SQLite
  package, repeating all four entity types without network or GPU dependencies.
  Runtime-generic Tauri `AppHandle<R>` signatures permit mock-runtime testing
  without changing serialized production IPC contracts.

### Chapter 6.1: Desktop Integration Tests (`tests/e2e/`)

* **`01_app_launch.spec.js`**: Validates `SEQ-01` boot checks and path selection flows.
* **`02_model_loading.spec.js`**: Validates `SEQ-02` lock creation, stale lock auto-recovery, window close lock release, and DB load progress streaming.
* **`03_visualizer.spec.js`**: Validates `SEQ-03` state guards, 3D timeline rendering across `TimeScaleMode` options, raycasting tooltips, and node clicks.
* **`04_entity_editing.spec.js`**: Validates `SEQ-04` ticket loading, domain validations, SQLite 5,000ms transactions, and window focus `mtime` detection.
* **`05_external_app.spec.js`**: Validates `SEQ-05` detached child process spawning of `hasm_markdown.exe` with 5,000ms spawn timeouts.
* **`06_error_recovery.spec.js`**: Validates `SEQ-06` path-retaining reboots and `repair_missing_entity_folders` directory auto-repairs.
* **`07_global_navigation.spec.js`**: Validates `SEQ-07` clean workspace switching via `switch_workspace_cleanly`, theme color changes, and status navbar updates.

---

### Chapter 6.2: React Unit Tests (`src/**/__tests__/`)

* **`src/routes/__tests__/ProtectedRoute.test.jsx`**: Validates route guard behavior (Barrier 1). Tests that accessing protected routes directly without an active model redirects to `/select` carrying redirection reasons, and accessing while unverified redirects to `/loading-model`.
* **`src/pages/__tests__/LoadingModelPage.test.jsx`**: Tests progress event handling, Watchdog timeouts, and stale lock toast displays.
* **`src/pages/__tests__/VisualizerPage.test.jsx`**: Tests filter mode changes, layout progress overlays, and fallback timeouts.
* **`src/pages/__tests__/EntityDetailPage.test.jsx`**: Tests form dirty checking, unsaved changes modals, and Amber/Red refresh button visual transitions.
* **`src/pages/__tests__/ErrorPages.test.jsx`**: Tests error context rendering, appended cause list formatting, and repair button state triggers.

---

### Chapter 6.3: Rust Cargo Integration Tests (`src-tauri/tests/`)

The implemented SEQ-04 native dispatch test lives in
`src-tauri/tests/entity_editor_commands_ipc.rs`. It uses Tauri's test feature and
mock runtime to exercise real generated command handlers and serialization,
not merely direct service calls. The library exports the `hasm` module for this
integration harness. `src-tauri/build.rs` embeds the Windows v6 Common Controls
manifest in MSVC integration-test targets so linked dialog entry points remain
available without duplicating the desktop executable's Tauri-owned manifest.

* **`src-tauri/tests/app_command_tests.rs`**: Tests `reboot_app` `--path` CLI argument passing and app validation commands.
* **`src-tauri/tests/model_command_tests.rs`**: Tests `check_workspace_lock`, dead PID detection, stale lock cleanup, `release_workspace_lock`, and `switch_workspace_cleanly`.
* **`src-tauri/tests/visualizer_tests.rs`**: Tests background worker thread execution, chunked progress event emissions, and Z-axis coordinate math.
* **`src-tauri/tests/entity_tests.rs`**: Tests `entity.verify()` domain invariants, SQLite transaction rollbacks, and `repair_missing_entity_folders` directory creations.