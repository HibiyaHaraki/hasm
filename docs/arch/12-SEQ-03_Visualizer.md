# SEQ-03: HASM 3D Visualizer & Dynamic Creation Controls (Architecture Sequence)

This document details the visual concept, 3D space mapping logic, state validation guards, event-driven layout computation, and **interactive entity creation triggers (Create PERSON, EXPERIENCE, FACT, LINK)** with automatic 3D scene updating.

---

## Local entity search and effect-area flow

The shared visualizer owns search controls, result tables, graph emphasis and
result scoping. Its optional provider receives the full model and query;
without one, it searches names in the supplied model. `VisualizerPage` supplies
the workspace provider and ticket navigation. Search submits `{ modelRoot, model, query }` through
`searchEntities` to the production-registered `search_entities` command.
The snapshot is the full loaded model, not the graph-scoped model. A blocking
worker searches names, each stored Markdown path, and the canonical entity
assets directory recursively. Markdown includes descriptions, aliases and
serialized asset references. Only the documented UTF-8 text extensions are
read, up to 2 MiB each; image/PDF extraction is not performed.
Canonical containment checks and symbolic-link exclusions prevent escaping the
workspace. Results carry `{ entityType, id, title, matches }`; warnings disclose
incomplete file searches. No document corpus is returned. Empty input and worker
errors are explicit. The host ignores abandoned responses and reports a
30-second timeout. Operation logs use `[SEQ-MD-03][SEARCH]`, never the query or corpus.

Searching does not change the graph model or scope. Matched rendered entities
are emphasized, and selecting a result strengthens its emphasis without opening
the ticket. The search table has a separate Show detail action. In 2D the FACT
and search tables have independent toggles; the FACT table defaults on. In 3D
and XY, a toggle shows the results beside the graph. FACTs have no XY marker
and PERSONs have no graph marker; the table identifies unrepresented results.

When matching EXPERIENCEs, FACTs or LINKs are absent from the rendered payload,
a dismissible Show all in Graph popup offers a result scope. The shared
`searchModel.js` retains matched entities, LINK endpoints, FACT memberships,
EXPERIENCE ancestors and owners, plus one deterministic FACT anchor for an
otherwise empty selected timeline when available. Anchor selection prefers
shared FACTs but is heuristic, so the resulting scope is not guaranteed to be
globally smallest; the UI discloses this limitation. It does not expand unrelated
LINKs or descendants. The scope and FACT budgets remain in force; any results
still excluded or lacking geometry are disclosed in the table. Restore previous
graph returns the former scope and camera/scroll state.

Show detail opens the existing typed ticket with full workspace state.
Show effect area calls `entityEffectModel.js`: direct metadata relationships,
selected EXPERIENCE descendants (or PERSON-owned branches and descendants),
their FACTs, and the initial area's incident LINKs/endpoints. LINK expansion
is one pass, not a transitive connected-component search. Ancestors, owners and
timeline anchors provide rendering context. The existing shared component
renders the extracted model through the ordinary native layout command and
retains scope/budget safeguards. Its optional `viewStateRef.getViewState()`
captures the full graph before switching; Show full model restores it.
Ticket route state carries `searchEffect`, `searchQuery`, `fullVisualizerView`
and the current `visualizerView`, always alongside the full `model`.
An entity removed during re-verification clears the effect selection with an alert.

```mermaid
sequenceDiagram
    actor User
    participant Host as VisualizerPage
    participant IPC as search_entities
    participant Files as Workspace Markdown and assets
    participant Graph as hasm_visualizer
    User->>Graph: Search word
    Graph->>Host: Search full loaded model
    Host->>IPC: Full model snapshot, root, query
    IPC->>Files: Contained local reads on worker
    Files-->>IPC: Text or explicit file warnings
    IPC-->>Host: Typed results and warnings
    Host-->>Graph: Typed results and warnings
    Graph->>Graph: Highlight rendered matches and show results
    opt Results outside rendered model
        User->>Graph: Show all in Graph
        Graph->>Graph: Derive result scope and recompute layout
    end
    alt Show detail
        User->>Host: Select result detail
        Host->>Host: Open typed ticket with full workspace
    else Show effect area
        User->>Host: Select result effect area
        Host->>Graph: Capture full view; render extracted model
        User->>Host: Show full model
        Host->>Graph: Restore full model and view
    end
```

