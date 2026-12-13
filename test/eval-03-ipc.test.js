import React from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";
import { afterEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));

const api = await import("../src/features/hasm/api.js");
const { default: VisualizerPage } = await import("../src/pages/VisualizerPage.jsx");
const { computeVisualizerLayoutJS } = await import("../src/hasm_visualizer/layoutCalculator.js");
const { extractEntityEffectModel } = await import("../src/features/hasm/entityEffectModel.js");
const { default: HasmVisualizerComponent } = await import("../src/hasm_visualizer/HasmVisualizerComponent.jsx");

afterEach(() => { cleanup(); invoke.mockReset(); vi.restoreAllMocks(); });

const searchModel = {
  people: [{ personId: "p", personName: "Ada" }],
  experiences: [
    { experienceId: "root", experienceName: "Research", personId: "p", parentExperienceIds: [] },
    { experienceId: "child", experienceName: "Child", personId: "p", parentExperienceIds: ["root"] },
    { experienceId: "grandchild", experienceName: "Grandchild", personId: "p", parentExperienceIds: ["child"] },
    { experienceId: "other", experienceName: "Other", personId: "p", parentExperienceIds: [] },
  ],
  facts: [
    { factId: "f1", factName: "First", experienceIds: ["child"], occurredAt: "2026-01-01" },
    { factId: "f2", factName: "Second", experienceIds: ["grandchild"], occurredAt: "2026-01-02" },
    { factId: "f3", factName: "Related", experienceIds: ["other"], occurredAt: "2026-01-03" },
    { factId: "f4", factName: "Unrelated", experienceIds: ["other"], occurredAt: "2026-01-04" },
  ],
  links: [
    { linkId: "l1", relatedIds: ["f1", "f3"] },
    { linkId: "l2", relatedIds: ["f3", "f4"] },
  ],
};
const SearchFixture = () => React.createElement(HasmVisualizerComponent, {
  model: searchModel,
  searchEntities: (query, model) => api.withTimeout(api.searchEntities("fixture.hasm", model, query), 30000, "Search timed out. Try again."),
});

