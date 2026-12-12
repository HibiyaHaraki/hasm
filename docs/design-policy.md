# HASM Form and Inline-Action Policy

This policy standardizes input readability and small add/remove actions across
workspace selection, model initialization, entity creation, entity detail
editing, and searchable entity pickers. It supplements the application-wide
theme and accessibility guidance.

## Icon-first navigation

- Use the HASM brand mark in page and navigation chrome before repeated brand text.
- Use canonical entity marks for PERSON, EXPERIENCE, FACT, and LINK surfaces.
- Hide redundant visible labels only when the icon is unambiguous and an accessible
  name or tooltip supplies the complete meaning.
- Preserve labels and instructions when they explain an action or state that the
  user cannot infer from an icon alone.

## Form hierarchy

- Keep the existing HASM Gothic/sans-serif UI typeface and theme variables.
- Make editable values visually distinct from their labels through size:
  controls use `1.05em` with medium weight; labels use `0.84em` with bold
  weight. Preserve accessible label/control associations.
- Apply the same hierarchy to searchable picker fields and labels. Keep native
  calendar and select controls consistent with ordinary text inputs.

## Add/remove actions and icon spacing

- When the item being added is clear, use a visible `+` immediately before a
  concise action label, such as `+ Add link`. Treat the plus as decorative for
  assistive technology; the text supplies the accessible name. Apply the same
  shared sizing and alignment to entity-creation actions such as `+ Create New
  Entity` on the Visualizer.
- Render per-item removal as a red, cross-only icon button with an accessible,
  item-specific name. Use the same centered square hit area and glyph sizing
  wherever removable badges or form rows appear; align it to the associated
  input or badge rather than its text baseline.
- Leave a visible gap between favicons/entity logos and adjacent text. Keep
  links and long labels wrapping within their container.

## External-link rows

- In reading mode, keep the URL and its distinct `Open` action on the same row.
- While editing, show the editable URL field and its `Remove` action only.
  Do not repeat the URL as a preview in the editor.
- Use the shared rule for both entity creation and ticket editing without
  changing URL serialization or opener behavior.