## 1. Visual & Conceptual Metaphor: Git-like 3D Timeline

### Entity marks (REQ-03-RULE-023)

The logo generator draws a person silhouette, branching timeline, concentric
fact marker, and connected endpoints. Its transparent SVGs live in the shared
visualizer's nested `hasm_logo` submodule and are used as current-color masks.
Hosts initialize submodules recursively and supply sibling color-pattern and
logger modules; sample graphs use the existing JavaScript layout without Tauri.
Hover tooltips and the
standalone inspector replace bracketed entity types with labeled icons; unknown
types remain visible as text. The host creation selector reuses the same marks
without visible type names and retains accessible button names. Graph geometry,
selection, IPC and serialized entities do not change.

### Instant and Interval FACTs (REQ-03-RULE-022)

The existing FACT identity and `occurredAt` start remain unchanged. The approved
optional `endTime` extension is loaded from SQLite, not parsed from Markdown.
Equal normalized timestamps or a missing end represent an Instant. A later end
represents an Interval; invalid or reversed intervals fail layout explicitly.
Native `compute_visualizer_layout` and the package's JS fallback expand every
interval into start/end events before computing branch extents. Both endpoints
retain the FACT UUID, direct/reflected status, `factEndpoint` (`start`/`end`),
and `factTime` for labels. Instant nodes omit `factEndpoint`.

When any interval is present, all endpoint events are sorted by absolute
timestamp, UUID, then start-before-end. SequentialIndex uses successive slots;
Linear uses `(1 + elapsedDays/30) * step`, and Logarithmic uses
`(1 + log10(elapsedDays+1)) * step`. Without intervals, existing mapping remains.
Each placement emits one `FACT_INTERVAL` line joining its endpoints. SVG draws
a noninteractive 10px band at alpha 0.22; Three.js uses a thin transparent tube
at the same alpha, with depth writes disabled. The band/tube is wider than the
EXPERIENCE trunk so it remains visible without hiding other markers.

LINK generation expands each entity pair over its direct point sets: one point
for an Instant, two for an Interval. This produces two Instant/Interval lines
or four Interval/Interval lines with the original LINK ID. `linkGeometry`
preserves each line's FACT coordinate instead of resolving all copies by UUID
to the final node; EXPERIENCE coordinates remain viewport-aware.

Both title tables and SVG use endpoint-aware row keys (`UUID` and `UUID:end`).
Reflections share these rows, and either endpoint still opens the same FACT.
Render budgeting keeps/drops complete FACT groups, including reflections, so
no orphan end or duration span remains. XY distribution still aggregates FACT
relationships onto EXPERIENCEs. See EVAL-03 interval IPC and renderer cases.

The HASM 3D Visualizer represents life experiences and activities in a three-dimensional space by leveraging a **Git Branch & Commit metaphor**:

* **PERSON (No Dedicated Line):** `PERSON` does not render its own node, mesh, or line. Each `EXPERIENCE` node carries its owning PERSON's name, so hovering or clicking an EXPERIENCE trunk also identifies the PERSON it belongs to.
* **EXPERIENCE (Git Branches):** Each `EXPERIENCE` entity is rendered as a continuous parallel line fixed on the **XY plane** and extending along the **Z-axis**, without a separate node mesh. Hovering or clicking the line identifies the EXPERIENCE and its owning PERSON.
* **FACT (Git Commits):** An Instant FACT uses one marker; an Interval uses start/end markers joined by the translucent duration span above. Direct placements use solid spheres/circles, and ancestor reflections use hollow rings/circles.
* **LINK (Relationships):** Every unordered pair of distinct, renderable FACT/EXPERIENCE endpoints in a LINK is emitted as a straight dashed line in both 2D (SVG paths) and 3D (Three.js lines). Four eligible endpoints produce six segments. PERSON, missing endpoints, and EXPERIENCEs without a timeline are excluded without discarding other valid pairs; repeated endpoint IDs do not create duplicate or self segments. FACT-FACT segments connect direct FACT projections. FACT-EXPERIENCE segments attach to the nearest visible timeline point; EXPERIENCE-EXPERIENCE segments start nearest the viewport center on the source timeline and end nearest that point on the target timeline. View changes recompute attachments. Every segment carries the original LINK ID for ticket navigation and endpoint `fromId`/`toId` for geometry and hover. Highlighting uses separate node-level `linkedEntityIds`, so highlighted FACTs alone do not prove that LINK geometry resolved.
* **Creation Toolbar:** Persistent 3D control bar providing direct access to **`Create PERSON`**, **`Create EXPERIENCE`**, **`Create FACT`**, and **`Create LINK`** modals.

