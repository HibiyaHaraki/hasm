import { EntityIcon } from "../hasm_visualizer/EntityIcon.jsx";

// [REQ-04-RULE-032] Localized action text with an icon and an accessible type name.
export function EntityTypeMessage({ type, template, t }) {
  const [before, after] = t(template, { type: "{type}" }).split("{type}");
  return <>
    <span className="visually-hidden">{t(template, { type })}</span>
    <span aria-hidden="true">{before}<EntityIcon type={type} decorative />{after}</span>
  </>;
}
