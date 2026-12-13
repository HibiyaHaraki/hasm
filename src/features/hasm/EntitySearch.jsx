import { useEffect, useRef, useState } from "react";
import { Button, Form } from "react-bootstrap";
import { searchEntities, withTimeout } from "./api";
import { createLogger } from "../../hasm_logger/src/react/logger.js";
import { EntityIcon } from "../../hasm_visualizer/EntityIcon.jsx";
import "./EntitySearch.css";

const logger = createLogger("entity-search");

// [REQ-03-RULE-025][REQ-03-RULE-026] Explicit local search and typed result actions.
export function EntitySearch({ model, modelRoot, initialQuery = "", onOpenDetail, onShowEffect }) {
  const [query, setQuery] = useState(initialQuery);
  const [response, setResponse] = useState(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const requestRef = useRef(0);
  useEffect(() => {
    setBusy(false);
    setResponse(null);
    setError("");
    return () => { requestRef.current += 1; };
  }, [model, modelRoot]);
  const submit = async (event) => {
    event.preventDefault();
    const request = ++requestRef.current;
    setError("");
    setResponse(null);
    if (!query.trim()) { setBusy(false); setError("Enter a search word."); return; }
    setQuery(query.trim());
    setBusy(true);
    logger.info("[SEQ-MD-03][SEARCH] requesting local search");
    try {
      const result = await withTimeout(searchEntities(modelRoot, model, query.trim()), 30000, "Search timed out. Try again.");
      if (requestRef.current === request) setResponse(result);
    } catch (failure) {
      if (requestRef.current !== request) return;
      logger.error("[SEQ-MD-03][SEARCH] failed", failure);
      setError(failure?.message || String(failure));
    } finally {
      if (requestRef.current === request) setBusy(false);
    }
  };
  return (
    <section className="entity-search" aria-labelledby="entity-search-heading">
      <h2 id="entity-search-heading">Search entities</h2>
      <Form onSubmit={submit} className="entity-search-form">
        <Form.Group controlId="entity-search-word">
          <Form.Label>Search word</Form.Label>
          <Form.Control type="search" value={query} onChange={(event) => {
            requestRef.current += 1;
            setBusy(false);
            setResponse(null);
            setError("");
            setQuery(event.target.value);
          }}
            aria-describedby="entity-search-help" />
        </Form.Group>
        <Button type="submit" className="btn-hasm-primary" disabled={busy}>{busy ? "Searching..." : "Search"}</Button>
      </Form>
      <p id="entity-search-help">Search names, Markdown, asset aliases, filenames and UTF-8 text assets (up to 2 MiB each). No image or PDF text extraction.</p>
      {busy ? <p role="status">Searching workspace...</p> : null}
      {error ? <p role="alert">{error}</p> : null}
      {response ? (
        <>
          <p role="status">{response.results.length ? `${response.results.length} entities found.` : "No matching entities."}</p>
          {response.warnings.length ? <div role="alert"><p>Search is incomplete:</p><ul>{response.warnings.map((warning, i) => <li key={i}>{warning}</li>)}</ul></div> : null}
          <ul className="entity-search-results">
            {response.results.map((result) => (
              <li key={`${result.entityType}:${result.id}`}>
                <strong><EntityIcon type={result.entityType} /> {result.title}</strong>
                <span>{result.matches.join("; ")}</span>
                <div className="d-flex flex-wrap gap-2">
                  <Button className="btn-hasm-outline" variant="outline-secondary" onClick={() => onOpenDetail(result, query)}
                    aria-label={`Show detail: ${result.title}`}>Show detail</Button>
                  <Button className="btn-hasm-outline" variant="outline-secondary" onClick={() => onShowEffect(result, query)}
                    aria-label={`Show effect area: ${result.title}`}>Show effect area</Button>
                </div>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </section>
  );
}
