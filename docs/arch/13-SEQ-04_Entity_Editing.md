# SEQ-04: Entity MetaData Editing & Saving (Detailed Architecture Specification)

This document provides the complete detailed architectural specification for loading, validating, modifying, saving, canceling, checking external file modification timestamps or file deletions on window focus, refreshing Markdown, and navigating back from an entity detail ticket (PERSON, EXPERIENCE, FACT, LINK) modeled after a JIRA Task Ticket interface.

* **Diagram Location:** `3. Entity Detail Pages` (`DetailPages` / `PersonDetail`, `ExpDetail`, `FactDetail`, `LinkDetail`)
* **Key Tauri Functions:** `load_entity_detail`, `save_entity_metadata`, `check_entity_mtime`, `reload_entity_markdown`, `get_external_favicon`
* **Description:** Demonstrates loading entity metadata from Rust in-memory state, verifying Markdown via `hasm_markdown.exe` with dynamic timeouts, executing entity-level Rust domain validation before persisting metadata to `hasm.db`, invalidating Rust model verification state (`is_verified = false`), checking `mtime` differences or file deletion on window focus to highlight the refresh action with appropriate visual urgency (Amber/Red), resolving same-origin favicons from bounded page-HTML and image requests, handling missing file exceptions by routing to `/error-markdown`, providing manual Markdown reload capability, and navigating back to the Visualizer with automatic re-verification triggers.

---

## 1. Data Contracts & Time Constraints

### Entity type icons

The host reuses the visualizer's `EntityIcon` backed by the logo submodule.
Ticket headers and previews show a labeled type icon next to the UUID. Resolved
references, endpoint groups, graph captions and hover labels use icons while
unknown references retain explicit unavailable text. Creation selectors and
localized conversion/deletion controls keep accessible names without showing
standalone type words. Icons inherit the text color of their actual surface.
Relationship ordering, navigation guards, IPC and stored data are unchanged.

### Instant / Interval FACT editing

`FactTimeFields` is shared with SEQ-08. The draft-only mode defaults to Instant
for legacy missing ends and equal normalized timestamps and is selected with an
accessible two-state switch rather than a dropdown. Instant disables the end
calendar and mirrors every start change, including the preserved ISO time/offset
suffix. Interval enables both calendars; Save requires an end strictly after the
start. Language changes and cancellation retain the normal ticket
draft lifecycle. Reading mode adds the end only for an interval.

```mermaid
sequenceDiagram
    actor User
    participant Form as TicketForm / FactTimeFields
    participant Page as EntityDetailPage
    participant IPC as save_fact_detail
    participant DB as service / SQLite
    User->>Form: Toggle Instant / Interval, choose dates
    Form->>Page: Update draft only
    User->>Page: Save Details
    Page->>Page: Instant: end = start; Interval: validate ordered bounds
    Page->>IPC: Existing FACT fields plus endTime; no mode flag
    IPC->>DB: Validate interval; save one metadata row
    DB-->>Page: Save result or explicit failure
    Page->>Page: Patch route model and require re-verification
```

`occurredAt` remains the start. The approved additive `endTime` string has a
serde default and an idempotent SQLite migration; no other existing field is
renamed. Native validation parses RFC3339 timestamps or calendar dates and
compares absolute instants, independently of frontend validation. Missing ends
mean legacy Instant; saving normalizes them to the start. Metadata saves do not
modify the initial Markdown date table. The usual save-error and abandoned-
ticket guards continue to apply. See REQ-04-RULE-031 and EVAL-04 interval cases.

### FACT / EXPERIENCE conversion

FACT and EXPERIENCE tickets offer **Convert to EXPERIENCE / FACT** in verified,
writable reading mode. `EntityConvertDialog` reviews the destination's parent/
membership UUID array with the existing `ExperienceSelect` badge/search picker,
an optional PERSON owner for EXPERIENCE or native calendar date for FACT, and
the default-checked **Keep original entity** option. Confirmation uses the real
`convertEntity` wrapper and registered `convert_entity` command; cancellation
does not invoke it. Busy operations disable modal dismissal, navigation and
other persistence, and abandoned-ticket responses cannot update the route.

| Source | Target metadata |
| --- | --- |
| FACT | Same title; `experienceIds` become reviewed `parentExperienceIds`; first `personIds` entry initializes optional reviewed owner. |
| EXPERIENCE | Same title; `parentExperienceIds` become reviewed `experienceIds`; non-nil owner becomes `personIds`; optional occurrence date starts empty. |
| Both | Full Markdown body, custom FrontMatter, complete assets/folder contents, `link` external URLs and explicit `linkIds` are retained. Target FrontMatter identity is rewritten, or added when absent. Metadata without a corresponding field remains in the unchanged original or its archive. |

Keeping the source creates a fresh UUID and extends related LINK endpoint arrays
with it. Archiving retains the source UUID in the opposite type, so LINK endpoints
remain unchanged. Archiving an EXPERIENCE is forbidden if current FACT memberships,
child parent references or direct PERSON ownership depend on it; only copying is
offered and accepted in that case. The native worker rechecks dependencies, lock,
source Markdown mtime/location, metadata, target references/date and collisions.
Malformed source folders (including missing `assets`) and symlinks are rejected.
Conversion is a separate multi-entity operation, not constant-cost metadata save.

```mermaid
sequenceDiagram
    actor User
    participant Ticket as Entity detail / conversion dialog
    participant IPC as convert_entity worker
    participant DB as SQLite transaction
    participant Files as Workspace / recovery archive
    participant Loader as SEQ-02 loader
    User->>Ticket: Review target metadata and keep/archive; confirm
    Ticket->>IPC: Target choices and loadedMtimeMs
    IPC->>DB: BEGIN IMMEDIATE; recheck lock, source and dependencies
    IPC->>Files: Publish pending journal; copy source into staged target
    IPC->>DB: Insert target; extend LINKs or delete source row
    opt Archive original
        IPC->>Files: Move original folder into archive
    end
    IPC->>Files: Install staged target folder
    IPC->>DB: COMMIT
    IPC->>Files: Finalize complete.json
    IPC-->>Ticket: Destination identity, optional archive path/warning
    Ticket->>Loader: Reload and re-verify updated workspace
    Loader-->>User: Open converted entity / Go to visualization
```