describe("Local entity search", () => {
  it("TC-03-SEARCH-GRAPH-005 passes the minimum result model through the real layout invoke", async () => {
    const result = { entityType: "FACT", id: "f3", title: "Related", matches: ["Markdown"] };
    invoke.mockImplementation((command, body) => command === "search_entities"
      ? Promise.resolve({ results: [result], warnings: [] })
      : computeVisualizerLayoutJS(body.model, body.filter));
    render(React.createElement(MemoryRouter, { initialEntries: [{ pathname: "/visualizer", state: {
      model: searchModel, path: "fixture.hasm", isVerified: true,
      visualizerView: { scope: { personIds: [], experienceIds: ["child"] }, viewMode: "2d" },
    } }] }, React.createElement(VisualizerPage)));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("compute_visualizer_layout", expect.any(Object)));
    fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "related" } });
    fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
    fireEvent.click(await screen.findByRole("button", { name: "Show all in Graph" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("compute_visualizer_layout", expect.objectContaining({
      model: expect.objectContaining({ facts: [searchModel.facts[2]], links: [] }),
    })));
    expect(invoke).toHaveBeenCalledWith("search_entities", { modelRoot: "fixture.hasm", model: searchModel, query: "related" });
  });

  it("TC-03-SEARCH-001 submits GUI search, shows effect area, restores full view and opens detail with full workspace", async () => {
    const result = { entityType: "EXPERIENCE", id: "root", title: "Research", matches: ["Markdown"] };
    invoke.mockImplementation((command, body) => command === "search_entities"
      ? Promise.resolve({ results: [result], warnings: [] })
      : computeVisualizerLayoutJS(body.model, body.filter));
    const Detail = () => {
      const location = useLocation();
      return React.createElement("p", null, `Ticket ${location.pathname} full facts ${location.state.model.facts.length} query ${location.state.searchQuery}`);
    };
    render(React.createElement(MemoryRouter, {
      initialEntries: [{ pathname: "/visualizer", state: { model: searchModel, path: "fixture.hasm", isVerified: true } }],
    }, React.createElement(Routes, null,
      React.createElement(Route, { path: "/visualizer", element: React.createElement(VisualizerPage) }),
      React.createElement(Route, { path: "/entity-detail/:type/:id", element: React.createElement(Detail) }))));
    await screen.findByRole("heading", { name: "Commit graph" });
    fireEvent.change(screen.getByLabelText("Z scale"), { target: { value: "1.7" } });
    fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "  research  " } });
    fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
    await screen.findByRole("button", { name: "Show effect area: Research" });
    expect(invoke).toHaveBeenCalledWith("search_entities", { modelRoot: "fixture.hasm", model: searchModel, query: "research" });
    fireEvent.click(screen.getByRole("button", { name: "Show effect area: Research" }));
    await screen.findByRole("heading", { name: "Effect area: Research" });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("compute_visualizer_layout", expect.objectContaining({
      model: expect.objectContaining({ facts: searchModel.facts.slice(0, 3), links: [searchModel.links[0]] }),
    })));
    fireEvent.click(screen.getByRole("button", { name: "Show full model" }));
    await screen.findByRole("heading", { name: "Commit graph" });
    expect(screen.getByLabelText("Z scale")).toHaveValue("1.7");
    fireEvent.click(screen.getByRole("button", { name: "Show detail: Research" }));
    await screen.findByText("Ticket /entity-detail/EXPERIENCE/root full facts 4 query research", { exact: false });
  });

  it("TC-03-SEARCH-002 exposes empty input, search failures, no matches and incomplete reads", async () => {
    render(React.createElement(SearchFixture));
    fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
    expect(screen.getByRole("alert")).toHaveTextContent("Enter a search word.");
    expect(invoke).not.toHaveBeenCalled();
    fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "needle" } });
    invoke.mockRejectedValueOnce(new Error("Cannot read workspace"));
    fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Cannot read workspace"));
    invoke.mockResolvedValueOnce({ results: [], warnings: ["Missing Markdown"] });
    fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
    await screen.findByText("No matching entities.");
    expect(screen.getByRole("alert")).toHaveTextContent("Search is incomplete:Missing Markdown");
  });

  it("TC-03-SEARCH-003 ignores abandoned responses after the query changes", async () => {
    let resolve;
    invoke.mockReturnValueOnce(new Promise((done) => { resolve = done; }));
    render(React.createElement(SearchFixture));
    fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "old" } });
    fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
    fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "new" } });
    invoke.mockResolvedValueOnce({ results: [], warnings: [] });
    fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
    await screen.findByText("No matching entities.");
    resolve({ results: [{ id: "root", entityType: "EXPERIENCE", title: "Old result", matches: ["Name"] }], warnings: [] });
    await act(async () => {});
    expect(screen.queryByText("Old result")).not.toBeInTheDocument();
    expect(screen.getByText("No matching entities.")).toBeInTheDocument();
  });

  it("TC-03-SEARCH-004 reports the exact 30-second search timeout", async () => {
    vi.useFakeTimers();
    try {
      invoke.mockReturnValueOnce(new Promise(() => {}));
      render(React.createElement(SearchFixture));
      fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "needle" } });
      fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
      await act(() => vi.advanceTimersByTimeAsync(29999));
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      await act(() => vi.advanceTimersByTimeAsync(1));
      expect(screen.getByRole("alert")).toHaveTextContent("Search timed out. Try again.");
      expect(screen.getByRole("button", { name: "Search", exact: true })).toBeEnabled();
    } finally { vi.useRealTimers(); }
  });

  it("TC-03-EFFECT-003 reports an unavailable saved selection and restores the full graph", async () => {
    invoke.mockImplementation((_command, body) => computeVisualizerLayoutJS(body.model, body.filter));
    render(React.createElement(MemoryRouter, { initialEntries: [{ pathname: "/visualizer", state: {
      model: searchModel, path: "fixture.hasm", isVerified: true,
      searchEffect: { entityType: "FACT", id: "missing", title: "Removed" },
    } }] }, React.createElement(VisualizerPage)));
    await screen.findByRole("heading", { name: "Commit graph" });
    expect(screen.getByRole("alert")).toHaveTextContent("The searched entity is no longer available.");
  });

  it("TC-03-EFFECT-001 includes descendants and direct LINK endpoints without mutating the model", () => {
    const original = structuredClone(searchModel);
    const effect = extractEntityEffectModel(searchModel, "EXPERIENCE", "root");
    expect(effect.experiences.map((item) => item.experienceId)).toEqual(["root", "child", "grandchild", "other"]);
    expect(effect.facts.map((item) => item.factId)).toEqual(["f1", "f2", "f3"]);
    expect(effect.links.map((item) => item.linkId)).toEqual(["l1"]);
    expect(effect.people).toEqual(searchModel.people);
    expect(searchModel).toEqual(original);
    const personEffect = extractEntityEffectModel(searchModel, "PERSON", "p");
    expect(personEffect.facts).toHaveLength(4);
    const factEffect = extractEntityEffectModel(searchModel, "FACT", "f1");
    expect(factEffect.facts.map((item) => item.factId)).not.toContain("f2");
    expect(factEffect.experiences.map((item) => item.experienceId)).toContain("root");
    const linkEffect = extractEntityEffectModel(searchModel, "LINK", "l1");
    expect(linkEffect.links.map((item) => item.linkId)).toEqual(["l1"]);
  });

  it("TC-03-EFFECT-002 terminates cyclic ancestry and excludes unrelated transitive LINKs", () => {
    const cyclic = structuredClone(searchModel);
    cyclic.experiences[0].parentExperienceIds = ["grandchild"];
    const effect = extractEntityEffectModel(cyclic, "EXPERIENCE", "root");
    expect(effect.links.map((item) => item.linkId)).toEqual(["l1"]);
    expect(effect.facts.map((item) => item.factId)).not.toContain("f4");
    expect(() => extractEntityEffectModel(searchModel, "FACT", "missing")).toThrow("no longer available");
    expect(() => extractEntityEffectModel(searchModel, "FACT", "root")).toThrow("no longer available");
  });
});

