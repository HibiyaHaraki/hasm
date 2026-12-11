import { useEffect, useState } from "react";
import { Button, Form } from "react-bootstrap";
import { openUrl } from "@tauri-apps/plugin-opener";
import "./ExternalLinksEditor.css";
import { translateTicket } from "./ticketLanguage";
import { getExternalFavicon } from "../hasm/api";
import { createLogger } from "../../hasm_logger/src/react/logger.js";

const logger = createLogger("entity-ticket");

// [REQ-04-RULE-011] Validates that a reference is an absolute HTTP(S) URL with a host and
// no credentials or whitespace.
export function isExternalUrl(value) {
  try {
    const url = new URL(value);
    return /^https?:\/\//i.test(value) && Boolean(url.hostname)
      && !url.username && !url.password && !/\s/.test(value);
  } catch {
    return false;
  }
}

// [REQ-04-RULE-012] Identifies X, Google, Google Maps, or generic web pages from parsed
// hostname boundaries without any network fetch.
export function externalLinkSite(value) {
  if (!isExternalUrl(value)) return { name: "Web page", icon: "web" };
  const url = new URL(value);
  const host = url.hostname.toLowerCase();
  const belongsTo = (domain) => host === domain || host.endsWith(`.${domain}`);
  if (belongsTo("x.com") || belongsTo("twitter.com")) return { name: "X", icon: "x" };
  if (host === "maps.app.goo.gl" || host === "maps.google.com"
    || (belongsTo("google.com") && /^\/maps(?:\/|$)/.test(url.pathname))) {
    return { name: "Google Maps", icon: "maps" };
  }
  if (belongsTo("google.com")) return { name: "Google", icon: "google" };
  return { name: "Web page", icon: "web" };
}

function SiteIcon({ site, t }) {
  return (
    <span className="external-link-icon" role="img" aria-label={t("{site} icon", { site: t(site.name) })}>
      {site.icon === "x" ? "X" : site.icon === "google" ? "G" : (
        <svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5">
          {site.icon === "maps" ? (
            <><path d="M12 22S4 14 4 9a8 8 0 0 1 16 0c0 5-8 13-8 13Z" /><circle cx="12" cy="9" r="3" /></>
          ) : (
            <><circle cx="12" cy="12" r="10" /><ellipse cx="12" cy="12" rx="4" ry="10" /><path d="M2 12h20M4 6h16M4 18h16" /></>
          )}
        </svg>
      )}
    </span>
  );
}

function ExternalLinkIcon({ url, site, t }) {
  const [faviconDataUri, setFaviconDataUri] = useState("");
  const [failedFavicon, setFailedFavicon] = useState(false);

  useEffect(() => {
    let active = true;
    setFaviconDataUri("");
    setFailedFavicon(false);
    if (isExternalUrl(url)) {
      getExternalFavicon(url).then((favicon) => {
        if (active && typeof favicon === "string" && favicon.startsWith("data:image/")) {
          setFaviconDataUri(favicon);
        }
      }).catch((error) => {
        if (active) {
          const code = typeof error === "string" && /^ERR_EXTERNAL_FAVICON_[A-Z_]+$/.test(error)
            ? error
            : "request failed";
          logger.error("[SEQ-MD-04][FAVICON] external favicon request failed", code);
        }
      });
    }
    return () => { active = false; };
  }, [url]);

  return faviconDataUri && !failedFavicon
    ? <img className="external-link-favicon" src={faviconDataUri} alt="" aria-hidden="true"
      onError={() => setFailedFavicon(true)} />
    : <SiteIcon site={site} t={t} />;
}