### Coordinate Policy

The current coordinate policy is intentionally isolated in `src-tauri/src/hasm/visualizer_commands.rs` for later mathematical revision.

1. **Z-axis is time:** FACTs are globally sorted by persisted `FACT.occurred_at` (ISO8601). Earlier dates receive lower Z coordinates.
2. **Time scale:** `Linear` scales the calendar delta from the earliest FACT, `Logarithmic` applies $\log_{10}(\Delta t + 1)$, and `SequentialIndex` assigns equal spacing after chronological sorting. `SequentialIndex` is the default `TimeScaleMode`.
3. **Hierarchical relationship-aware XY layout:** every EXPERIENCE receives a fixed `(x, y)` coordinate. For parent depth $d$, $x=6d$. Parent/child edges have weight 4, EXPERIENCE-to-EXPERIENCE LINK pairs weight 3 per LINK, and shared direct FACT or FACT-to-FACT LINK owner pairs weight 1 per relationship. At each depth, initialize the order from each EXPERIENCE's parent centroid, then perform six deterministic weighted-barycenter sweeps. The barycenter includes a weight-4 anchor for each positioned parent and the other positioned relationship neighbors; a parent edge is not counted twice, while additional LINKs between the same parent and child remain in the relationship sum. The layer center is the mean parent centroid (or 0 for a parentless layer), and final Y coordinates are shifted so the layer mean remains at that center. For adjacent EXPERIENCEs in the resulting order, let $w_i$ be their accumulated relationship weight and use lane gap $g_i=2+\frac{2}{1+\ln(1+w_i)}$; unrelated neighbors remain 4 units apart and stronger intimacies approach a 2-unit minimum. This hierarchical barycentric layout keeps children around their parents, pulls related EXPERIENCEs into neighboring lanes, and gives stronger or repeated LINKs smaller gaps. UUID order resolves equal barycenters, so positions are deterministic. Each EXPERIENCE trunk is straight and parallel to Z, beginning at its first FACT and ending at its final FACT; an EXPERIENCE without a FACT has no trunk. PERSON has no coordinate or line of its own.
4. **Smooth branching and merging:** `parent_experience_ids` declares each incoming parent. At the child EXPERIENCE's first FACT Z coordinate, a curved `BRANCH_OUT` connector runs from every parent trunk to the child trunk. At its final FACT Z coordinate, a curved `BRANCH_MERGE` connector returns to every parent. Multiple parents produce both connectors per parent.
5. **Recursive FACT reflection:** a FACT is placed on every directly related EXPERIENCE and all of that EXPERIENCE's recursive ancestors, so child commits remain visible on their parent timelines.
6. **Z-axis timeline, no xy-plane grid:** the xy-plane no longer renders a grid/border. Instead, a single Z-axis timeline is drawn beside the graph with a tick at every distinct FACT Z coordinate and a label showing that FACT's `occurred_at` date (or its sequence number as a fallback). Tick positions come directly from the FACT Z coordinates already produced by the selected `TimeScaleMode`, so the timeline adapts automatically to `Linear`, `Logarithmic`, or `SequentialIndex`.
7. **Visible-model and relationship-aware EXPERIENCE colors:** layout receives the model only after PERSON/EXPERIENCE scoping and the FACT budget. The FACT budget is applied before layout in both 2D and 3D; it keeps at most `maxRenderedNodes` FACTs (default 1,200), their EXPERIENCE ancestors, required owner PERSONs, and fully contained LINKs. After layout, the same FACT projection budget is enforced before scene creation. Color calculations use only EXPERIENCE/FACT IDs in the rendered payload and the already scoped/budgeted model. For each visible EXPERIENCE $E_i$, degree $d_i$ counts each unique visible parent/child edge, each visible EXPERIENCE-to-EXPERIENCE LINK pair, each direct visible EXPERIENCE-to-FACT membership, and each visible FACT-to-FACT LINK pair once for every visible EXPERIENCE directly associated with either endpoint. Multi-endpoint LINKs contribute each distinct rendered pair; duplicate IDs, missing endpoints, self-relationships, and off-scope or withheld entities are ignored. Separate relationships count independently, even when they connect the same entities. Let $d_{\max}=\max_i d_i$ and $c_i=\frac{\ln(1+d_i)}{\ln(1+d_{\max})}$, or $0$ when $d_{\max}=0$. Visible parent/child edges form lineage components; sort their lexicographically smallest UUIDs. Within each component, a deterministic breadth-first traversal starts at that UUID and visits visible relationship neighbors by descending accumulated relationship weight, then UUID; any unvisited IDs are appended in UUID order. For $N$ visible EXPERIENCEs and palette rank $r_i$, assign hue $H_i=360°(r_i+\frac{1}{2})/N$. This distributes colors across the full wheel while placing relationship neighbors at nearby palette positions. Let $t_i=d_i^{depth}/d_{\max}^{depth}$, or $0$ when maximum visible depth is 0. Saturation is $55\%+30\%c_i$ and lightness is $70\%-16\%c_i-8\%t_i$. Convert HSL to HEX, then adjust the result to WCAG AA contrast (ratio ≥ 4.5) against the active background. FACT markers use their EXPERIENCE's pre-contrast HSL color blended 40% toward the theme's text color, then receive the same contrast adjustment. The shared `threeCommitGraph.js` maps feed the 3D renderer, SVG renderer, EXPERIENCE distribution, detail graph, and detail-reference badges; every occurrence of an entity within one graph uses the same color.
8. **Visual emphasis and relationship hover:** EXPERIENCE trunks and their branch/merge curves are rendered as bold tube geometry; FACT-to-FACT links remain normal thin lines. Hovering a FACT or EXPERIENCE changes the color of its linked rendered FACTs and parent EXPERIENCE trunks. Direct FACT cubes are opaque; recursively reflected FACT cubes use opacity $\alpha = 0.32$.