describe("EVAL-03 Tauri IPC bridge contract", () => {
  it("TC-03-IPC-001 invokes compute_visualizer_layout with model and filter", () => {
    const model = { people: [], experiences: [], facts: [], links: [] };
    const filter = { timeScaleMode: "SequentialIndex", zScaleFactor: 1.7 };
    api.computeVisualizerLayout(model, filter);
    expect(invoke).toHaveBeenCalledWith("compute_visualizer_layout", { model, filter });
  });

  it("TC-03-IPC-002 sends GUI EXPERIENCE and Z scale changes through the real API to invoke", async () => {
    const model = {
      people: [{ personId: "person-1", personName: "Ada" }],
      experiences: [
        { experienceId: "exp-1", personId: "person-1", experienceName: "Research" },
        { experienceId: "exp-2", personId: "person-1", experienceName: "Teaching" },
      ],
      facts: [
        { factId: "fact-1", experienceIds: ["exp-1"], personIds: ["person-1"] },
        { factId: "fact-2", experienceIds: ["exp-2"], personIds: ["person-1"] },
      ],
      links: [],
    };
    invoke.mockResolvedValue({ nodes3d: [], lines3d: [], warnings: [] });
    render(React.createElement(MemoryRouter, {
      initialEntries: [{ pathname: "/visualizer", state: { model, path: "fixture.hasm", isVerified: true } }],
    }, React.createElement(VisualizerPage)));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("compute_visualizer_layout", expect.any(Object)));
    fireEvent.click(screen.getByRole("button", { name: /^Scope:/ }));
    const select = screen.getByLabelText("EXPERIENCE scope");
    fireEvent.focus(select);
    fireEvent.click(screen.getByRole("option", { name: "Teaching" }));
    fireEvent.change(screen.getByLabelText("Z scale"), { target: { value: "1.7" } });
    await waitFor(() => expect(invoke).toHaveBeenLastCalledWith("compute_visualizer_layout", {
      model: { ...model, experiences: [model.experiences[1]], facts: [model.facts[1]] },
      filter: { timeScaleMode: "SequentialIndex", zScaleFactor: 1.7 },
    }));
  });

  it("TC-03-IPC-003 renders all six mixed-type IPC LINK segments in 2D and opens their shared ticket", async () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function () {
      const height = this.tagName === "TH" || this.tagName === "TR" ? 36 : 400;
      return { left: 0, top: 0, right: 600, bottom: height, width: 600, height };
    });
    const model = {
      people: [{ personId: "person-1", personName: "Ada" }],
      experiences: [
        { experienceId: "exp-1", personId: "person-1", experienceName: "Research" },
        { experienceId: "exp-2", personId: "person-1", experienceName: "Teaching" },
      ],
      facts: [
        { factId: "fact-1", factName: "First", experienceIds: ["exp-1"], occurredAt: "2026-01-01" },
        { factId: "fact-2", factName: "Second", experienceIds: ["exp-2"], occurredAt: "2026-01-02" },
      ],
      links: [{ linkId: "link-1", relatedIds: ["person-1", "fact-1", "fact-2", "exp-1", "exp-2"] }],
    };
    invoke.mockResolvedValue({
      nodes3d: [
        { id: "exp-1", entityType: "EXPERIENCE", label: "Research", x: 0, y: 0, z: 0 },
        { id: "exp-2", entityType: "EXPERIENCE", label: "Teaching", x: 6, y: 4, z: 0 },
        { id: "fact-1", entityType: "FACT", label: "First", x: 0, y: 0, z: 3, isDirectFact: true, linkedEntityIds: ["fact-2"] },
        { id: "fact-2", entityType: "FACT", label: "Second", x: 6, y: 4, z: 6, isDirectFact: true, linkedEntityIds: ["fact-1"] },
      ],
      lines3d: [
        { id: "branch-exp-1", lineType: "BRANCH", from: [0, 0, 3], to: [0, 0, 6] },
        { id: "branch-exp-2", lineType: "BRANCH", from: [6, 4, 3], to: [6, 4, 6] },
        ...[
          ["fact-1", "fact-2"], ["fact-1", "exp-1"], ["fact-1", "exp-2"],
          ["fact-2", "exp-1"], ["fact-2", "exp-2"], ["exp-1", "exp-2"],
        ].map(([fromId, toId]) => ({
          id: "link-1", lineType: "LINK", fromId, toId,
        })),
      ],
      warnings: [],
    });
    const { container } = render(React.createElement(MemoryRouter, {
      initialEntries: [{ pathname: "/visualizer", state: { model, path: "fixture.hasm", isVerified: true } }],
    }, React.createElement(Routes, null,
      React.createElement(Route, { path: "/visualizer", element: React.createElement(VisualizerPage) }),
      React.createElement(Route, { path: "/entity-detail/LINK/link-1", element: React.createElement("p", null, "LINK ticket opened") }),
    )));
    await waitFor(() => expect(container.querySelector('path[stroke-dasharray]')).not.toBeNull());
    const line = container.querySelector('path[stroke-dasharray]');
    const segments = [...container.querySelectorAll('path[stroke-dasharray]')];
    expect(segments).toHaveLength(6);
    for (const segment of segments) {
      expect(segment.style.display).not.toBe("none");
      expect(segment.getAttribute("d")).toMatch(/^M [\d.]+ [\d.]+ L [\d.]+ [\d.]+$/);
      fireEvent.pointerEnter(segment);
      expect(segment.getAttribute("opacity")).toBe("1");
      fireEvent.pointerLeave(segment);
    }
    expect(line.style.display).not.toBe("none");
    expect(line.getAttribute("stroke-dasharray")).toBe("6 5");
    expect(line.getAttribute("d")).toMatch(/^M [\d.]+ [\d.]+ L [\d.]+ [\d.]+$/);
    const [, fromX, fromY, , toX, toY] = line.getAttribute("d").split(" ");
    expect([fromX, fromY]).not.toEqual([toX, toY]);
    fireEvent.pointerEnter(container.querySelector("circle"));
    expect(line.getAttribute("opacity")).toBe("1");
    fireEvent.pointerLeave(container.querySelector("circle"));
    expect(line.getAttribute("opacity")).toBe("0.7");
    fireEvent.click(segments[5]);
    expect(await screen.findByText("LINK ticket opened")).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("compute_visualizer_layout", expect.objectContaining({ model }));
  });

  it("TC-03-IPC-005 switches real 2D time axes through invoke, aligns simultaneous FACTs, and restores sequential rows", async () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => (
      { left: 0, top: 0, right: 600, bottom: 400, width: 600, height: 400 }
    ));
    const model = {
      people: [],
      experiences: [
        { experienceId: "parent", name: "Parent" },
        { experienceId: "child", name: "Child", parentExperienceIds: ["parent"] },
      ],
      // Deliberately unsorted, with simultaneous events and an ancestor reflection.
      facts: [
        { factId: "latest", name: "Latest", experienceIds: ["child"], occurredAt: "2026-11-01" },
        { factId: "early", name: "Early", experienceIds: ["parent"], occurredAt: "2026-01-01" },
        { factId: "middle", name: "Middle", experienceIds: ["child"], occurredAt: "2026-03-01" },
        { factId: "same", name: "Same time", experienceIds: ["parent"], occurredAt: "2026-03-01" },
      ],
      links: [{ linkId: "ff", relatedIds: ["early", "latest"] }],
    };
    invoke.mockImplementation((command, args) => {
      expect(command).toBe("compute_visualizer_layout");
      return Promise.resolve(computeVisualizerLayoutJS(args.model, args.filter));
    });
    const { container } = render(React.createElement(MemoryRouter, {
      initialEntries: [{ pathname: "/visualizer", state: { model, path: "fixture.hasm", isVerified: true } }],
    }, React.createElement(Routes, null,
      React.createElement(Route, { path: "/visualizer", element: React.createElement(VisualizerPage) }),
      React.createElement(Route, { path: "/entity-detail/FACT/latest", element: React.createElement("p", null, "FACT ticket opened") }),
    )));
    const graph = () => container.querySelector(".HasmVisualizer_GraphPane2D");
    const circles = () => [...graph().querySelectorAll("circle")];
    await waitFor(() => expect(circles()).toHaveLength(6));
    const sequentialYs = circles().map((circle) => circle.getAttribute("cy"));
    expect(container.querySelector("table")).not.toBeNull();
    expect(new Set(sequentialYs).size).toBe(4);
    for (const mode of ["Linear", "Logarithmic"]) {
      fireEvent.change(screen.getByLabelText("Time scale"), { target: { value: mode } });
      await waitFor(() => expect(graph().textContent).toContain(`Time (${mode})`));
      expect(container.querySelector(".HasmVisualizer_FactTable")).not.toBeNull();
      expect(invoke).toHaveBeenLastCalledWith("compute_visualizer_layout", {
        model, filter: { timeScaleMode: mode, zScaleFactor: 1 },
      });
      const payload = computeVisualizerLayoutJS(model, { timeScaleMode: mode, zScaleFactor: 1 });
      const facts = payload.nodes3d.filter((node) => node.entityType === "FACT");
      const ys = new Map(facts.map((node, index) => [node.id, Number(circles()[index].getAttribute("cy"))]));
      expect(ys.get("same")).toBe(ys.get("middle"));
      expect(ys.get("latest")).toBeLessThan(ys.get("middle"));
      expect(ys.get("middle")).toBeLessThan(ys.get("early"));
      // Preserve actual linear/logarithmic distances, not just chronological order.
      const zs = new Map(facts.map((node) => [node.id, node.z]));
      expect((ys.get("early") - ys.get("middle")) / (ys.get("early") - ys.get("latest")))
        .toBeCloseTo((zs.get("middle") - zs.get("early")) / (zs.get("latest") - zs.get("early")));
      expect(new Set(facts.filter((node) => node.id === "middle").map((node) => (
        circles()[facts.indexOf(node)].getAttribute("cy")
      ))).size).toBe(1);
      const labels = [...graph().querySelectorAll("text")];
      for (const node of facts) {
        const label = labels.find((element) => element.textContent === model.facts.find((fact) => fact.factId === node.id).occurredAt);
        expect(Number(label.getAttribute("y"))).toBe(ys.get(node.id));
      }
      const earlyCircle = circles()[facts.findIndex((node) => node.id === "early")];
      fireEvent.pointerEnter(earlyCircle, { clientX: 100, clientY: 100 });
      expect(container.querySelector(".HasmVisualizer_Tooltip")).toHaveTextContent("Early");
      expect(within(container.querySelector(".HasmVisualizer_Tooltip")).getByRole("img", { name: "FACT" })).toBeInTheDocument();
      expect(container.querySelector(".HasmVisualizer_Tooltip")).toHaveTextContent("2026-01-01");
      fireEvent.pointerLeave(earlyCircle);
      expect(container.querySelector(".HasmVisualizer_Tooltip")).toBeNull();
      const link = graph().querySelector("path[stroke-dasharray]");
      expect(link.getAttribute("d")).toContain(String(ys.get("early")));
      const branches = [...graph().querySelectorAll('path:not([stroke-dasharray])')].slice(0, 2);
      for (const branch of branches) {
        const [, , firstY, , , lastY] = branch.getAttribute("d").split(" ");
        expect([ys.get("early"), ys.get("middle")]).toContain(Number(firstY));
        expect(Number(lastY)).toBe(ys.get("latest"));
      }
      const before = graph().querySelector("svg").parentElement.style.transform;
      graph().scrollTop = 100;
      fireEvent.scroll(graph());
      expect(graph().querySelector("svg").parentElement.style.transform).toBe(before);
      expect(graph().lastElementChild.style.top).toBe("100px");
      expect(graph().style.overflowY).toBe("auto");
    }
    fireEvent.change(screen.getByLabelText("Time scale"), { target: { value: "SequentialIndex" } });
    await waitFor(() => expect(container.querySelector("table")).not.toBeNull());
    await waitFor(() => expect(circles().map((circle) => circle.getAttribute("cy"))).toEqual(sequentialYs));
    expect(graph().querySelector("text")).toBeNull();
    fireEvent.change(screen.getByLabelText("Time scale"), { target: { value: "Linear" } });
    await waitFor(() => expect(graph().textContent).toContain("Time (Linear)"));
    const linearYs = circles().map((circle) => circle.getAttribute("cy"));
    invoke.mockRejectedValueOnce(new Error("Layout calculation stalled"));
    fireEvent.change(screen.getByLabelText("Time scale"), { target: { value: "SequentialIndex" } });
    expect(await screen.findByText("Filter update timed out. Reverting view.")).toBeInTheDocument();
    expect(container.querySelector(".HasmVisualizer_FactTable")).not.toBeNull();
    expect(graph().textContent).toContain("Time (Linear)");
    expect(circles().map((circle) => circle.getAttribute("cy"))).toEqual(linearYs);
    const latestIndex = computeVisualizerLayoutJS(model, { timeScaleMode: "Linear" }).nodes3d
      .filter((node) => node.entityType === "FACT").findIndex((node) => node.id === "latest");
    fireEvent.click(circles()[latestIndex]);
    expect(await screen.findByText("FACT ticket opened")).toBeInTheDocument();
  });

  it("TC-03-IPC-006 preserves the previous 2D time axis when a mode switch fails", async () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => (
      { left: 0, top: 0, right: 600, bottom: 400, width: 600, height: 400 }
    ));
    const model = {
      people: [],
      experiences: [{ experienceId: "exp-1", name: "Lane" }],
      facts: [
        { factId: "early", name: "Early", experienceIds: ["exp-1"], occurredAt: "2026-01-01" },
        { factId: "late", name: "Late", experienceIds: ["exp-1"], occurredAt: "2026-03-01" },
      ],
      links: [],
    };
    invoke.mockImplementation((_command, args) => Promise.resolve(computeVisualizerLayoutJS(args.model, args.filter)));
    const { container } = render(React.createElement(MemoryRouter, {
      initialEntries: [{ pathname: "/visualizer", state: { model, path: "fixture.hasm", isVerified: true } }],
    }, React.createElement(VisualizerPage)));
    const graph = () => container.querySelector(".HasmVisualizer_GraphPane2D");
    const circles = () => [...graph().querySelectorAll("circle")];
    await waitFor(() => expect(circles()).toHaveLength(2));
    fireEvent.change(screen.getByLabelText("Time scale"), { target: { value: "Linear" } });
    await waitFor(() => expect(graph().textContent).toContain("Time (Linear)"));
    const linearYs = circles().map((circle) => circle.getAttribute("cy"));
    invoke.mockRejectedValueOnce(new Error("Layout calculation stalled"));
    fireEvent.change(screen.getByLabelText("Time scale"), { target: { value: "SequentialIndex" } });
    expect(await screen.findByText("Filter update timed out. Reverting view.")).toBeInTheDocument();
    // The failed switch leaves the Linear axis, geometry, and FACT table untouched,
    // and no progress overlay may linger after the failure.
    expect(container.querySelector(".HasmVisualizer_FactTable")).not.toBeNull();
    expect(graph().textContent).toContain("Time (Linear)");
    expect(circles().map((circle) => circle.getAttribute("cy"))).toEqual(linearYs);
    expect(container.querySelector(".graph-progress")).toBeNull();
  });
});