The command owns row/LINK changes in one database transaction and reuses
`entity_deletion_commands.rs` archive staging/recovery. The journal's optional
`conversion` object records target type/UUID and `keep_original`, alongside the
complete original row; old deletion journals without it remain valid. Before
folder synchronization, recovery inspects source and target rows under a write
transaction. An uncommitted conversion removes staged/installed target folders
and restores an archived source; committed conversion requires an installed
target and finalizes its journal. Inconsistent states fail explicitly. Ordinary
SQL/filesystem failures roll back and recover immediately. A committed operation
whose final journal rename fails returns an explicit warning for later recovery.
Copy journals also live under `.hasm/deleted/`, but their successful result has
no source archive path. Logging uses `[SEQ-MD-04][CONVERT]`.

### Confirmed deletion and archive

The detail ticket offers Delete for EXPERIENCE, FACT and LINK, not PERSON.
An accessible confirmation lists the affected FACTs, child EXPERIENCEs and
related LINKs. One selected FACT replacement applies to all listed FACTs and
is mandatory if any would otherwise have no existing EXPERIENCE. Every child
requires its own replacement parent. Each related LINK has a delete checkbox;
unchecked LINKs retain their other endpoints. LINK deletion needs only the
confirmation. Read-only and unverified tickets cannot initiate deletion.

```mermaid
sequenceDiagram
    actor User
    participant Ticket as Entity detail
    participant IPC as delete_entity
    participant DB as SQLite
    participant Archive as .hasm/deleted
    participant Loader as SEQ-02 loader
    User->>Ticket: Choose Delete and review consequences
    User->>Ticket: Select replacements and LINK choices; confirm
    Ticket->>IPC: Typed target, affected IDs and choices
    IPC->>DB: Verify lock and recheck relationships in transaction
    IPC->>DB: Validate parents and update references
    IPC->>Archive: Write recovery manifest and move entity folders
    IPC->>DB: Delete rows and commit
    IPC-->>Ticket: Archive path and any finalization warning
    Ticket->>Loader: Reload and re-verify updated workspace
    Loader-->>User: Workspace ready; explicit visualization action
```

`delete_entity` runs on a blocking worker, rejects stale or invalid choices,
and removes references to deleted LINKs from PERSON/EXPERIENCE/FACT `linkIds`
and all LINK endpoints. It archives the original rows in the manifest and
preserves each entity's Markdown and assets in the same operation directory.
The `pending.json` manifest is written before folder moves and becomes
`complete.json` after commit. On a normal failure, folder moves are reversed and
the database transaction rolls back. Before opening the database for subsequent
work, pending manifests are reconciled against committed rows under a SQLite
write transaction: original rows cause folder restoration; absent rows cause
archive finalization. Mixed states or failed restoration are explicit errors.
Folder synchronization uses a consistent database snapshot and rechecks missing
folders before bootstrap, avoiding resurrection from a stale directory scan.
Archived records are not automatically restorable through the UI.

### Shared entity information hover card

`EntityInfoPreview` is mounted once inside the router and themed app shell.
It delegates pointer/focus events for same-origin typed
`/entity-detail/{TYPE}/{UUID}` links on every route, including EXPERIENCE badge
links in the main visualizer. Host-owned related-LINK buttons expose typed data
attributes; `EntityCommitGraph` forwards its existing SVG hover callback through
`previewGraphEntity`. Neither mechanism changes click/navigation guards.

After a 200ms dwell, the component displays a theme-aware Bootstrap Card, using
the route model for initial identity and the existing `load_entity_detail`
invoke for fresh metadata/Markdown. It shows the type/UUID, title, type-specific
dates or relationship names, and a text-only Markdown excerpt capped at 400
characters (identity FrontMatter omitted). It does not interpret HTML, open the
editor, save metadata, scan folders, or reload the workspace. Native failures and
the 3-second read timeout are visible and sequence-logged. No cross-hover cache
is used, so edits are not hidden by cached descriptions. Abandoned-request
results are ignored when the entity, workspace, route, or mounted layer changes.

Keyboard focus uses the same preview with `aria-describedby`; Escape dismisses
it and restores the trigger's previous description relationship. Leaving the
trigger dismisses it after a 150ms grace. Route changes, scroll, resize and
unmount also dismiss it. Pointer previews are offset from the pointer, choosing
another side or narrowing the card at viewport edges; keyboard focus anchors to
the source element. The card does not receive pointer events, so it cannot block
entity clicks, but its contents are not pointer-selectable or scrollable. The
fixed card stays within viewport bounds, limits its height, wraps long text, and
inherits active HASM theme variables.

**Submodule boundary:** The preview does not alter `src/hasm_visualizer`. Its main 2D/3D canvas
hover remains the existing submodule tooltip because there is no public hover
callback/render slot. Only its actual entity hyperlinks use the shared card.
Creation-page EXPERIENCE and LINK choices use the host-owned Bootstrap
`EntityPicker` dropdown instead of native options. Each choice exposes typed
data attributes for this same hover/focus card. Closing a picker, replacing its
results, or unmounting it immediately dismisses the card and abandons pending reads.

```mermaid
sequenceDiagram
    actor User
    participant Link as Entity link / host graph
    participant Preview as EntityInfoPreview
    participant IPC as load_entity_detail
    User->>Link: Hover or keyboard focus
    Link->>Preview: Typed entity identity
    Preview->>Preview: Wait 200ms, cancel transient hovers
    Preview->>IPC: Read single entity
    alt Current request succeeds
        IPC-->>Preview: Metadata and Markdown
        Preview-->>User: Shared themed information card
    else Read fails or exceeds 3 seconds
        Preview-->>User: Explicit preview error
    end
    User->>Preview: Escape, leave, outer scroll, or navigate
    Preview->>Preview: Dismiss and ignore abandoned results
```

### Compact entity Extended Commit Graph

Every loaded ticket ends with `EntityCommitGraph`, a 300px-high graph surface
without horizontal scrolling. `entityGraphModel.js` extracts a model from route state,
overlaying the current loaded/saved detail without mutating the workspace model.
No workspace reload, filesystem scan, or new command is needed. Graph extraction is an optional presentation scan of in-memory metadata,
not part of the constant-time native detail load/save contract.

* FACT: retain every direct EXPERIENCE placement, all ancestor EXPERIENCEs for
  recursive hollow markers, and the nearest preceding/following FACT on each
  direct or reflected timeline. Ordering matches layout (`occurredAt`, then UUID).
  Include incoming/outgoing and explicit LINKs and their endpoints.
* EXPERIENCE: retain directly belonging FACTs, immediate parent/child EXPERIENCEs,
  and incoming/outgoing and explicit LINKs with their endpoints.
* LINK: retain this LINK and its resolved endpoints, including every EXPERIENCE
  placement of each related FACT. Do not follow other LINKs transitively.
* PERSON: retain owned EXPERIENCEs (including the life root when present), their
  full descendant closure regardless of owner, and their directly belonging FACTs.