The persisted model currently represents child relationships through each child’s `parent_experience_ids`; no duplicated `child_ids` column is required.

The Rust layout derives EXPERIENCE `personName` from distinct direct and
recursive parent owners, preserving parent traversal order and ignoring nil,
missing, and cyclic relationships. The host adds only missing owner PERSON
context for scoped ancestor branches before the existing layout invoke; the
graph selection and persisted model are not changed. The shared visualizer
displays the returned names in 2D and 3D EXPERIENCE trunk tooltips.
When the 2D FACT layout budget is applied, the shared visualizer retains
ancestor EXPERIENCEs and their owner PERSON context for the retained FACTs.

### Scene Navigation

The Three.js canvas uses `OrbitControls`: mouse wheel zooms, left-drag orbits the camera, right-drag pans, and touch input supports orbit/pinch navigation. Node raycasting remains active for stationary hover and click selection.

For a new 3D view, the renderer fits a perspective camera to the rendered nodes,
line endpoints and curve controls, with space for labels and the timeline. It
looks horizontally across the XY plane with positive Z (later time) upward.
The fit uses the viewport aspect ratio and projected bounds rather than a
bounding sphere, so the timeline uses the available graph height. Its
clipping and orbit distance limits adapt to the graph size. In 3D the toolbar's
XY top view button fits the same graph from positive Z, with positive Y upward,
to reveal EXPERIENCE distribution. Automatic views refit on resize until the
user starts camera navigation; restored camera states are not overridden.
The button is unavailable while the 3D renderer is not ready. Existing render
budgets and scope limits still determine which graph elements are displayed.

