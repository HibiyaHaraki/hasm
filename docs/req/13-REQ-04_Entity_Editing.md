# REQ-04: Entity MetaData Editing & Saving (Formal Specification)

This specification defines the functional, data, time constraint, and validation requirements for loading, modifying, persisting, checking external modification/deletion timestamps, refreshing Markdown, and navigating entity metadata (PERSON, EXPERIENCE, FACT, LINK) under `SEQ-04`.

---

## 1. System Invariants & Core Rules

Form typography, icon spacing, and add/remove affordances follow the shared
[HASM form and inline-action policy](../design-policy.md) across creation and
ticket editing. These presentation conventions do not alter serialized data.

* **[REQ-04-RULE-032] Entity Type Icons:** Ticket identities, graph type labels, preview identities, resolved relationship references and LINK endpoint groups MUST use the shared entity logos instead of visible standalone type names. Icons MUST inherit the surrounding foreground color and expose their type to assistive technology; action and selector names MUST remain accessible and localized. Unknown references MUST retain their explicit unavailable text without a fabricated type icon. UUIDs, navigation, editing guards and serialized data MUST remain unchanged.

* **[REQ-04-RULE-031] Instant and Interval FACT Timing:** FACT creation and Details editing MUST offer **Instant** and **Interval** using an accessible two-state switch, not a dropdown. Instant MUST disable the end-date calendar and copy the complete start value (including time/offset) into the submitted end value. Interval MUST enable both calendars and reject missing, invalid, equal, or reversed bounds visibly before submission; native persistence MUST reject malformed or reversed interval bounds independently. The mode MUST be draft-only, derived on reopening from timestamp equality, with no persisted mode flag. `occurredAt` remains the start; the approved backward-compatible `endTime` string is the only added FACT field, backed by an idempotent additive SQLite `end_time TEXT NOT NULL DEFAULT ''` migration. Missing/empty legacy ends MUST mean Instant and deserialize without failure; saving such an Instant MUST write equal bounds. Existing fields, UUIDs, relationships, and creation request shapes MUST remain unchanged. Reading mode MUST display an interval's end; selecting dates MUST retain existing timestamp suffixes and ticket localization. Cancel and failed saves MUST preserve the existing section-edit lifecycle. Timing saves MUST remain metadata-only and MUST NOT rewrite Markdown.

* **[REQ-04-RULE-030] FACT / EXPERIENCE Conversion:** Verified, writable FACT and EXPERIENCE tickets MUST offer a separately confirmed conversion to the other type, outside active editing or persistence. Keeping the original MUST create a new UUID and leave its row and folder unchanged; related LINK endpoint lists MUST additionally include the new UUID. Archiving the original MUST retain its UUID for the converted entity, preserving LINK connections, while preserving the entire original folder and database row in `.hasm/deleted/<operation-id>/`. Conversion MUST preserve the title, Markdown body, custom FrontMatter, assets, external URLs and explicit LINK IDs; only target Markdown identity changes. FACT EXPERIENCE memberships map to EXPERIENCE parents, and EXPERIENCE parents map to FACT memberships using the existing searchable badge picker. A FACT's first PERSON is the initial optional EXPERIENCE owner, subject to review; an EXPERIENCE's non-nil owner maps to FACT people. The new FACT may have an optional calendar occurrence date. Incompatible metadata MUST remain recoverable in the original or archive. An EXPERIENCE with dependent FACTs, child parent references or direct PERSON ownership MUST only permit keeping the original; the backend MUST recheck this restriction. Invalid source metadata, missing folders/references, stale Markdown, duplicate choices, invalid dates, foreign workspace locks and SQL/filesystem failures MUST be explicit and prevent partial conversion. Folder staging and row/LINK changes MUST be recoverable before synchronization, without changing existing entity schemas or deletion-journal compatibility. Cancel MUST NOT invoke conversion; overlapping operations and late abandoned-ticket responses MUST be blocked. Success MUST reload and re-verify the workspace before offering the converted ticket or visualization.