Retained FACTs bring all their placements and ancestor branches; owners provide
scope/color context. An otherwise unpopulated retained EXPERIENCE gets its latest
direct FACT, if available, as a supporting timeline point because the shared
renderer attaches EXPERIENCE LINKs only to recorded timelines. This does not
expand unrelated LINKs or entire neighboring histories. Missing referenced
records are omitted, and iterative visited sets terminate cyclic ancestry.
PERSONs remain ownership context, not visual nodes; the shared visualizer does
not draw PERSON-related LINK segments. Empty EXPERIENCEs still have lane labels.

```mermaid
sequenceDiagram
    participant Ticket as EntityDetailPage
    participant Graph as EntityCommitGraph
    participant Extract as entityGraphModel
    participant IPC as compute_visualizer_layout
    participant Renderer as hasm_visualizer/createCommitGraph2D
    Ticket->>Graph: Current detail and route workspace model
    Graph->>Extract: Extract entity-specific relationships
    Extract-->>Graph: Reduced model with original serialized shapes
    Graph->>IPC: Reduced model, SequentialIndex time scale, Z scale 1
    IPC-->>Graph: nodes3d, lines3d, warnings
    Graph->>Renderer: Geometry and active color-pattern colors
    Renderer-->>Ticket: Selected FACT, EXPERIENCE or LINK
    Ticket->>Ticket: Open typed ticket with full workspace state
```

The host reuses the existing native layout bridge and shared SVG renderer
directly, rather than mounting the full-screen visualizer toolbar. The renderer
owns graph geometry, solid/hollow markers, dashed LINKs, scrolling and disposal;
host CSS only sizes its own panel and never overrides submodule graph classes.
A collapsed **Graph entities** list supplies readable keyboard-accessible typed
links, including records not represented by a visual node.
Editing, save/refresh and unverified state disable both graph clicks and list
navigation. Layout errors/timeouts (10 seconds), renderer errors and native
warnings remain visible without replacing the readable ticket. Abandoned
requests cannot update a new ticket, and renderer listeners are disposed on
replacement/unmount. Language/theme changes redraw without another layout invoke;
saving or refreshing metadata updates extraction from the latest detail.

The renderer's existing `setHighlight` API emphasizes the addressed entity on
initial render and after redraws. Hover adds highlights without clearing this
persistent selection; leaving restores the current entity alone. FACT selection
emphasizes all direct and reflected markers, EXPERIENCE selection its timeline,
and LINK selection its endpoint-connected dashed segments. PERSON has no visual
node, so its retained EXPERIENCE timelines are emphasized instead. A bold
**Current entity** caption and current list row identify the ticket even for
empty EXPERIENCEs; its accessible list link has `aria-current="page"`. Emphasis
persists while navigation is disabled and does not require another layout invoke.

Detail graphs use 2D **SequentialIndex** with a FACT title/date table immediately
beside the SVG lanes, not a linear time axis. `computeFactRowIndexById` supplies
unique newest-first rows shared with the renderer, including one title row for
FACTs reflected on multiple branches. The addressed FACT's title is bold and its
link has `aria-current="page"`; other FACT titles stay regular, including on
PERSON, EXPERIENCE and LINK tickets. Matching uses entity type and UUID, not name.
The table owns native vertical scrolling and forwards its scroll offset to the
renderer; graph wheel input changes and clamps that same offset. Both use shared
30px rows and a 37px sticky header, and retain scroll alignment on redraws.
Each row displays its title and occurrence in separate single-line columns.
Compact timestamps use the ticket's locale and local time in 24-hour form;
the full localized value with time zone is available to assistive technology and
the tooltip also includes the original value. Date-only days are preserved and
missing or invalid input remains identifiable. A resize observer fits the renderer's optional lane width to
30% of the panel while retaining space for the table; the shared renderer's
default lane width is unchanged. Narrow labels and markers remain identifiable
through the accessible Graph entities list. There is no horizontal scrollbar.
Title links retain the full workspace state and existing editing/verification navigation guards.

The detail page suppresses the shell's decorative horizontal ruling while it is
mounted. The existing themed shell background and other routes are unchanged.

FACT title rows also show an EXPERIENCE badge before the title on the same line,
separated by a space, using the shared visualizer badge and the representative
direct projection's line color. Badges link to that EXPERIENCE ticket through the
guarded graph-selection callback. While ticket navigation is disabled, badges
remain non-interactive text. Hover
shows the badge for exactly the hovered projection's line, including reflections.
`visualizerView` route context from the main graph is preserved through tickets,
metadata saves, and re-verification so returning restores the main view settings.

### Reader-first ticket and inline metadata editors

Every ticket initially renders readable content, with no form, input, select,
textarea, Save, or Cancel controls mounted for metadata editing. The header's
language and text-size selects are always available. Application UI chrome uses
the Gothic/sans-serif font stack; Markdown body typography remains unchanged and
is owned by the Markdown presentation. The summary is the page heading; Markdown is the main
reading area and metadata/external links form a compact, independently scrollable
sidebar on wide screens so both are visible together. The header, section spacing,
and detail rows are condensed to expose more ticket content on initial display.
Content wraps and stacks on narrow screens.

Clicking the summary, the explicit **Edit details** button next to the Details
heading, or an external-link value replaces only that section with `TicketForm`,
including **Save** and **Cancel**. Details values remain readable, not editing
triggers, so entity references can be separate navigation links without nested
interactive controls. All editing triggers are keyboard-accessible buttons
with focus/hover affordances. Only one metadata
section is editable at a time; other metadata triggers are disabled until
Save or Cancel. External references have a separate **Open** action so editing
and browser navigation are distinct.

| Section | Editable payload fields |
| --- | --- |
| Summary | The current entity's `*Name` |
| PERSON details | `birthday`, `die`, `linkIds` |
| EXPERIENCE details | `personId`, `parentExperienceIds`, `linkIds` |
| FACT details | `occurredAt`, `experienceIds`, `personIds`, `linkIds` |
| LINK details | `linkType`, `relatedIds` |
| External links | Ordered `link` URL array, independent of graph relationships |

FACT `occurredAt` remains ISO 8601 in storage and when editing. In reading mode,
date-only values render as a localized long date; timestamps render as a
localized date and time in the user's local time zone, with the time-zone
abbreviation shown. Invalid values remain visible as entered.

On LINK tickets, Details > Related entities groups endpoints under one bullet
per entity type, with readable titles in nested bullets. Types follow their first
appearance in `relatedIds`; titles retain their order within each type.
Resolved titles retain typed-ticket navigation;
missing endpoints show an unavailable label without a link. Editing and
verification navigation guards are unchanged.