The separate XY EXPERIENCE distribution mode uses the layout's EXPERIENCE
XY coordinates, including EXPERIENCEs without FACTs. It draws parent/child
relationships as solid lines and LINKs as selectable dashed curves. For each
pair of distinct LINK endpoints, EXPERIENCE endpoints remain themselves and
FACT endpoints project to every directly associated scoped EXPERIENCE; pairs
on the same EXPERIENCE form loops. Duplicate projected pairs within one LINK
are collapsed, while separate LINKs remain separately selectable. PERSON,
missing and unassociated FACT endpoints do not produce projected segments.
No FACT markers or table are displayed. The view and ticket navigation retain
the existing scope, layout and workspace state.

---

## 2. Sequence Architecture Chapters

### Navigation and Watchdog Ownership

After the temporary demo is verified and its first layout succeeds,
`VisualizerPage` opens a four-step Joyride tour covering workspace and
entity creation, entity detail navigation, and the ticket's Extended commit
graph. The workspace step warns that switching deletes the demo and its edits;
the other steps spotlight the entity creation control or graph. Back, Next,
Finish, Skip and Escape do not navigate or mutate the model. The frontend
records the demo path in session storage when the tour first opens, so returning
from a ticket does not restart it; **Replay tour** is available on that demo's
graph. The tour is not shown for other workspaces or a failed layout. All
tour colors use the active theme; no visualizer submodule changes or IPC
contracts are required.

`HasmVisualizerComponent` accepts an optional `initialViewState` and returns a
snapshot as the second node-selection callback argument. `VisualizerPage` carries
it as `visualizerView` in full workspace route state. Detail navigation and return,
including SEQ-02 re-verification after saving, retain this context. Filters,
PERSON/EXPERIENCE scope, 2D/3D mode and renderer scroll/camera positions are restored
on remount, without global browser storage or changes to serialized entities.
Settings snapshots do not change renderer callback identity when a filter changes;
failed layout changes must keep the previous scene intact.

The EXPERIENCE scope uses the standalone `ExperienceMultiSelect`: one field
with removable badges opens a dropdown, focusing its top-row search input
above the filtered options. The same design is reused by creation and ticket
relationship selectors. An empty
search displays every EXPERIENCE allowed by the PERSON scope; a trimmed,
case-insensitive title query filters the list. Selected titles remain visible
as removable badges while searches change. EXPERIENCE badges include the
decorative, text-colored canonical EXPERIENCE mark; the shared FACT picker does
not use this mark. Scope IDs and layout IPC remain
unchanged. Escape first closes the search list, then closes the scope panel.

SequentialIndex rendering deduplicates FACT projections by UUID and XY EXPERIENCE
position before creating SVG circles, preferring direct markers. Distinct branch
placements and ancestor reflections remain intentional. Unique title rows prefer
a directly recorded projection rather than whichever reflection appears first.
FACT tooltip badges resolve exactly one EXPERIENCE from the hovered marker's
position, in both 2D and 3D. Table badges name the representative direct EXPERIENCE
before the FACT title on the same line, separated by a space. The host supplies
EXPERIENCE ticket URLs; badge activation selects that EXPERIENCE through the
existing snapshot-preserving navigation callback, not the surrounding FACT row.
Badges show the decorative EXPERIENCE mark in their contrast-safe text color,
share the branch color,
replace the table's redundant color-only dot without changing graph markers,
and scale within the existing synchronized row height. Detail graphs reuse the
same badge component without changing entity selection or serialized shapes.
The 2D renderer also exposes each EXPERIENCE lane title as a keyboard-accessible
button when a selection callback exists, including for empty timelines. It sends
the original EXPERIENCE node through the same callback and view-state snapshot
as graph selection. Without a callback the title remains noninteractive.

`VisualizerPage` owns a page lifetime and the identity of the current layout
request. Only a pending current request may consume progress or reset the
10-second watchdog. Completion, failure, supersession, and leaving the page
invalidate that identity. Late progress after completion is ignored: it must
not restart a timer and incorrectly route a rendered graph to `/error-model`.
Late failures from abandoned requests are logged at debug level and cannot
change the current route. Genuine current-request failures and stalls retain
their existing error/filter-reversion behavior.

