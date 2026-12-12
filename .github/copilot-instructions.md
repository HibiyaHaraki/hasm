# HASM Markdown Copilot Guidance

## Documentation Is the Source of Truth

- Start by reviewing [`docs/`](docs/), especially:
  - [`docs/arch/01-system-overview.md`](docs/arch/01-system-overview.md) for the screen flow design, sequence mapping, React routing, state architecture, and complete CRUD / graph-binding lifecycle across the HASM Desktop Application.
  - [`docs/arch/02-directory-structure.md`](docs/arch/02-directory-structure.md) for module ownership and APIs.
  - [`docs/arch/00-hasm_model-structure.md`](docs/arch/00-hasm_markdown-structure.md) for the storage layout, relational database schema (hasm.db), and the in-memory Rust domain model for the Human Activity Structuring Model (HASM).
  - [`docs/arch/`](docs/arch/) for detailed sequence diagrams and explanations.
  - [`docs/eval/`](docs/eval/) for test cases.
  - [`docs/req/`](docs/req/) for requirements derived from the architecture documents.
- Write all changes under [`docs/`](docs/) in English.
- When behavior or data flow changes, update the corresponding architecture, requirement, and evaluation documentation in the same change. Keep sequence diagrams, implementation comments/logs, and tests consistent.

## Boundaries and Dependencies

- Ask for approval before modifying a Git submodule, including `src/hasm_color_pattern`, `src/hasm_logger`, or `src-tauri/src/hasm_logger`.
- Do not change generated artifacts or build output unless the task explicitly requires it.
- Preserve the existing React/Vite frontend and Rust/Tauri backend separation. Place code in the owning module described by the directory-structure documentation.

## Implementation Practices

- Make focused, minimal changes; do not mix unrelated refactors with feature or bug-fix work.
- Maintain existing public interfaces and serialized data shapes unless the requirement explicitly changes them.
- Handle errors explicitly; avoid panics, unchecked assumptions, and silent failure for filesystem, archive, IPC, and workspace-lock operations.
- Add concise comments to relate non-obvious logic to the relevant `SEQ-MD-*` architecture flow.
- Follow [`docs/traceability.md`](../docs/traceability.md): every exported JS function/class/component, Rust `pub` item, and Tauri command MUST carry at least one `[REQ-xx-...]` requirement tag in the comment block directly above its declaration, and every requirement MUST keep at least one positive and one negative test case in [`docs/eval/`](../docs/eval/). `npm run test:traceability` enforces this; regenerate [`docs/traceability-matrix.md`](../docs/traceability-matrix.md) with `npm run build:traceability` whenever requirements, tests, or tags change.
- Add sequence-tagged logs at important operation boundaries so execution can be compared with [`docs/arch/`](docs/arch/), for example `[SEQ-MD-01][IMPORT]`.
- Always use the shared `hasm_logger` functions for application logging. Use the JavaScript logger in `src/hasm_logger`, the Rust logger in `src-tauri/src/hasm_logger`, and the Python logger when working in Python. Do not add ad hoc logging frameworks or raw `console` logging for application events.
- Never log secrets, credentials, or unnecessary full document/asset contents.

## Testing and Validation

- Add or update focused tests when changing observable behavior, especially for documented evaluation cases.
- Run the narrowest relevant check first. Available checks include:
  - `npm run test:eval-01`
  - `npm run test:eval-02`
  - `npm run test:eval-03`
  - `npm run test:eval-04`
  - `npm run test:eval-05`
  - `npm run test:traceability` (requirement / test / code traceability gate)
  - `npm run tauri:build`
  - `npm run build:frontend`
  - `npm run test:seq-md`
- Keep tests deterministic and avoid relying on local absolute paths, timing-sensitive behavior, or network access.
- Report validation run results and any checks that could not be run.
- Logging format of the test script is fixed
  - If test fail, please provide detail error messages
  - IF test pass, please return RESULT, TEST ID, and TEST NAME
- Please check the test coverage. I faced issue that Rust test is done but the invokle is not tested therefore GUI function does not work. 

## CSS and Component Library Conventions