### Ticket display preferences

The ticket header provides **Language** (English / Japanese) and **Text size**
(Small / Medium / Large). Defaults are English and Medium. Preferences are
React state owned by the mounted `EntityDetailPage`, retained when navigating
directly between tickets using that component, and reset when it unmounts
(including returning to the graph) or the app restarts. No browser storage,
native configuration, package metadata, or new IPC is used.

`src/features/entityTicket/ticketLanguage.js` supplies page-scoped translations.
The selected translator is passed to the metadata form, Markdown panel controls,
external-link controls, and entity-reference placeholders; these shared
components retain English defaults outside the ticket page. Labels, accessible
names, help text, validation, and application-authored statuses change immediately,
including an open editor and existing validation messages. Raw backend diagnostic
details remain verbatim. Entity type identifiers, UUIDs, names, relationship
values, URLs, and Markdown bodies are never translated.

Reading-mode FACT occurrence and PERSON birth/death dates use explicit `en-US`
or `ja-JP` `Intl.DateTimeFormat` locales. Date-only values use UTC to avoid
changing the calendar day; timestamps use the user's local time zone. Editing
and save payloads retain the original date/time representation. Changing a
display preference neither reloads nor saves a ticket and preserves open drafts.

Birthday, date of death, and FACT occurrence editors use native calendar controls
only. Selecting a calendar date replaces the date portion while preserving and
displaying an existing `T` time/offset suffix; it never converts time zones.
Invalid legacy text is shown as a warning, preserved until a replacement is chosen.

Page-local `--base-font-size` values are 14px, 16px, and 18px. Relative typography
scales the summary, metadata, Markdown preview, and controls together without
changing the global navigation or other pages. Wrapping controls, labels, and
content keep the sidebar and toolbar usable on narrow windows. Changes log
`[SEQ-MD-04][DISPLAY]` without document or asset contents.

EXPERIENCE parent and FACT experience relationships use the shared searchable
multi-picker; selected titles appear as removable badges inside one field.
Clicking the field opens a dropdown with focused search in its first row,
followed by the filtered choices. Search is not mounted outside the dropdown.
Escape closes it and restores field-trigger focus without canceling the editor.
Unresolved existing
relationships remain removable as `Unavailable EXPERIENCE` without revealing
their UUID or silently discarding them. Other relationship UUID arrays are
edited as comma-separated UUIDs; all arrays are sent on Save, with `[]` for
empty arrays. Invalid UUIDs, empty
summaries/relationship types, self-links, and unsafe URLs are displayed before
dispatch. Existing native validation remains authoritative.

The page sends the current full typed detail through the existing
`save_*_detail` wrapper, patching only the active section. Success restores
reading mode and updates the route model without a package reload. Cancel or
Escape discards the draft with no invoke; blur never saves. Save/refresh are
serialized, duplicate submissions are ignored, and Cancel is disabled during
save. Failures retain the active draft and display/log the error. Focus
returns to the original content trigger after closing the editor.

```mermaid
sequenceDiagram
    actor User
    participant React as EntityDetailPage
    participant Form as TicketForm
    participant IPC as save_*_detail
    User->>React: Read ticket (no editing form)
    User->>React: Click summary, Edit details, or external-link value
    React->>Form: Mount only the selected section's draft
    alt Cancel or Escape
        Form->>React: Discard draft; no IPC call
    else Save
        Form->>React: Validate active section
        React->>IPC: Current typed detail plus active-section patch
        alt Persistence succeeds
            IPC-->>React: Saved
            React->>React: Patch route model; return to reading mode
        else Persistence fails
            IPC-->>React: Error
            React->>Form: Keep draft; display error
        end
    end
```

### Readable entity references and related LINK information