Progress listeners resolving after cleanup are disposed immediately, including
React StrictMode's setup/cleanup replay. Lifetime setup uses a layout effect
because the shared visualizer starts layout in its child passive effect.
The host supplies callbacks without changing native event payloads.
Node-to-ticket navigation preserves the full workspace route state, including
read-only and warning information.

### Implemented Module Mapping

The current implementation owns the entire visualizer surface in the reusable `src/hasm_visualizer` package: `HasmVisualizerComponent.jsx` (toolbar, PERSON/EXPERIENCE scope selection, 2D/3D switching, scene lifecycle), `threeCommitGraph.js` and `twoCommitGraph.js` (Three.js scene ownership and node interaction), `layoutFilter.js` (filter state), `modelScope.js` (scope narrowing), and `layoutCalculator.js` (a client-side layout kept in parity with Rust for hosts without a Tauri backend). `src/pages/VisualizerPage.jsx` is a thin host: it supplies the loaded model, the Rust-backed `computeLayout` callback with IPC progress and watchdog handling, node-click routing, and the SEQ-03 header/overlay slots. The previous duplicate under `src/features/visualizer/` was removed. Rust returns generic `Node3dGeometry` and `Line3dGeometry` from `src-tauri/src/hasm/visualizer_commands.rs`; LINK lines carry endpoint IDs (`fromId`, `toId`) as well as coordinates so the shared renderer can resolve the relationship. Coordinate policy is intentionally isolated there for later revision.

### 2D Lane Width and Z Scale

In `SequentialIndex`, the SVG graph and HTML FACT/Time table share lane geometry from `graph2DLayout.js`.
The graph pane width is `21 + max(1, laneCount) * 56 + 10` CSS pixels, reserving space for
the last EXPERIENCE label before the table. The table fills the remaining width; the split
graph pane scrolls horizontally when the lanes exceed the available width.
No percentage-based width or lane-count cap may clip the rightmost lanes.

In 2D, successful layout completion commits geometry, time mode, and Z scale together. SequentialIndex table row height
is `30 * zScaleFactor` pixels; the renderer uses the measured table row/header dimensions to
align FACT dots and branch endpoints. Rejected layout requests retain the previous geometry
and time/row scale. SequentialIndex preserves newest-first, equally spaced rows. Its vertical
scrolling remains owned by the FACT table and is mirrored synchronously to the SVG.

`Linear` and `Logarithmic` show the optional FACT table independently of the timeline;
unlike SequentialIndex, its rows are not aligned to graph positions. A left-hand Y-axis projects the successful
layout's Z coordinates into SVG pixels, newest at the top, retaining linear/logarithmic
distance ratios. Distinct FACTs at the same time and ancestor reflections share Y. Markers,
branch endpoints, connectors, and LINK resolution use the same projection. Axis ticks use
distinct FACT Z values and date labels; overlapping labels are omitted without moving ticks.
The axis reserves 190 CSS pixels before the unchanged lane geometry. FACT names and dates
are available on marker hover, and marker clicks retain ticket navigation. The graph owns
native vertical scrolling in these modes; its EXPERIENCE/time header stays fixed. Z scale
multiplies the timeline extent (at least eight row heights), not the distance ratios.
No IPC payload or 3D behavior changes.

### Scope Selection and Render Budget (Large Packages)

The graph controls use a compact, wrapping toolbar, ordered as optional sample
package, Scope, View (2D/3D), Time scale, Z scale with numeric output, and host
actions. The Scope trigger always shows the current entity count. PERSON and
EXPERIENCE multi-selects, their All/None actions, and Clear scope live in an
initially closed overlay panel rather than expanding the toolbar. The panel is
bounded by the viewport with internal scrolling for large lists; opening it
does not move the graph or request a new layout. Done, Escape, the trigger, and
outside pointer interaction dismiss it without clearing selections. Done and
Escape return focus to the trigger. Controls remain labeled and keyboard
reachable; the trigger exposes `aria-expanded`/`aria-controls`, and view buttons
expose their pressed state. On narrow windows, controls form a two-column grid
with full-width sample/scope controls; the graph retains its own scrolling.

A 60,000-entity package cannot be laid out or rendered whole, so the visualizer narrows and budgets the model **before** layout rather than trimming geometry afterwards:

| Stage | Mechanism | Location |
| --- | --- | --- |
| **Scope prompt** | An unscoped model above `scopePromptThreshold` (default 2,000 entities) is not laid out. A selected scope retaining more than the threshold number of PERSON, EXPERIENCE, and LINK records also prompts for a narrower scope. | `HasmVisualizerComponent.jsx` |
| **Scope narrowing** | `scopeModel(model, { personIds, experienceIds })` expands descendants from the selected EXPERIENCEs, then adds ancestors for connectivity without expanding those ancestors into sibling branches. FACTs follow those branches; additional PERSON-owned FACTs are included only without an explicit EXPERIENCE selection. Only fully contained LINKs are retained. Accessors read both camelCase (Tauri) and snake_case (bundled samples). | `modelScope.js` |
| **Composed controls** | The EXPERIENCE option list is filtered by the PERSON selection, and EXPERIENCE selections outside a newly chosen PERSON set are dropped automatically. The PERSON control is hidden when fewer than two PERSONs exist. | `HasmVisualizerComponent.jsx` |
| **Pre-layout FACT budget** | `limitModelForLayout(scopedModel, maxRenderedNodes)` (default 1,200) limits the FACT input in all views before Rust or JavaScript layout, retaining only the selected FACTs, their EXPERIENCE ancestors, required owner PERSONs, and fully contained LINKs. | `HasmVisualizerComponent.jsx` |
| **Render-payload node budget** | `limitRenderedNodes(payload, maxRenderedNodes)` (default 1,200) caps the total render-payload node count in all views, keeps EXPERIENCE/PERSON nodes, trims FACT projections to fit, and reports withheld FACT nodes. | `threeCommitGraph.js` |
| **Timeline budget** | Z-axis ticks are evenly sampled to at most `MAX_TIMELINE_TICKS` (60) and label textures are cached by text and color, instead of one canvas-backed sprite per distinct FACT timestamp. | `threeCommitGraph.js` |
| **GPU allocation** | All FACT commits share one `BoxGeometry`; only materials differ per node. | `threeCommitGraph.js` |
| **Argument-limit guard** | The timeline maximum uses `reduce` rather than `Math.max(...spread)`, which throws past roughly 100,000 arguments. | `threeCommitGraph.js` |

The scope is intentionally **not** part of `LayoutFilterRequest`: the component narrows the model and passes the unchanged `{ timeScaleMode, zScaleFactor }` filter to `compute_visualizer_layout`, so the Rust IPC contract is untouched.

### Chapter 1: Initial View Load, State Validation Guards & Async Progress Streaming

Triggered automatically when the user navigates to `/visualizer`. Spawns a background worker thread for layout calculation and emits `visualizer-layout-progress` events.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (VisualizerPage.tsx)
    participant Router as React Router
    participant Bridge as Tauri IPC Bridge / listen()
    participant Rust as Rust Command (visualizer.rs)
    participant Model as HasmModel (In-Memory)

    Note over User,Model: Pre-condition: User attempts to load /visualizer route.

    React->>Bridge: Setup Event Listener: listen('visualizer-layout-progress')
    React->>React: Mount VisualizerPage & Set Initial State<br/>{ isDataLoading: true, layoutProgress: 0, loadingMessage: "Initializing 3D Engine...", viewMode: "2d" }
    React->>React: Initialize Default Filter State:<br/>{ timeRange: [Min, Max], securityLevel: All, timeScaleMode: "SequentialIndex", zScaleFactor: 1.0 }
    
    React->>Bridge: invoke('compute_visualizer_layout', { filter: initialFilter })
    Bridge->>Rust: IPC: compute_visualizer_layout(filter)

    %% Guard Check
    break On Missing HasmModel in Rust Memory (code: "ERR_NO_ACTIVE_MODEL")
        Rust-->>Bridge: Return Err(ModelError { code: "ERR_NO_ACTIVE_MODEL" })
        Bridge-->>React: Reject Promise
        React->>Router: navigate('/select')
    end

    %% Async Layout Stream
    rect rgb(15, 23, 42)
        Note over Rust,Model: Background Layout Calculation (tokio::task::spawn_blocking)
        Rust->>Model: Filter & Calculate 3D Coordinates (XY Branches & Z-Axis)
        Rust-->>Bridge: emit('visualizer-layout-progress', { current, total, percentage, message })
        Bridge-->>React: Update Progress Bar Overlay State
    end

    Rust-->>Bridge: Return Ok(RenderPayload { nodes3D, lines3D, warnings })
    Bridge-->>React: Resolve Promise (renderPayload)
    
    React->>React: Initialize Three.js Scene, Camera, Lights & Add Meshes
    React->>User: Render Initial 3D World Scene