- The frontend uses `react-bootstrap` (with `bootstrap/dist/css/bootstrap.min.css` imported once in `src/App.jsx`) for structural and interactive UI primitives: `Container`, `Row`/`Col`, `Card`, `Form`/`Form.Group`/`Form.Control`/`Form.Select`/`Form.Check`, `Button`, `Navbar`/`Nav`, `ProgressBar`, `Badge`, `InputGroup`. Prefer these over hand-rolled `<div>`/`<input>`/`<select>`/`<button>` markup for new UI.
- Give every `Form.Group` a `controlId` so `Form.Label` stays programmatically associated with its control (required for accessible queries and screen readers).
- When a field offers exactly two fixed, mutually exclusive choices, use an accessible labeled toggle switch rather than a dropdown (for example, FACT Instant/Interval).
- When a page-root needs the "main" landmark role (tests and accessibility rely on it), render the top-level `Container` with `as="main"`.
- CSS is co-located per component/page instead of large shared stylesheets: each `.jsx` file that needs bespoke, non-Bootstrap styling (theme-variable colors, the "paper" panel look, animations, etc.) imports its own same-named `.css` file next to it (e.g. `src/pages/LoadingModelPage.jsx` + `src/pages/LoadingModelPage.css`).
- A small number of intentionally shared partials exist for style patterns reused by several pages/components in the same folder — keep these narrowly scoped and documented at the top of the file:
  - `src/App.css`: global reset, `:root` theme variables, and Bootstrap control re-theming (`.form-control`, `.form-select`, `.btn-hasm-primary`, `.btn-hasm-outline`) so every page inherits the active color pattern from `hasm_color_pattern`.
  - `src/pages/PanelCard.css`: the shared centered "paper" card layout (`.panel-layout`, `.panel-card`, `.sequence-label`, `.validation-message`, etc.) used by the boot/error/selection-style pages.
  - `src/pages/EntityFormPage.css`: shared entity-type selector spacing used by `EntityCreatePage` and `ModelInitializationPage`.
- Do not duplicate CSS that a submodule component already owns. `src/hasm_visualizer` (a Git submodule) ships its own `visualizer-design.css` for `.graph-stage`/`.graph-progress`/`.graph-tooltip`/etc.; host pages must not redefine those classes.
- Use `Button`/inputs' `className` (not inline `style`) for theme-color overrides, keeping the CSS-variable-driven theming from `src/hasm_color_pattern` intact.

## UI Design Policy

  The canonical UI policy is [`docs/design-policy.md`](../docs/design-policy.md). Apply it to every page, state, dialog, and responsive breakpoint:

  - Design for Serenity, Paper and Ink, and Mathematical Minimalism. Use generous whitespace, crisp geometric borders, restrained motion, and a calm high-end writing atmosphere.
  - Use `Yu Mincho`, `游明朝`, `Georgia`, or `serif` for editor, Markdown preview, and body content. Keep at least `0.03em` letter spacing and `1.7` to `1.8` line height for serif content.
  - Avoid flashy animation, bright primary colors, generic flat UI, decorative blobs, purple-on-white defaults, nested cards, and oversized marketing layouts.
  - Use the `src/hasm_color_pattern` APIs. Define theme values as CSS Custom Properties at `:root`; all chrome, inputs, editor text, dialogs, assets, and `markdown-it` preview must use those variables immediately.
  - Do not use pure black or pure white as base surfaces. Preserve readable contrast across every pattern.
  - Pair every text foreground with its actual rendered background: normal text must meet WCAG AA contrast (at least 4.5:1) in every palette. Explicitly theme native `<select>` options and custom suggestion menus with readable foregrounds and opaque surfaces; do not rely on browser defaults. Keep labels and state text readable in both active and inactive control states.
  - Render per-item removal actions as a red cross-only icon button, never a visible “Remove” text button. Keep a contextual accessible name and ensure the icon contrasts at least 3:1 with its rendered surface in every palette.
  - Never reuse a dark theme accent as foreground text on a dark surface. Derive contrast-safe readable accent and on-accent tokens for labels, links, active controls, warnings, and focus states; keep reading text at WCAG AA contrast where practical.
  - Keep the default editor/preview dual pane responsive. The main navigation is a hamburger-triggered off-canvas drawer containing file actions, themes, text scale, focus mode, assets, and diagnostics.
  - Provide Small, Medium, and Large text presets through `--base-font-size`, plus Split, Editor, and Preview focus modes. Keep controls stable and ensure text never overflows its parent on desktop or mobile.
  - When assets exist, keep their aliases discoverable on the main editor page through a compact, theme-aware shelf. Clicking an asset should insert its existing Markdown reference at the current cursor; preserve the serialized `asset:` syntax.
  - Bootstrap is allowed only for grid, flexbox, and structural utilities. Override its component appearance with HASM styles; do not add another UI library. Use accessible labels for unfamiliar icon-only controls.
  - Prefer existing components, pattern APIs, shared HASM logger functions, and documented module ownership. Keep changes focused and update related architecture, requirement, evaluation, and test documentation when behavior changes.