* **[REQ-04-RULE-028] Confirmed Entity Deletion:** EXPERIENCE, FACT and LINK tickets MUST offer deletion only for a verified, writable workspace and outside active editing or persistence. PERSON deletion MUST NOT be offered or accepted. Every deletion MUST require explicit confirmation; cancel MUST not invoke deletion. Related LINKs are the union of the target's explicit LINK IDs and LINK endpoint references. For each related LINK of an EXPERIENCE or FACT, the user MUST be able to choose deletion or retention. Retained LINKs MUST lose deleted endpoints and keep their remaining endpoints. Deleting a LINK MUST also remove its references from other entities and LINK endpoints. Missing LINK references, stale choices, duplicate choices and storage/IPC failures MUST block deletion with an explicit error.
* **[REQ-04-RULE-029] EXPERIENCE Reassignment and Archive:** Every FACT containing a deleted EXPERIENCE MUST lose that placement. A replacement EXPERIENCE MUST be selected when any affected FACT has no other existing EXPERIENCE; otherwise it is optional. When selected, the replacement is added to every affected FACT while existing placements remain. Each child EXPERIENCE MUST receive a selected existing replacement parent; the complete resulting hierarchy MUST NOT introduce a cycle. The backend MUST recheck all affected FACTs, children, LINK choices, workspace lock and candidate IDs against current storage before committing. Deletion MUST archive each deleted entity folder and its original database row under `.hasm/deleted/<operation-id>/`, not permanently erase Markdown or assets. Database changes MUST be transactional; archive operations interrupted by process termination MUST be recovered before folder synchronization. The archive preserves metadata and files but does not provide an automatic restore UI. Success MUST reload and re-verify the updated workspace before visualization, or route an empty workspace to initialization.

The FACT hover and SequentialIndex title badges also follow the EXPERIENCE
navigation rules: badge links open the specific EXPERIENCE using the existing
graph selection callback and become plain text while navigation is disabled.
The visual styling follows the EXPERIENCE
badge requirements in [REQ-03](./12-REQ-03_Visualizer.md): exact hovered-line
identity, representative direct table placement, matching line colors and
contrast-safe text. Main visualizer settings remain workspace route context
through ticket saves and re-verification.

* **[REQ-04-RULE-025] Sequential Detail Graph and FACT Titles:** Detail graphs MUST use the shared 2D renderer with `SequentialIndex` layout and an adjacent newest-first FACT title/date table. Each row MUST display its FACT title and occurrence in separate single-line columns. The occurrence MUST show its date and local time when present, preserving date-only values and showing missing or invalid values; the full localized value with time zone and original value MUST remain available when compact display is used. Reflections MUST share one title row per FACT UUID. Only the title matching the addressed FACT type and UUID MUST be bold, including while editing; other titles MUST remain regular. Graph and title rows MUST share row geometry and vertical scrolling, with clamped graph wheel input. Lanes MUST fit the available panel width without horizontal scrolling; the accessible graph entity list remains available when lanes become narrow. Titles MUST preserve typed-ticket navigation guards and workspace context. Display changes MUST preserve bold identity and MUST NOT request another layout.

* **[REQ-04-RULE-024] Current Graph Entity Emphasis:** The detail graph MUST persistently emphasize the addressed FACT markers (including reflections), EXPERIENCE timeline, or LINK endpoint-connected segments using the shared highlight API. PERSON tickets MUST emphasize their retained EXPERIENCE timelines instead of inventing PERSON nodes. Hover MUST retain current-entity emphasis and pointer leave MUST restore it. Theme/language redraws and disabled navigation MUST preserve emphasis without new layout invokes. A bold current-entity caption and list row MUST identify the addressed entity, including empty timelines; its navigable list entry MUST expose `aria-current="page"`.