```

---

### Chapter 2: Interactive Entity & Link Creation Triggers (Visualizer UI Actions)

Triggered when the user clicks **"Create PERSON"**, **"Create EXPERIENCE"**, **"Create FACT"**, or **"Create LINK"** from the Visualizer Toolbar. Invokes the `SEQ-08` creation pipeline and automatically triggers a layout re-computation (`compute_visualizer_layout`) upon successful creation to render the new node/spline smoothly.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (VisualizerPage.tsx / Canvas)
    participant Modal as Creation Modal (CreateEntityModal / CreateLinkModal)
    participant Bridge as Tauri IPC Bridge
    participant Rust as Rust Engine (entity_commands.rs / visualizer.rs)

    Note over User,Rust: User is viewing 3D Scene and wants to add a new Entity or Relationship.

    alt Option A: Create PERSON / EXPERIENCE / FACT
        User->>React: Click "Create PERSON" / "EXPERIENCE" / "FACT" Button
        React->>Modal: Open Target Entity Creation Form Modal
        User->>Modal: Input Name, Description, Dates & Submit
        
        Modal->>Bridge: invoke('create_person' / 'create_experience' / 'create_fact', payload)
        Note over Bridge,Rust: Hand-off to SEQ-08 Chapter 2 (SQLite Insertion & UUID Folder Scaffolding)
        Rust-->>Bridge: Return Ok(EntityCreationPayload)
        Bridge-->>Modal: Resolve Promise
        Modal->>React: Close Modal & Trigger Graph Re-layout Event

    else Option B: Create LINK (Connect 2 Nodes)
        alt Via Toolbar Click
            User->>React: Click "Create LINK" Button
            React->>Modal: Open Create Link Form Modal (Select Origin & Target Dropdowns)
        else Via Direct 3D Canvas Drag/Selection
            User->>React: Click Origin Node + Shift-Click Target Node in 3D Canvas
            React->>Modal: Open Create Link Modal Pre-populated with Selected Node IDs
        end

        User->>Modal: Select Link Type & Click "Connect"
        Modal->>Bridge: invoke('create_link', createLinkPayload)
        Note over Bridge,Rust: Hand-off to SEQ-08 Chapter 3 (Link Validation & SQLite Persistence)
        Rust-->>Bridge: Return Ok(EntityCreationPayload)
        Bridge-->>Modal: Resolve Promise
        Modal->>React: Close Modal & Trigger Graph Re-layout Event
    end

    %% Automatic 3D Re-layout Execution
    rect rgb(15, 23, 42)
        Note over React,Rust: Re-fetch Updated Graph Geometry
        React->>Bridge: invoke('compute_visualizer_layout', { filter: activeFilter })
        Bridge->>Rust: Compute Layout with New Entity Included
        Rust-->>Bridge: Return Ok(UpdatedRenderPayload)
        Bridge-->>React: Resolve Promise
        React->>React: Update Three.js Scene Meshes & Splines
        React->>User: Display Toast Success & Smoothly Animate Camera to New Entity Node
    end

```

---

### Chapter 3: Node Hover & Click Navigation

Triggered when hovering or clicking a 3D Mesh in the Canvas.

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant React as React (Three.js Canvas)
    participant Router as React Router

    alt Pointer Hover over Mesh
        User->>React: Hover Pointer over 3D Node/Line
        React->>User: Display Floating 2D Tooltip (Name, Dates, Type)
    else Pointer Click Mesh
        User->>React: Click 3D Node Mesh
        React->>Router: navigate('/entity-detail/' + entity_type + '/' + entity_id)
        Note over React,Router: Transition to Dedicated Entity Detail Page (SEQ-04)
    end

```