The ticket header shows the entity identity as `{TYPE}/{UUID}` above its
human-readable title for PERSON, EXPERIENCE, FACT and LINK tickets. Read-only
owner, parent experience, people, experience, graph-link and LINK-endpoint fields
resolve identifiers to their entity titles using the existing route model.
Missing references explicitly read `Unavailable PERSON`, `Unavailable
EXPERIENCE`, `Unavailable LINK`, or `Unavailable entity`; unnamed records use
`Untitled {TYPE}` (or a LINK's relationship type). Opaque UUIDs remain in
serialized data and the explicit relationship editor, not in reading-mode
reference labels. No additional workspace/Markdown load is performed.

For EXPERIENCE tickets and shared information cards, owner references are
derived from the detail record and recursively from every parent branch in
the route model. Distinct non-nil PERSON IDs appear once in traversal order;
cycles and missing parents terminate without inventing ownership. This is
display-only and leaves the existing owner and parent editing payload intact.

Every resolved entity reference in Details is a React Router link to its typed
ticket route, retaining the workspace/model state. This includes owner, parent,
people, experiences, graph LINKs, and all LINK endpoint types. Unavailable
references remain plain readable labels. Draft editing, save/refresh, and an
unverified workspace disable navigation while preserving reference text;
unverified tickets display re-verification guidance. Selecting a reference
never starts an editor.

Navigable Details references and related-LINK title actions use the same compact
Bootstrap badge treatment and per-entity foreground/background colors as the
active Extended Commit Graph. EXPERIENCE badge colors come from the shared
relationship-weighted color map in `threeCommitGraph.js`, calculated from the
ticket graph's visible model and rendered relationships. It counts visible
parent/child edges, EXPERIENCE-to-EXPERIENCE LINK pairs, direct FACT membership,
and FACT-to-FACT LINK pairs attributed to their visible EXPERIENCEs. Thus each
entity and all its references share one color within that graph, without
requiring data for off-scope entities. Disabled and unavailable references
remain plain text.

Graph LINK references are displayed as a bulleted list rather than a
comma-separated line. Long LINK titles wrap within the Details panel.
On LINK tickets, each related entity is likewise displayed as its own bullet
with a readable title and the existing typed navigation behavior.

`EntityReferences.js` builds entity-title and reverse LINK-endpoint indexes,
memoized per route-model snapshot. Index construction is O(entities + LINK
endpoints) in memory, with no filesystem/database scan. Detail loads and saves
keep their existing single-entity backend cost; reference lookups are O(1).

PERSON, EXPERIENCE and FACT tickets include **Related LINK entities**, separate
from **External links**. The list is the deduplicated union of current
`detail.linkIds` and every model LINK whose `relatedIds` contains the ticket
ID, covering both incoming and outgoing endpoints even when `linkIds` is
empty. Each row shows LINK title, relationship type and endpoint titles in
stored order. The LINK title is a separate navigation control. Each row has an
accessible disclosure for relationship type and endpoint sub-bullets, collapsed
initially to keep the list scannable. Long titles and endpoint names wrap within
the sidebar. The current ticket title overrides its model snapshot so a
just-saved summary is immediately reflected in endpoint text.

Rows open the corresponding LINK ticket while retaining workspace/model
context. Navigation is disabled during inline editing, save/refresh, and
after a metadata save has invalidated verification; a visible instruction
then directs the user back to Visualizer for re-verification. Missing LINK
records, unavailable route-model context and an empty relationship list have
explicit readable states. No relationship fields or IPC payloads change.

### Read-only rendered Markdown

`MarkdownPanel` renders `markdownBody` as HTML using `markdown-it` with raw
HTML disabled and automatic URL linking enabled. Headings, emphasis, lists,
quotes, tables, and fenced code blocks are displayed as formatted content,
not source text. The preview uses theme variables, serif reading typography,
wrapping text, and horizontally scrollable code/tables.

The preview header contains **Edit Markdown in HASM App** (SEQ-05) and
**Refresh Markdown**. Refresh re-renders the returned body without resetting
unsaved metadata. HTTP(S) preview links use the OS opener and display failures;
relative/non-HTTP(S) destinations are rejected with a visible message.
Editing the document remains delegated to the external application.
Clicking non-link Markdown content, or pressing Enter/Space while the preview
itself is focused, invokes that same external editor action. Selecting text
does not launch the editor; links keep their separate OS-browser behavior.

### 1.1 IPC Data Definitions (Rust / TypeScript Interface)

```rust
// Payload for load_entity_detail command
#[derive(Debug, Serialize, Deserialize)]
pub struct LoadEntityRequest {
    pub entity_type: String, // "PERSON" | "EXPERIENCE" | "FACT" | "LINK"
    pub entity_id: Uuid,
}

// Response payload for load_entity_detail
#[derive(Debug, Serialize, Deserialize)]
pub struct EntityDetailPayload {
    pub metadata: EntityMeta,
    pub markdown_body: String,
    pub loaded_mtime_ms: u64, // UNIX Epoch ms of main.md
    pub timeout_used_ms: u64,
}

// Payload for save_entity_metadata command
#[derive(Debug, Serialize, Deserialize)]
pub struct SaveEntityMetadataRequest {
    pub entity_type: String,
    pub entity_id: Uuid,
    pub name: String,
    pub link: Vec<String>, // External HTTP(S) URLs; separate from graph link_ids
    pub description: Option<String>,
    pub security_level: i32,
    pub start_time: Option<String>, // ISO8601 String
    pub end_time: Option<String>,   // ISO8601 String
}

// Payload for check_entity_mtime command (Window Focus check)
#[derive(Debug, Serialize, Deserialize)]
pub struct CheckMtimeRequest {
    pub entity_type: String,
    pub entity_id: Uuid,
    pub last_loaded_mtime_ms: u64,
}

// Response payload for check_entity_mtime command
#[derive(Debug, Serialize, Deserialize)]
pub struct CheckMtimePayload {
    pub is_modified: bool,
    pub is_deleted: bool, // Set to true if target main.md/dir is missing on disk
    pub current_mtime_ms: u64,
}

// Payload for reload_entity_markdown command
#[derive(Debug, Serialize, Deserialize)]
pub struct ReloadMarkdownRequest {
    pub entity_type: String,
    pub entity_id: Uuid,
}

// Response payload for reload_entity_markdown
#[derive(Debug, Serialize, Deserialize)]
pub struct ReloadMarkdownPayload {
    pub markdown_body: String,
    pub new_mtime_ms: u64,
    pub timeout_used_ms: u64,
}

// Error Enum returned to Frontend
#[derive(Debug, Serialize, Deserialize)]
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

### 1.2 Time Constraints Policy Matrix

| Operation | Timeout Rule | Timeout Value | Timeout Action & Rollback |
| --- | --- | --- | --- |
| **Markdown Verification** (`hasm_markdown.exe`) | Dynamic (File Size) | $\min(3000 + \lfloor \frac{\text{SizeKB}}{100} \rfloor \times 1000, 15000)\text{ ms}$ | Kill child process; return `ERR_MARKDOWN_TIMEOUT`; navigate to `/error-markdown` (or abort refresh). |
| **Metadata DB Persistence** (`hasm.db`) | Fixed Hard Timeout | **5,000 ms** | `ROLLBACK` SQLite Transaction; return `ERR_SAVE_TIMEOUT`; preserve form state on React UI. |
| **mtime Diff / Existence Check** (`check_entity_mtime`) | Instant (Fs Metadata) | **< 10 ms** | Non-blocking background check on Window Focus; return `is_modified` / `is_deleted` booleans. |

### 1.2.1 External URL Array (All Entity Types)

The implemented response is `{ entityType, entityId, name, markdownBody,
loadedMtimeMs, detail }`; `detail.link` is always a string array. It is not the
graph `linkIds` field. The frontend sends the full typed detail through
`save_person_detail`, `save_experience_detail`, `save_fact_detail`, or
`save_link_detail` with `{ modelRoot, detail }`; the generic
`save_entity_metadata` name in the historical diagrams denotes this dispatch.

Every ticket uses the shared `ExternalLinksEditor` to add, edit, remove, and open
multiple references. Save preserves order and full URL text; removing all rows
sends `[]`. Cancel restores the last loaded/saved array. Save failures retain
the user's input. Markdown refresh does not reset unsaved URL edits.
In reading mode, the URL and its distinct **Open** action share one row. During
editing, each row contains only the URL input and **Remove** control; a second
URL preview is not rendered. Form sizing, icon spacing, `+ Add link`, and
centered cross-button alignment follow the
[shared design policy](../design-policy.md).

Both frontend and backend reject non-HTTP(S), hostless, credential-bearing, or
whitespace-containing URLs before persisting. The backend rejects malformed
stored arrays explicitly. Legacy IPC entities without the field deserialize
with `[]`. Successful saves patch the matching entity in route model state and
mark it unverified without reloading the package.

External-link text is preceded by a best-effort favicon fetched through
`get_external_favicon`. Rust requests the validated page HTML, parses a
same-origin `rel=icon` from `<head>`, and may fall back to that origin's
`/favicon.ico`. If direct retrieval produces no icon, Rust requests Google's
favicon service with only the original hostname; the page path, query, fragment,
credentials and port are not shared. Google may return a generic icon. Requests
omit credentials and referrers, pin public DNS addresses, reject private or
special-purpose IP ranges and cross-origin redirects, except Google's favicon
endpoint may redirect to HTTPS `t[0-9].gstatic.com/faviconV2`. All requests cap
redirects, time, and response bytes. Rejected or unresolvable direct targets never reach Google.
Rust returns a bounded image data URI; absent or failed
favicons leave the local, theme-aware X/Google marks, Maps pin, or generic globe
in place. Classification uses parsed hostname boundaries (not substring
matching), so `x.com.example.org` remains generic. Valid references open in
the OS browser with `@tauri-apps/plugin-opener`; opener failures are displayed.
No arbitrary schemes can be opened. Favicons are decorative, while link
controls retain accessible names; long URLs wrap within the ticket on mobile.

```mermaid
sequenceDiagram
    actor User
    participant Ticket as ExternalLinksEditor
    participant API as api.js
    participant IPC as get_external_favicon
    participant Page as External page
    participant Icon as Same-origin icon
    participant Google as Google favicon service
    User->>Ticket: Open ticket containing an external URL
    Ticket->>API: getExternalFavicon(url)
    API->>IPC: Invoke validated URL
    IPC->>IPC: Validate URL and pin public DNS addresses
    IPC->>Page: Bounded GET page HTML; no referrer
    Page-->>IPC: HTML response
    IPC->>IPC: Parse same-origin rel=icon from head
    opt Declared icon is usable
        IPC->>Icon: Bounded GET declared icon
        Icon-->>IPC: Image response
    end
    opt No usable declared icon
        IPC->>Icon: Bounded GET /favicon.ico
        Icon-->>IPC: Image response or failure
    end
    opt Direct lookup returned no icon
        IPC->>Google: Bounded GET with original hostname only
        Google-->>IPC: Redirect to permitted gstatic favicon host
        IPC->>Google: Bounded GET image from gstatic
        Google-->>IPC: Image response or failure
    end
    IPC-->>API: Data URI or None
    API-->>Ticket: Render favicon or local site icon
```

### 1.3 Large Package Cost Model

Editing must be independent of package size. On the reference 60,000-entity package the SEQ-04 path is bounded as follows:

| Operation | Cost Model | Implementation Note |
| --- | --- | --- |
| `load_entity_detail` | O(1) | `service::get_*_detail` calls `ensure_entity_row` for the addressed entity only. The previous whole-package `sync_directories_to_db` call was removed from all four getters. |
| `save_*_detail` | O(1) | Same single-entity bootstrap, followed by one upsert and one Markdown write. No workspace reload follows the save. |
| `check_entity_mtime` | O(1), database-free | Stats `{root}/{TYPE}/{uuid}/main.md` directly. The entity id is parsed as a UUID first so it can never inject path segments. The database is consulted only when an entity stores a non-default description path. |

---

## 2. Entity-Level Domain Validation Rules (Rust `entity.verify()`)

Prior to executing SQLite transactions, the Rust backend instantiates the domain model and invokes `.verify()`. If validation fails, persistence is aborted without modifying the database.

* **All entities:** Validate each external `link` URL as defined above.

* **`Fact` & `Experience` Verification:**
* `name` MUST NOT be empty or whitespace-only.
* IF both `start_time` and `end_time` are present, `start_time` MUST be chronologically earlier than or equal to `end_time` ($t_{\text{start}} \le t_{\text{end}}$).


* **`Link` Verification:**
* `source_id` MUST NOT be equal to `target_id` (Self-loop forbidden).


* **`Person` Verification:**
* `name` MUST NOT be empty.
* `security_level` MUST fall within valid bounds ($0 \le \text{level} \le 5$).



---

## 3. Sequence Architecture Chapters

### Participant Lifecycle Legend

* **User**: End user interacting with the JIRA-style Entity Detail Ticket UI.
* **React**: `EntityDetailPage.tsx` (JIRA Task Ticket Interface State Manager).
* **Router**: `React Router` navigation engine.
* **Bridge**: `Tauri IPC Bridge / invoke()`.
* **Rust**: `entity_editor.rs` in Rust backend.
* **Entity**: Rust Domain Entity (`Person`, `Experience`, `Fact`, `Link`).
* **SubExe**: `hasm_markdown.exe` submodule process.
* **DB**: SQLite Database (`hasm.db`).
* **FS**: Local File System (`main.md`).

---

### Chapter 1: Loading entity

Triggered automatically when navigating to `/entity-detail/:entity_type/:entity_id`. Fetches metadata from Rust memory and verifies the target `main.md` via `hasm_markdown.exe` using file-size-based dynamic timeouts, saving the initial file `loaded_mtime_ms`.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (EntityDetailPage.tsx)
    participant Router as React Router
    participant Bridge as Tauri IPC Bridge
    participant Rust as Rust Command (entity_editor.rs)
    participant SubExe as Submodule (hasm_markdown.exe)
    participant FS as File System (Entity Folder / main.md)

    Note over User,FS: Pre-condition: User opened /entity-detail/:entity_type/:entity_id. HasmModel metadata resides in Rust memory.

    React->>React: Mount EntityDetailPage & Set Initial State<br/>{ isEntityLoading: true, isMarkdownVerifying: true, hasExternalChanges: false, isMarkdownDeleted: false }
    
    React->>Bridge: invoke('load_entity_detail', { entityType, entityId })
    Bridge->>Rust: IPC: load_entity_detail(entityType, entityId)
    
    rect rgb(15, 23, 42)
        Note over Rust: 1. Extract Metadata from Rust In-Memory HasmModel
        Rust->>Rust: Lookup entityId in Rust Memory -> Get EntityMeta
    end

    alt Entity Not Found in Memory
        Rust-->>Bridge: Return Err(EntityNotFound)
        Bridge-->>React: Reject Promise
        React->>React: Set State { isEntityLoading: false, isMarkdownVerifying: false }
        React->>Router: navigate('/error-model')
        Note over React,Router: Fallback to Model Error Screen
    end

    rect rgb(15, 23, 42)
        Note over Rust,FS: 2. Calculate Dynamic Timeout & Exec Verification Process
        Rust->>FS: Check main.md File Size (SizeKB) & Get mtime (loaded_mtime_ms)
        
        alt Target main.md File Missing on Disk
            FS-->>Rust: File Not Found Error
            Rust-->>Bridge: Return Err(MarkdownFileNotFound)
            Bridge-->>React: Reject Promise
            React->>React: Set State { isEntityLoading: false, isMarkdownVerifying: false }
            React->>Router: navigate('/error-markdown')
            Note over React,Router: Transition to Error HASM Markdown Page ("Markdown File Deleted")
        end

        Rust->>Rust: Dynamic Timeout = min(3000 + (SizeKB / 100) * 1000, 15000) ms
        
        Rust->>SubExe: Execute Process with Timeout: hasm_markdown.exe verify --path {target_dir_path}
        SubExe->>FS: Read & Parse main.md (YAML FrontMatter + Syntax Verification)

        break On Process Execution Timeout (> Dynamic Timeout ms)
            SubExe-->>Rust: Terminate Child Process
            Rust-->>Bridge: Return Err(MarkdownTimeout { timeout_ms })
            Bridge-->>React: Reject Promise
            React->>React: Set State { isEntityLoading: false, isMarkdownVerifying: false }
            React->>Router: navigate('/error-markdown')
            Note over React,Router: Transition to Error HASM Markdown Page
        end
        
        alt Verification Failed
            SubExe-->>Rust: Return Process Exit Code != 0
            Rust-->>Bridge: Return Err(MarkdownVerificationFailed)
            Bridge-->>React: Reject Promise
            React->>React: Set State { isEntityLoading: false, isMarkdownVerifying: false }
            React->>Router: navigate('/error-markdown')
            Note over React,Router: Transition to Error HASM Markdown Page
        else Verification Succeeded
            SubExe-->>Rust: Return Process Exit Code 0 (OK) + Raw Markdown Content
        end
    end

    Rust-->>Bridge: Return Ok(EntityDetailPayload { metadata, markdownBody, loadedMtimeMs })
    Bridge-->>React: Resolve Promise (payload)
    
    React->>React: Store payload & loadedMtimeMs in State
    React->>React: Set State { isEntityLoading: false, isMarkdownVerifying: false }
    React->>User: Display JIRA-style Entity Detail Ticket View

```

---

### Chapter 2: Save edited entity information

Triggered when the user modifies ticket fields and clicks **"Save"**. Executes Rust domain validation, persists metadata updates exclusively to SQLite (`hasm.db`) within a 5,000ms timeout with automatic transaction rollback on failure, invalidates Rust model verification state (`is_verified = false`), and **remains on the Detail Page**.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (EntityDetailPage.tsx)
    participant Bridge as Tauri IPC Bridge
    participant Rust as Rust Command (entity_editor.rs)
    participant Entity as Rust Domain (Person / Exp / Fact / Link)
    participant DB as SQLite Database (hasm.db)

    Note over User,DB: Pre-condition: User edited ticket metadata fields and clicks "Save".

    User->>React: Click "Save" Button
    React->>React: Validate ordered external URL array; preserve edits on error
    React->>React: Set State { isEntitySaving: true }
    
    React->>Bridge: invoke('save_entity_metadata', { entityType, entityId, metadataPayload })
    Note over React,Rust: Typed save_*_detail dispatch includes detail.link string array
    Bridge->>Rust: IPC: save_entity_metadata(entityType, entityId, metadataPayload)

    %% ----------------------------------------------------
    %% Step 1: Entity-Level Domain Verification in Rust
    %% ----------------------------------------------------
    rect rgb(15, 23, 42)
        Note over Rust,Entity: 1. Entity-Level Domain Validation (Before DB Persistence)
        Rust->>Entity: Instantiate & Call entity.verify()
        
        alt Entity Validation NG (e.g. start_time > end_time)
            Entity-->>Rust: Return Err(EntityValidationError)
            Rust-->>Bridge: Return Err(EntityVerificationFailed)
            Bridge-->>React: Reject Promise
            React->>React: Set State { isEntitySaving: false }
            React->>User: Display Error Popup ("Validation Error: Start time must be earlier than End time")
            Note over React,User: User stays on edit page with input values preserved for correction.
        else Entity Validation OK
            Entity-->>Rust: Return Ok(())
        end
    end

    %% ----------------------------------------------------
    %% Step 2: Persist Metadata to SQLite (hasm.db) with 5,000ms Timeout
    %% ----------------------------------------------------
    rect rgb(15, 23, 42)
        Note over Rust,DB: 2. Persist MetaData to hasm.db
        Rust->>DB: Begin SQLite Transaction & UPDATE entity metadata
        Note over Rust,DB: Persist link as JSON text in the addressed entity row; leave graph linkIds unchanged
        
        break On Save Timeout (> 5,000ms Execution)
            Rust->>DB: ROLLBACK SQLite Transaction
            Rust-->>Bridge: Return Err(SaveTimeout { timeout_ms: 5000 })
            Bridge-->>React: Reject Promise
            React->>React: Set State { isEntitySaving: false }
            React->>User: Display Error Popup ("Save operation timed out. DB changes rolled back.")
        end

        alt DB Persistence Failed (DB Lock / SQL Error)
            DB-->>Rust: SQLite Transaction Error
            Rust->>DB: ROLLBACK SQLite Transaction
            Rust-->>Bridge: Return Err(DatabaseSaveFailed)
            Bridge-->>React: Reject Promise
            React->>React: Set State { isEntitySaving: false }
            React->>User: Display Error Toast ("Failed to save metadata to database.")
        else DB Persistence Success
            Rust->>DB: COMMIT SQLite Transaction
            Rust->>Rust: Set In-Memory HasmModel flag: is_verified = false
        end
    end

    Rust-->>Bridge: Return Ok(SaveResult { entityId })
    Bridge-->>React: Resolve Promise
    
    React->>React: Update Local Form State with saved metadata<br/>Set State { isEntitySaving: false, isDirty: false }
    React->>User: Display Success Toast ("Metadata saved successfully.")
    Note over React,User: Remain on current Entity Detail Page in saved state.

```

---

### Chapter 3: Cancel editing entity information

Triggered when the user clicks **"Cancel"** to discard unsaved edits and revert the ticket form.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (EntityDetailPage.tsx)

    Note over User,React: Pre-condition: User modified fields and clicks "Cancel".

    User->>React: Click "Cancel" Button
    
    alt Form Has Unsaved Changes (isDirty == true)
        React->>User: Render Confirmation Modal ("Discard unsaved changes?")
        
        alt User Selects "Keep Editing"
            User->>React: Click "Keep Editing"
            React->>User: Close Modal & Remain in Edit View
        else User Selects "Discard Changes"
            User->>React: Click "Discard Changes"
            React->>React: Revert Form State to original saved payload<br/>Set State { isDirty: false }
            React->>User: Revert Ticket Form to Original Saved Values
        end
    else Form Is Pristine (isDirty == false)
        React->>User: Remain on Ticket View
    end

```

---

### Chapter 4: Back to Visualizer

Triggered when the user clicks **"Back to Visualizer"**. Navigates to `/visualizer`. If edits were saved previously (`is_verified == false`), `SEQ-03` Guard 2 automatically intercepts and routes to `/loading-model` for re-verification before 3D rendering.

All ticket async operations are scoped to the addressed entity and page
lifetime. Navigating away invalidates pending detail/refresh callbacks, so a
late database or Markdown failure cannot redirect the returned graph to an
error page. Late save/editor-launch completions cannot update a different
ticket. Focus polling catches active errors explicitly, logs them with
`[SEQ-MD-04][MTIME]`, and displays them without an unhandled rejection.
Ticket changes reset the prior ticket's loading/saving/notification state.

Returning without a save reuses the verified route model without a whole-model
reload. Returning after a successful save follows the real protected route into
SEQ-02, retaining the process's own workspace lock as writable. Both paths are
covered by the bounded CI navigation suite and native IPC regression.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (EntityDetailPage.tsx)
    participant Router as React Router

    Note over User,Router: Pre-condition: User clicks "Back to Visualizer" button.

    User->>React: Click "Back to Visualizer" Button
    React->>React: Invalidate ticket lifetime; late callbacks cannot navigate
    
    alt Unsaved Changes Exist (isDirty == true)
        React->>User: Render Confirmation Modal ("Discard unsaved changes before leaving?")
        User->>React: Confirm "Leave Page"
    end

    React->>Router: navigate('/visualizer')
    Note over React,Router: Transition to Visualizer Route (SEQ-03 handles SEQ-02 re-verification if is_verified == false)

```

---

### Chapter 5: Window focus mtime check & refresh entity Markdown

Triggered automatically when the user brings focus back to the HASM app window (e.g., after editing or deleting in an external editor). Performs a non-blocking `mtime` and existence check.

* **Case A (External Edit):** Disk `mtime > lastLoadedMtimeMs` -> Highlights "Refresh Markdown" button with **Amber Alert Style**.
* **Case B (File Deleted):** File missing on disk (`is_deleted = true`) -> Highlights "Refresh Markdown" button with **Red Danger Style** and displays a warning toast.
* **Refresh Execution on Deleted File:** Clicking Refresh on a deleted file rejects with `MarkdownFileNotFound` and routes to `/error-markdown`.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (EntityDetailPage.tsx)
    participant Router as React Router
    participant Bridge as Tauri IPC Bridge
    participant Rust as Rust Command (entity_editor.rs)
    participant SubExe as Submodule (hasm_markdown.exe)
    participant FS as File System (Entity Folder / main.md)

    Note over User,FS: Phase 5.1: Non-blocking Window Focus mtime & Existence Check
    User->>React: Focus / Switch back to HASM App Window
    React->>React: Trigger Window 'focus' Event Listener
    
    React->>Bridge: invoke('check_entity_mtime', { entityType, entityId, lastLoadedMtimeMs })
    Bridge->>Rust: IPC: check_entity_mtime(...)
    Rust->>FS: Query current main.md existence & mtime (< 10ms execution)
    
    alt File Deleted on Disk
        Rust-->>Bridge: Return Ok(CheckMtimePayload { is_modified: false, is_deleted: true, current_mtime_ms: 0 })
        Bridge-->>React: Resolve Promise
        React->>React: Set State { isMarkdownDeleted: true, hasExternalChanges: true }
        React->>User: Highlight "Refresh Markdown" Button (Red Danger Style + Warning Badge)
        React->>User: Display Toast Warning ("Target Markdown file was deleted on disk!")
    else Disk mtime > lastLoadedMtimeMs (External Edit Detected)
        Rust-->>Bridge: Return Ok(CheckMtimePayload { is_modified: true, is_deleted: false, current_mtime_ms })
        Bridge-->>React: Resolve Promise
        React->>React: Set State { hasExternalChanges: true, isMarkdownDeleted: false }
        React->>User: Highlight "Refresh Markdown" Button (Amber Style + Pulsing Badge)
    else Disk mtime Unchanged & File Exists
        Rust-->>Bridge: Return Ok(CheckMtimePayload { is_modified: false, is_deleted: false })
        Bridge-->>React: Resolve Promise (No UI changes)
    end

    %% ----------------------------------------------------
    %% Phase 5.2: User Manual Refresh Execution
    %% ----------------------------------------------------
    Note over User,FS: Phase 5.2: User clicks Highlighted "Refresh Markdown" Button
    User->>React: Click "Refresh Markdown" Button
    React->>React: Set State { isMarkdownVerifying: true }
    
    React->>Bridge: invoke('reload_entity_markdown', { entityType, entityId })
    Bridge->>Rust: IPC: reload_entity_markdown(entityType, entityId)

    rect rgb(15, 23, 42)
        Note over Rust,FS: Verify & Re-read Markdown File (Dynamic Timeout)
        Rust->>FS: Inspect File Existence
        
        alt File missing on disk during reload
            Rust-->>Bridge: Return Err(MarkdownFileNotFound)
            Bridge-->>React: Reject Promise
            React->>React: Set State { isMarkdownVerifying: false }
            React->>Router: navigate('/error-markdown')
            Note over React,Router: Transition to Error HASM Markdown Page ("Markdown File Deleted")
        end

        Rust->>FS: Check main.md File Size (SizeKB) & Fetch current mtime
        Rust->>Rust: Dynamic Timeout = min(3000 + (SizeKB / 100) * 1000, 15000) ms
        
        Rust->>SubExe: Execute Process with Timeout: hasm_markdown.exe verify --path {target_dir_path}
        SubExe->>FS: Read & Parse main.md in Entity Directory

        alt Verification Failed
            SubExe-->>Rust: Return Process Exit Code != 0
            Rust-->>Bridge: Return Err(MarkdownVerificationFailed)
            Bridge-->>React: Reject Promise
            React->>React: Set State { isMarkdownVerifying: false }
            React->>User: Display Toast Error ("Markdown syntax error detected. Refresh aborted.")
        else Verification Succeeded
            SubExe-->>Rust: Return Process Exit Code 0 + Raw Markdown Content
        end
    end

    Rust-->>Bridge: Return Ok(ReloadMarkdownPayload { markdownBody, newMtimeMs })
    Bridge-->>React: Resolve Promise (payload)
    
    React->>React: Update local Markdown content & Update State { lastLoadedMtimeMs: newMtimeMs, hasExternalChanges: false, isMarkdownDeleted: false }
    React->>React: Reset "Refresh Markdown" Button Style to Normal & Set { isMarkdownVerifying: false }
    React->>User: Re-render Ticket View with Fresh Markdown Content & Toast Success