// [REQ-04-RULE-012] Opens a valid link in the OS browser through the Tauri opener plugin
// and surfaces opener errors.
export function ExternalLinkPreview({ url, children, t = translateTicket }) {
  const [error, setError] = useState("");
  const site = externalLinkSite(url);
  async function open(event) {
    event.preventDefault();
    setError("");
    try {
      await openUrl(url);
    } catch (failure) {
      setError(failure?.message || String(failure));
    }
  }
  return (
    <>
      <a className="external-link-preview external-link-open btn btn-hasm-outline" href={url} target="_blank" rel="noopener noreferrer"
        onClick={open}>
        {children ?? <><ExternalLinkIcon url={url} site={site} t={t} /><span>{t(site.name)}: {url}</span></>}
      </a>
      {error ? <p role="alert">{t("Could not open external link:")} {error}</p> : null}
    </>
  );
}

// [REQ-04-RULE-012] Reading-mode external reference list with wrapping labels and icons.
// [REQ-04-RULE-016] Link values act as the explicit edit trigger for the links section.
export function ExternalLinksView({ value, onEdit, disabled, t = translateTicket }) {
  return value.length ? (
    <ul className="external-links-read">
      {value.map((url, index) => {
        const site = externalLinkSite(url);
        return (
          <li key={`${index}-${url}`} className="external-link-item">
            <Button id={`ticket-link-read-${index}`} className="ticket-content-trigger external-link-value" disabled={disabled}
              aria-label={t("Edit external link {number}", { number: index + 1 })} onClick={onEdit}>
              <ExternalLinkIcon url={url} site={site} t={t} /><span>{url}</span>
            </Button>
            {isExternalUrl(url) ? <ExternalLinkPreview url={url} t={t}>
              <span className="visually-hidden">{t("Open link {number}:", { number: index + 1 })} </span>{t("Open")}
            </ExternalLinkPreview> : <p role="alert">{t("Invalid external URL:")} {url}</p>}
          </li>
        );
      })}
    </ul>
  ) : (
    <Button id="ticket-links-read" className="ticket-content-trigger" disabled={disabled} onClick={onEdit}
      aria-label={t("Edit external links")}>{t("No external links")}</Button>
  );
}

// [REQ-04-RULE-010] [REQ-04-RULE-012] Editor for the shared `link: string[]` array:
// add, edit, and remove multiple references; an empty list serializes as [].
export function ExternalLinksEditor({ value, onChange, disabled = false, autoFocus = false, t = translateTicket }) {
  return (
    <fieldset className="external-links" disabled={disabled}>
      <legend>{t("External links")}</legend>
      <p className="external-links-help">{t("Related pages, SNS messages, or maps. Use a full HTTP(S) URL.")}</p>
      {value.map((url, index) => {
        const valid = isExternalUrl(url);
        return (
          <div className="external-link-row" key={index}>
            <Form.Group controlId={`external-link-${index}`} className="external-link-field">
              <Form.Label>{t("Link {number}", { number: index + 1 })}</Form.Label>
              <div className="external-link-input-row">
                <Form.Control type="url" required value={url} isInvalid={!valid} autoFocus={autoFocus && index === 0}
                  aria-describedby={!valid ? `external-link-error-${index}` : undefined}
                  onChange={(event) => onChange(value.map((item, position) => position === index ? event.target.value : item))} />
                <Button type="button" className="btn-remove-cross" variant="outline-secondary"
                  aria-label={t("Remove link {number}", { number: index + 1 })}
                  onClick={() => onChange(value.filter((_, position) => position !== index))}>
                  <span aria-hidden="true">×</span>
                </Button>
              </div>
              {!valid ? <Form.Control.Feedback type="invalid" id={`external-link-error-${index}`}>{t("Enter an absolute HTTP(S) URL without credentials or whitespace.")}</Form.Control.Feedback> : null}
            </Form.Group>
          </div>
        );
      })}
      <Button type="button" className="btn-hasm-outline btn-add-item" variant="outline-secondary" autoFocus={autoFocus && value.length === 0}
        onClick={() => onChange([...value, ""])}>
        <span className="btn-add-item-mark" aria-hidden="true">+</span>
        <span>{t("Add link")}</span>
      </Button>
    </fieldset>
  );
}