* **[REQ-04-RULE-023] Entity Extended Commit Graph:** Every loaded PERSON, EXPERIENCE, FACT and LINK ticket MUST end with a compact, theme-aware graph using `hasm_visualizer`. Extraction MUST retain the relationships specified in [SEQ-04](../arch/13-SEQ-04_Entity_Editing.md#compact-entity-extended-commit-graph), including all FACT placements and ancestor reflections, adjacent timeline events, incoming/outgoing LINK endpoints, and recursively descended PERSON EXPERIENCEs. It MUST preserve serialized shapes, avoid mutating/reloading the workspace, terminate on cyclic ancestry, and exclude unrelated LINK expansion. Supporting latest FACTs MAY anchor otherwise unpopulated retained EXPERIENCE timelines. The graph MUST use the existing `compute_visualizer_layout` invoke and shared SVG renderer, stay 300px high with panel-local scrolling, and provide accessible typed navigation with full workspace context. Editing, persistence/refresh and unverified state MUST disable navigation. Missing-model states, layout/renderer errors, 10-second layout timeouts and warnings MUST be explicit; late results MUST NOT affect abandoned tickets, and renderer resources MUST be disposed. Display preference changes MUST NOT recalculate native layout.

* **[REQ-04-RULE-001] Read-Only Markdown Scope:** Metadata editing on the Entity Detail Page MUST ONLY modify metadata stored in SQLite (`hasm.db`). Direct file modifications to physical `main.md` files MUST NOT occur within this view during metadata save. Confirmed deletion archives whole entity folders as specified by `REQ-04-RULE-029`. Separately confirmed conversion writes the target identity and optionally archives the source as specified by `REQ-04-RULE-030`; it is not a metadata save.
* **[REQ-04-RULE-002] Dynamic Verification Timeout:** Markdown verification via `hasm_markdown.exe` MUST enforce a file-size-based dynamic timeout with a minimum of **3,000ms** and an upper safety cap of **15,000ms**.
* **[REQ-04-RULE-003] Atomic Database Transactions:** All metadata updates to SQLite (`hasm.db`) MUST be executed within an explicit database transaction (`BEGIN` / `COMMIT`) with a strict **5,000ms** hard timeout.
* **[REQ-04-RULE-004] Transaction Rollback Guarantee:** If a database transaction times out or encounters a SQL error, the system MUST execute a `ROLLBACK` and preserve the user's unpersisted input values in the React form state.
* **[REQ-04-RULE-005] Verification Invalidation on Save:** Upon successful metadata persistence to `hasm.db`, Rust MUST set the in-memory `HasmModel` flag `is_verified` to `false`.
* **[REQ-04-RULE-006] Domain Validation Pre-condition:** SQLite persistence MUST NOT execute if Rust domain validation (`entity.verify()`) fails.
* **[REQ-04-RULE-007] Non-Blocking Window Focus mtime Check:** Window focus events MUST execute a lightweight `mtime` and existence check (< 10ms execution) without locking the UI, triggering database calls, or invoking `hasm_markdown.exe`.
* **[REQ-04-RULE-008] Constant-Time Edit Invariant:** Loading and saving a single entity ticket MUST cost time independent of the number of entities in the package. Neither operation may scan the package's entity folders or rewrite unrelated rows.
* **[REQ-04-RULE-009] No Implicit Workspace Reload:** Saving an entity MUST NOT trigger a reload of the whole model. The frontend MUST patch its in-memory model instead of re-invoking `load_hasm_model_db`.
* **[REQ-04-RULE-010] Shared External URL Array:** PERSON, EXPERIENCE, FACT, and LINK MUST expose `link: string[]`, persisted as JSON in the entity's SQLite `link` column, independently of graph relationship IDs. Order and complete URL strings MUST round-trip through single-entity and whole-model read/save.
* **[REQ-04-RULE-011] Safe External References:** Each URL MUST be absolute HTTP(S), have a host, and contain neither credentials nor whitespace. Frontend and backend MUST reject invalid references explicitly. Non-array or malformed stored data MUST produce an error, not an empty-array fallback.
* **[REQ-04-RULE-012] External-Link Editing and Presentation:** All entity tickets MUST support adding, editing, removing, canceling, and opening multiple references; `[]` MUST clear all references. Failures MUST preserve input. For valid HTTP(S) links, the Rust backend MUST fetch the page HTML without credentials or a referrer, read a declared `rel=icon` only from the same origin, and return a bounded image data URI; it MAY fall back to that origin's `/favicon.ico`. If direct retrieval yields no icon, it MUST try Google's favicon service, sending only the original hostname, not the path, query, fragment, credentials, or port. Requests MUST use bounded time, redirects, and response sizes and reject non-public DNS/IP targets; rejected or unresolvable direct targets MUST NOT be sent to Google. Cross-origin redirects MUST be rejected except from Google's favicon endpoint to HTTPS `t[0-9].gstatic.com/faviconV2`. A missing or failed favicon MUST fall back to a local X, Google, Google Maps, or generic web icon classified by parsed hostname boundaries. Google's service may return a generic icon. Favicon loading MUST NOT block link editing or opening. Valid links MUST open in the OS browser through the Tauri opener plugin and display opener errors. Reading mode MUST keep each URL and its distinct Open action on the same row; while editing, each item MUST show only its editable URL and Remove control, without a duplicate URL preview. Favicon/logo spacing MUST remain visible, and long URLs MUST wrap.
* **[REQ-04-RULE-013] Ticket Lifetime Isolation:** Detail loads, Markdown refreshes, saves, external-editor launches, and focus checks MUST NOT update or navigate a page after its addressed ticket has been abandoned. Active focus-check failures MUST be logged and displayed explicitly. Returning without saving MUST reuse the verified route model; returning after saving MUST trigger SEQ-02 re-verification without losing workspace context.
* **[REQ-04-RULE-014] Rendered Markdown Preview:** Every entity ticket MUST display formatted read-only Markdown rather than raw source, including headings, emphasis, lists, quotes, tables, and fenced code. Raw HTML MUST be escaped and executable URL schemes MUST NOT become links. The preview MUST use the active theme and keep wide content within its panel. Edit and Refresh actions MUST be discoverable in the preview header. Refresh MUST update rendered content without discarding unsaved metadata. HTTP(S) links MUST use the OS opener with visible failures; unsupported destinations MUST display an explanation.
* **[REQ-04-RULE-015] Reader-First Presentation:** Initial tickets MUST display summary, typed details, external links, and rendered Markdown as readable content without mounting metadata editing forms or input/select/textarea controls. Language and text-size preference selects are permitted in the header without activating metadata editing. Save/Cancel MUST appear only after entering a metadata editor. Content triggers MUST look like reading text, support keyboard activation, and provide visible focus affordances.
* **[REQ-04-RULE-016] Explicit Section Editing:** Clicking summary, the explicit Edit details button beside the Details heading, or an external-link value MUST activate only that section's editor and reveal its form, Save and Cancel controls. Details values MUST NOT act as edit triggers. Only one metadata editor may be active; switching MUST NOT discard an active draft. Save MUST patch only that section using the existing typed save invoke, retain all other metadata/Markdown, and return to reading mode on success. Cancel/Escape MUST discard the draft without IPC. Blur MUST NOT save. Failures MUST preserve the editor/draft with explicit feedback. Duplicate saves and overlapping refresh/save MUST be prevented; Cancel MUST be disabled during persistence.
* **[REQ-04-RULE-017] Typed Detail Fields:** Detail editors MUST support PERSON birthday/death/graph links, EXPERIENCE owner/parent experiences/graph links, FACT occurrence/experiences/people/graph links, and LINK relationship type/related entities using their existing payload fields. FACT occurrence MUST remain ISO 8601 in storage and editing, and reading mode MUST show a localized long date or a localized date/time with the local time-zone abbreviation. Invalid stored values MUST remain visible. Comma-separated UUID input MUST serialize as UUID arrays, with `[]` for empty input; malformed UUIDs, empty required fields, and self-link endpoints MUST be rejected visibly. External-link values activate editing; a distinct Open action MUST open their HTTP(S) destination without activating an editor.
  EXPERIENCE relationship arrays MUST use the same searchable, removable-badge selector as creation: one field with removable badges and a dropdown whose first row is focused search, followed by filtered choices. Closing the dropdown MUST retain badges, and Escape MUST restore field-trigger focus without canceling the editor. The selector MUST retain unresolved IDs as explicitly unavailable selections and send unchanged UUID arrays through the existing save command.
  Birthday, date of death, and occurrence fields MUST use accessible native calendars without raw text inputs. Picking a date MUST preserve and disclose an existing time and timezone suffix; invalid stored text MUST remain visible as a warning and be preserved until replaced.
* **[REQ-04-RULE-018] Human-Readable Entity References:** Reading-mode owner, parent experience, people, experience, graph-link and LINK-endpoint fields MUST show entity titles rather than UUIDs. Graph-link references MUST be displayed as title bullets. LINK-ticket related entities MUST group titles as nested bullets under one bullet per entity type. Types MUST follow first appearance in endpoint order, and titles MUST retain endpoint order within each type. Unresolved endpoint types MUST share an explicit unavailable group label. Long titles MUST wrap within the Details panel. Every entity ticket header MUST show its type logo and UUID above its human-readable title, with an accessible type name. Missing and unnamed references MUST have explicit readable labels, not opaque ID fallbacks. UUID-based serialization and explicit relationship editing MUST remain unchanged; title lookup MUST reuse the loaded model without another workspace load.
  EXPERIENCE owner display on tickets and shared previews MUST include every distinct non-nil direct and recursively inherited owner in parent traversal order. Missing parents and cycles MUST terminate without inventing an owner; inheritance MUST NOT modify persisted ownership.
* **[REQ-04-RULE-019] Related LINK Entities:** PERSON, EXPERIENCE and FACT tickets MUST display related LINK entity information separately from external URLs. The list MUST include the deduplicated union of explicit `linkIds` and all LINKs naming the entity in `relatedIds`, in either endpoint position. Rows MUST show the LINK title and provide an accessible, initially collapsed disclosure containing relationship type and readable endpoint titles as nested bullet points; long titles and endpoint names MUST wrap within the detail panel. The navigable LINK title MUST use the same compact Bootstrap badge treatment and LINK color as the Extended Commit Graph. Explicit missing/empty/unavailable-model states MUST be shown. Opening a row MUST retain workspace context and use the existing LINK-detail route/invoke. Active drafts and pending operations MUST disable row navigation. After save invalidates verification, rows MUST remain readable but navigation MUST be disabled with re-verification guidance. A saved summary MUST immediately update its related endpoint labels.
* **[REQ-04-RULE-020] Details Reference Navigation:** Each resolved entity reference in Details MUST link to its typed entity ticket while preserving workspace/model context, without entering edit mode or reloading the workspace. Owner, parent, people, experiences, graph links and all LINK endpoint types MUST be supported. Navigable references MUST use the same compact Bootstrap badge treatment and entity color as the corresponding entity in the active Extended Commit Graph; repeated references to the same entity MUST have identical colors. EXPERIENCE badge colors MUST use the relationship-weighted calculation in `REQ-03-RULE-009` over that ticket graph's visible model, including its visible relationship types. Missing references MUST remain non-interactive readable labels. Active editing, save/refresh and unverified workspace state MUST disable reference navigation; unverified tickets MUST display re-verification guidance.
* **[REQ-04-RULE-021] Ticket Language:** Every entity detail header MUST offer English and Japanese, defaulting to English. Ticket-owned labels, accessible names, help, validation, and application-authored messages MUST update immediately, including active editors. Raw native diagnostics, Markdown, entity names/types/UUIDs, relationship values, and URLs MUST remain unchanged. Reading-mode FACT occurrence and PERSON birth/death dates MUST use the selected locale; date-only values MUST preserve the calendar day and timestamps MUST show local time with a time-zone abbreviation. Invalid date values MUST remain visible; unchanged date values MUST remain unchanged in IPC.
* **[REQ-04-RULE-022] Ticket Text Size and Preference Lifetime:** Every entity detail header MUST offer Small (14px), Medium (16px, default), and Large (18px), scaling ticket content, Markdown, headings, and controls together using a page-local CSS variable. Controls MUST be labelled, theme-aware, wrapping, and usable on narrow screens without affecting other pages. Language and size changes MUST preserve drafts and MUST NOT invoke saves, reloads, or change serialized data. Preferences MUST remain in mounted-page memory only, reset on unmount/restart, and MUST NOT be written to browser storage or native configuration.
* **[REQ-04-RULE-026] Readable First-View Layout and Typography:** Application UI chrome, including entity detail controls, MUST use the Gothic/sans-serif font stack and active theme colors. The entity detail page MUST use a plain themed background without the shell's horizontal ruling; other pages retain their background. On desktop widths, Markdown and entity information MUST appear side by side, with the information sidebar independently scrollable when it exceeds the viewport; on narrow screens they MUST stack without horizontal overflow. Compact headers and detail rows MUST maximize visible content. This rule MUST NOT change Markdown body typography, which remains controlled by Markdown presentation.
* **[REQ-04-RULE-027] Shared Entity Information Preview:** Hovering or keyboard-focusing a typed entity hyperlink on any page, including hyperlinks inside the visualizer, or hovering the host-owned ticket graph MUST show the same themed Bootstrap information card after 200ms. Related-LINK navigation buttons and creation-page EXPERIENCE/LINK dropdown choices MUST also participate. The card MUST show type/UUID, title, type-specific metadata and readable relationship names, plus a text-only description excerpt capped at 400 characters without identity Frontmatter. Reads MUST use the existing single-entity invoke, not a workspace reload, with visible/logged failures and a 3-second timeout. Brief hovers MUST cancel before invoking; stale responses MUST NOT update another entity/route/workspace or an unmounted layer. The card MUST fit the viewport, associate with keyboard triggers, and dismiss on Escape, leave, scroll, resize or navigation. It MUST NOT receive pointer events or interrupt entity clicks. Picker closure or result replacement MUST dismiss previews and abandon reads. The main canvas retains its existing submodule tooltip.

---

## 2. Technical Specifications & Data Contracts

### 2.1 IPC Payload Data Contracts

```rust
// [REQ-04-DATA-001] Load Entity Request Payload
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadEntityRequest {
    pub entity_type: String, // "PERSON" | "EXPERIENCE" | "FACT" | "LINK"
    pub entity_id: Uuid,
}

// [REQ-04-DATA-002] Entity Detail Response Payload
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityDetailPayload {
    pub metadata: EntityMeta,
    pub markdown_body: String,
    pub loaded_mtime_ms: u64, // UNIX Epoch ms
    pub timeout_used_ms: u64,
}

// [REQ-04-DATA-003] Save Metadata Request Payload
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveEntityMetadataRequest {
    pub entity_type: String,
    pub entity_id: Uuid,
    pub name: String,
    pub link: Vec<String>, // External HTTP(S) URLs, not graph LINK IDs; default [] for legacy IPC
    pub description: Option<String>,
    pub security_level: i32,
    pub start_time: Option<String>, // ISO8601 String
    pub end_time: Option<String>,   // ISO8601 String
}

// [REQ-04-DATA-004] Check mtime Request Payload
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckMtimeRequest {
    pub entity_type: String,
    pub entity_id: Uuid,
    pub last_loaded_mtime_ms: u64,
}

// [REQ-04-DATA-005] Check mtime Response Payload
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckMtimePayload {
    pub is_modified: bool,
    pub is_deleted: bool, // True if target main.md/dir is missing on disk
    pub current_mtime_ms: u64,
}

// [REQ-04-DATA-006] Reload Markdown Request Payload
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReloadMarkdownRequest {
    pub entity_type: String,
    pub entity_id: Uuid,
}

// [REQ-04-DATA-007] Reload Markdown Response Payload
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReloadMarkdownPayload {
    pub markdown_body: String,
    pub new_mtime_ms: u64,
    pub timeout_used_ms: u64,
}

// [REQ-04-DATA-008] Editor Error Payload Enum
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EntityEditorError {
    EntityNotFound { id: String },
    MarkdownFileNotFound { path: String }, // Returned when main.md is missing on disk
    MarkdownTimeout { timeout_ms: u64 },
    MarkdownVerificationFailed { exit_code: i32, stderr: String },
    EntityVerificationFailed { code: String, message: String },
    SaveTimeout { timeout_ms: u64 },
    DatabaseSaveFailed { message: String },
}

```

The implemented typed IPC saves are `save_person_detail`,
`save_experience_detail`, `save_fact_detail`, and `save_link_detail`, each taking
`{ modelRoot, detail }`. `load_entity_detail` returns `detail.link`. Successful
saves MUST patch the matching route-state entity, mark `isVerified` false, and
avoid a whole-model reload. Cancel restores the most recent loaded/saved array;
Markdown refresh MUST preserve unsaved URL edits.

---

## 3. Detailed Functional Requirements

### Chapter 1: Loading Entity (`load_entity_detail`)

* **[REQ-04-FUNC-101] Component Mounting:** React MUST mount `EntityDetailPage` when navigating to `/entity-detail/:entity_type/:entity_id`.
* **[REQ-04-FUNC-102] Loading State Initialization:** React MUST initialize component state with `isEntityLoading = true`, `isMarkdownVerifying = true`, `hasExternalChanges = false`, and `isMarkdownDeleted = false`.
* **[REQ-04-FUNC-103] Metadata Memory Extraction:** Rust MUST extract target `EntityMeta` from the active in-memory `HasmModel` using `entity_id`.
* **[REQ-04-FUNC-104] Missing Entity Error:** If `entity_id` does not exist in memory, Rust MUST reject the IPC request with `EntityNotFound`.
* **[REQ-04-FUNC-105] Missing Entity Routing:** Upon receiving `EntityNotFound`, React Router MUST navigate to `/error-model`.
* **[REQ-04-FUNC-106] Missing File Error on Load:** If the physical `main.md` file or directory is missing during load, Rust MUST reject the request with `MarkdownFileNotFound`.
* **[REQ-04-FUNC-107] Missing File Routing:** Upon receiving `MarkdownFileNotFound`, React Router MUST navigate to `/error-markdown`.
* **[REQ-04-FUNC-108] Dynamic Timeout Calculation:** Rust MUST calculate the dynamic verification timeout using: $\min(3000 + \lfloor \frac{\text{SizeKB}}{100} \rfloor \times 1000, 15000)\text{ ms}$.
* **[REQ-04-FUNC-109] Verification Submodule Invocation:** Rust MUST spawn `hasm_markdown.exe verify --path {target_dir_path}` monitored by the calculated dynamic timeout.
* **[REQ-04-FUNC-110] Markdown Timeout Termination:** If `hasm_markdown.exe` exceeds the dynamic timeout, Rust MUST terminate the child process and return `MarkdownTimeout`.
* **[REQ-04-FUNC-111] Markdown Timeout Routing:** Upon receiving `MarkdownTimeout`, React Router MUST navigate to `/error-markdown`.
* **[REQ-04-FUNC-112] Verification Process Failure:** If `hasm_markdown.exe` exits with a non-zero exit code, Rust MUST reject the IPC request with `MarkdownVerificationFailed`.
* **[REQ-04-FUNC-113] Verification Failure Routing:** Upon receiving `MarkdownVerificationFailed`, React Router MUST navigate to `/error-markdown`.
* **[REQ-04-FUNC-114] Markdown Payload Resolution:** Upon process exit code `0`, Rust MUST read raw Markdown body text, fetch file `loaded_mtime_ms`, and resolve `EntityDetailPayload`.
* **[REQ-04-FUNC-115] Ticket View Rendering:** React MUST store `EntityDetailPayload` and `loaded_mtime_ms` in local state, set `isEntityLoading = false`, `isMarkdownVerifying = false`, and render the JIRA-style Ticket View.

### Chapter 2: Save Edited Entity Information (`save_entity_metadata`)

* **[REQ-04-FUNC-201] Save State Initialization:** Upon clicking the "Save" button, React MUST set `isEntitySaving = true`.
* **[REQ-04-FUNC-202] Domain Verification Execution:** Prior to database persistence, Rust MUST instantiate the entity domain model and invoke `entity.verify()`.
* **[REQ-04-FUNC-203] Time Inversion Rule:** `Fact` and `Experience` validation MUST fail if both `start_time` and `end_time` exist and `start_time > end_time`.
* **[REQ-04-FUNC-204] Link Loop Rule:** `Link` validation MUST fail if `source_id == target_id`.
* **[REQ-04-FUNC-205] Mandatory Field Rule:** Entity validation MUST fail if `name` is empty or consists solely of whitespace.
* **[REQ-04-FUNC-206] Domain Verification Error Reject:** If `entity.verify()` fails, Rust MUST reject the IPC request with `EntityVerificationFailed`.
* **[REQ-04-FUNC-207] Domain Verification Error Display:** Upon receiving `EntityVerificationFailed`, React MUST set `isEntitySaving = false` and display an error modal detailing the validation message.
* **[REQ-04-FUNC-208] Database Transaction Timeout:** SQLite transaction execution MUST enforce a strict **5,000ms** hard timeout.
* **[REQ-04-FUNC-209] Transaction Timeout Rollback:** If SQLite update exceeds 5,000ms, Rust MUST execute `ROLLBACK` and reject IPC with `SaveTimeout`.
* **[REQ-04-FUNC-210] Transaction Timeout Display:** Upon receiving `SaveTimeout`, React MUST set `isEntitySaving = false` and display an error popup ("Save operation timed out").
* **[REQ-04-FUNC-211] Database Error Rollback:** If SQLite update fails due to lock or SQL error, Rust MUST execute `ROLLBACK` and reject IPC with `DatabaseSaveFailed`.
* **[REQ-04-FUNC-212] Model Verification Invalidation:** Upon successful transaction `COMMIT`, Rust MUST update the in-memory `HasmModel` flag `is_verified = false`.
* **[REQ-04-FUNC-213] Save Success State Update:** Upon resolution of `save_entity_metadata`, React MUST update local form state, set `isEntitySaving = false`, `isDirty = false`, display a success toast, and remain on the current page.

### Chapter 3: Cancel Editing Entity Information

* **[REQ-04-FUNC-301] Unsaved Changes Detection:** Clicking "Cancel" MUST check if the form state is dirty (`isDirty == true`).
* **[REQ-04-FUNC-302] Confirmation Modal Display:** If `isDirty == true`, React MUST display a confirmation modal ("Discard unsaved changes?").
* **[REQ-04-FUNC-303] Keep Editing Option:** Selecting "Keep Editing" MUST dismiss the modal and preserve modified form inputs.
* **[REQ-04-FUNC-304] Discard Changes Option:** Selecting "Discard Changes" MUST revert form inputs to the original saved payload, set `isDirty = false`, and return to read mode.

### Chapter 4: Back to Visualizer Navigation

* **[REQ-04-FUNC-401] Navigation Exit Guard:** Clicking "Back to Visualizer" MUST prompt for confirmation if `isDirty == true`.
* **[REQ-04-FUNC-402] Visualizer Route Transition:** React Router MUST navigate to `/visualizer`.
* **[REQ-04-FUNC-403] Re-verification Cascade Trigger:** If metadata was saved (`is_verified == false`), `SEQ-03` Guard 2 MUST intercept the `/visualizer` load and redirect to `/loading-model` for full workspace re-verification.

### Chapter 5: Window Focus mtime Check & Refresh Entity Markdown (`check_entity_mtime` / `reload_entity_markdown`)

* **[REQ-04-FUNC-501] Window Focus Listener:** React MUST attach a window `focus` event listener to trigger `check_entity_mtime` with `last_loaded_mtime_ms`.
* **[REQ-04-FUNC-502] Fast File Metadata Query:** Rust `check_entity_mtime` MUST query `main.md` file system metadata without parsing file content or opening SQLite connections.
* **[REQ-04-FUNC-503] External Modification Detection:** If disk `current_mtime_ms` is greater than `last_loaded_mtime_ms`, Rust MUST resolve `CheckMtimePayload` with `is_modified = true` and `is_deleted = false`.
* **[REQ-04-FUNC-504] External Deletion Detection:** If `main.md` or the entity directory is missing on disk during window focus check, Rust MUST resolve `CheckMtimePayload` with `is_deleted = true` and `is_modified = false`.
* **[REQ-04-FUNC-505] Modification Action Highlighting:** Upon receiving `is_modified = true`, React MUST set `hasExternalChanges = true`, `isMarkdownDeleted = false`, and render the "Refresh Markdown" button with an alert style (Amber theme with a pulsing badge).
* **[REQ-04-FUNC-506] Deletion Action Highlighting:** Upon receiving `is_deleted = true`, React MUST set `isMarkdownDeleted = true`, `hasExternalChanges = true`, display a warning toast ("Markdown file deleted on disk"), and render the "Refresh Markdown" button with a danger style (Red theme).
* **[REQ-04-FUNC-507] Manual Refresh Invocation:** Clicking the highlighted "Refresh Markdown" button MUST invoke `reload_entity_markdown` and set `isMarkdownVerifying = true`.
* **[REQ-04-FUNC-508] Reload File Deletion Handling:** If `reload_entity_markdown` is invoked when `main.md` is deleted, Rust MUST reject IPC with `MarkdownFileNotFound`, and React Router MUST navigate to `/error-markdown`.
* **[REQ-04-FUNC-509] Dynamic Timeout Reload Verification:** `reload_entity_markdown` MUST calculate dynamic timeouts based on `main.md` file size and re-verify syntax via `hasm_markdown.exe`.
* **[REQ-04-FUNC-510] Refresh Verification Error:** If `hasm_markdown.exe` returns a non-zero exit code during refresh, Rust MUST reject IPC with `MarkdownVerificationFailed`, and React MUST display an error toast without updating the UI body.
* **[REQ-04-FUNC-511] State Reset Upon Successful Refresh:** Upon successful resolution of `reload_entity_markdown`, React MUST update `markdown_body`, set `last_loaded_mtime_ms = new_mtime_ms`, set `hasExternalChanges = false`, set `isMarkdownDeleted = false`, reset the "Refresh Markdown" button to normal style, and display a success toast.