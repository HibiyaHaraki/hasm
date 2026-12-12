import { Form } from "react-bootstrap";
import DateInput from "./DateInput";
import { translateTicket } from "../features/entityTicket/ticketLanguage";
import "./FactTimeFields.css";

// [REQ-04-RULE-031] The mode is a draft-only choice; legacy missing ends are Instant.
export function factTimeMode(start, end) {
  return end && end !== start && Date.parse(end) !== Date.parse(start) ? "interval" : "instant";
}

// [REQ-04-RULE-031] Reject invalid stored calendars as well as unordered interval drafts.
export function isFactIntervalValid(start, end) {
  const valid = (value) => {
    const date = value?.slice(0, 10);
    const day = Date.parse(date);
    return /^\d{4}-\d{2}-\d{2}$/.test(date) && !date.startsWith("0000-")
      && Number.isFinite(day) && new Date(day).toISOString().slice(0, 10) === date
      && Number.isFinite(Date.parse(value));
  };
  return valid(start) && valid(end) && Date.parse(end) > Date.parse(start);
}

// [REQ-04-RULE-031] Shared creation/ticket date fields preserve existing timestamp suffixes.
export default function FactTimeFields({ id, start, end, mode = "instant", onChange, disabled = false, autoFocus = false, t = translateTicket }) {
  return <>
    <Form.Group className="mb-2 fact-time-mode-group" controlId={`${id}-mode`}>
      <Form.Label>{t("Timing")}</Form.Label>
      <div className="fact-time-mode-toggle">
        <span className={mode === "instant" ? "fact-time-mode-option is-active" : "fact-time-mode-option"}>{t("Instant")}</span>
        <Form.Check
          type="switch"
          id={`${id}-mode`}
          className="fact-time-switch"
          role="switch"
          aria-label={`${t("Timing")}: ${t(mode === "interval" ? "Interval" : "Instant")}`}
          checked={mode === "interval"}
          disabled={disabled}
          onChange={(event) => {
            const nextMode = event.target.checked ? "interval" : "instant";
            onChange(start, nextMode === "instant" ? start : end, nextMode);
          }}
        />
        <span className={mode === "interval" ? "fact-time-mode-option is-active" : "fact-time-mode-option"}>{t("Interval")}</span>
      </div>
    </Form.Group>
    <Form.Group className="mb-2" controlId={`${id}-start-time`}>
      <Form.Label>{t("Start date")}</Form.Label>
      <DateInput id={`${id}-start-time`} value={start} disabled={disabled} autoFocus={autoFocus} t={t}
        onChange={(next) => onChange(next, mode === "instant" ? next : end, mode)} />
    </Form.Group>
    <Form.Group className="mb-2" controlId={`${id}-end-time`}>
      <Form.Label>{t("End date")}</Form.Label>
      <DateInput id={`${id}-end-time`} value={mode === "instant" ? start : end}
        disabled={disabled || mode === "instant"} t={t}
        onChange={(next) => onChange(start, next, mode)} />
    </Form.Group>
  </>;
}
