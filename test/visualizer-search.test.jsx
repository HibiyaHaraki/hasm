import React from "react";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import HasmVisualizerComponent from "../src/hasm_visualizer/HasmVisualizerComponent.jsx";
import { computeVisualizerLayoutJS } from "../src/hasm_visualizer/layoutCalculator.js";
import { searchResultModel } from "../src/hasm_visualizer/searchModel.js";
import { createCommitGraph2D } from "../src/hasm_visualizer/twoCommitGraph.js";
import { getPatternById } from "../src/hasm_color_pattern/src/index.js";

const model = {
  people: [],
  experiences: [
    { experienceId: "a", experienceName: "Alpha" },
    { experienceId: "b", experienceName: "Beta" },
    { experienceId: "c", experienceName: "Other" },
  ],
  facts: [
    { factId: "fa", factName: "First", experienceIds: ["a"], occurredAt: "2025-01-01" },
    { factId: "fb", factName: "Second", experienceIds: ["b"], occurredAt: "2025-01-02" },
    { factId: "fc", factName: "Other", experienceIds: ["c"], occurredAt: "2025-01-03" },
  ],
  links: [{ linkId: "ab", relatedIds: ["fa", "fb"] }, { linkId: "bc", relatedIds: ["fb", "fc"] }],
};
const matches = [
  { entityType: "FACT", id: "fa", title: "First", matches: ["Name"] },
  { entityType: "FACT", id: "fb", title: "Second", matches: ["Markdown"] },
];

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("TC-03-SEARCH-GRAPH-001 keeps the graph until requested, emphasizes matches, and restores the previous scope", async () => {
  const compute = vi.fn((scoped, filter) => computeVisualizerLayoutJS(scoped, filter));
  const search = vi.fn().mockResolvedValue({ results: matches, warnings: [] });
  const select = vi.fn();
  const { container } = render(<HasmVisualizerComponent model={model} searchEntities={search} computeLayout={compute}
    onSelectNode={select} initialViewState={{ scope: { personIds: [], experienceIds: ["a"] } }} />);
  await waitFor(() => expect(container.querySelector('[data-fact-id="fa"]')).toBeInTheDocument());
  expect(screen.getByRole("checkbox", { name: "FACT table" })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: "Search results" })).not.toBeChecked();
  const originalCount = compute.mock.calls.length;
  const dot = () => container.querySelector('[data-fact-id="fa"]');
  const baseRadius = Number(dot().getAttribute("r"));
  fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "  sample  " } });
  fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
  const table = await screen.findByRole("complementary", { name: "Search results" });
  expect(search).toHaveBeenCalledWith("sample", model);
  expect(screen.getByRole("checkbox", { name: "FACT table" })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: "Search results" })).toBeChecked();
  expect(compute).toHaveBeenCalledTimes(originalCount);
  await waitFor(() => expect(Number(dot().getAttribute("r"))).toBeGreaterThan(baseRadius));
  const matchedRadius = Number(dot().getAttribute("r"));
  fireEvent.click(within(table).getByRole("button", { name: /First/, pressed: false }));
  expect(Number(dot().getAttribute("r"))).toBeGreaterThan(matchedRadius);
  expect(select).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Show all in Graph" }));
  await waitFor(() => expect(compute.mock.calls.at(-1)[0].facts.map((item) => item.factId)).toEqual(["fa", "fb"]));
  await waitFor(() => expect(container.querySelector('[data-fact-id="fb"]')).toBeInTheDocument());
  expect(compute.mock.calls.at(-1)[0].links).toEqual([]);
  expect(screen.queryByRole("button", { name: "Show all in Graph" })).not.toBeInTheDocument();
  fireEvent.click(within(table).getByRole("button", { name: "Show detail: Second" }));
  expect(select).toHaveBeenCalledWith(expect.objectContaining({ entityType: "FACT", id: "fb" }), expect.any(Object));
  fireEvent.click(screen.getByRole("button", { name: "Restore previous graph" }));
  await waitFor(() => expect(compute.mock.calls.at(-1)[0].facts.map((item) => item.factId)).toEqual(["fa"]));
});

it("TC-03-SEARCH-GRAPH-002 switches both 2D tables independently and emphasizes XY results", async () => {
  const { container } = render(<HasmVisualizerComponent model={model} />);
  await waitFor(() => expect(container.querySelector('[data-fact-id="fa"]')).toBeInTheDocument());
  fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "Alpha" } });
  fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
  const table = await screen.findByRole("complementary", { name: "Search results" });
  expect(within(table).getByText("Alpha")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Show all in Graph" })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("checkbox", { name: "FACT table" }));
  expect(container.querySelector(".HasmVisualizer_FactTablePane")).toHaveClass("HasmVisualizer_FactTableHidden");
  fireEvent.click(screen.getByRole("checkbox", { name: "Search results" }));
  expect(screen.queryByRole("complementary", { name: "Search results" })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("checkbox", { name: "Search results" }));
  fireEvent.click(screen.getByRole("button", { name: "XY EXPERIENCE distribution" }));
  const node = await screen.findByRole("button", { name: "Open EXPERIENCE: Alpha" });
  expect(node.querySelector("circle")).toHaveAttribute("r", "0.85");
  fireEvent.click(within(screen.getByRole("complementary", { name: "Search results" })).getByRole("button", { name: /Alpha/, pressed: false }));
  expect(node.querySelector("circle")).toHaveAttribute("r", "1.05");
  fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "ab" } });
  fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
  const result = await within(screen.getByRole("complementary", { name: "Search results" })).findByRole("button", { name: /ab/, pressed: false });
  const paths = [...container.querySelectorAll('.HasmVisualizer_Distribution path[stroke-dasharray]')];
  expect(paths.some((path) => path.getAttribute("stroke-width") === "0.38")).toBe(true);
  fireEvent.click(result);
  expect(paths.some((path) => path.getAttribute("stroke-width") === "0.55")).toBe(true);
});

it("TC-03-SEARCH-GRAPH-007 emphasizes searched LINKs in the 2D renderer", () => {
  const payload = computeVisualizerLayoutJS(model, { timeScaleMode: "SequentialIndex" });
  const container = document.createElement("div");
  const dispose = createCommitGraph2D(container, payload, getPatternById("classic").colors, null, null, null, null,
    { timeScaleMode: "SequentialIndex" }, model);
  const links = [...container.querySelectorAll('path[stroke-dasharray]')];
  expect(links).toHaveLength(2);
  dispose.setSearchHighlights(new Set(["LINK:ab"]), null);
  expect(links[0]).toHaveAttribute("stroke-width", "2.5");
  expect(links[1]).toHaveAttribute("stroke-width", "1.5");
  dispose.setSearchHighlights(new Set(["LINK:ab"]), "LINK:ab");
  expect(links[0]).toHaveAttribute("stroke-width", "4");
  dispose.setSearchHighlights(new Set(), null);
  expect(links[0]).toHaveAttribute("stroke-width", "1.5");
  dispose();
});

it("TC-03-SEARCH-GRAPH-006 reports an invalid provider response instead of rendering malformed results", async () => {
  const search = vi.fn().mockResolvedValue({ results: [{ id: "broken" }], warnings: [] });
  render(<HasmVisualizerComponent model={model} searchEntities={search} />);
  fireEvent.change(screen.getByLabelText("Search word"), { target: { value: "broken" } });
  fireEvent.click(screen.getByRole("button", { name: "Search", exact: true }));
  expect(await screen.findByRole("alert")).toHaveTextContent("The search provider returned an invalid response.");
  expect(screen.queryByRole("complementary", { name: "Search results" })).not.toBeInTheDocument();
});

it("TC-03-SEARCH-GRAPH-003 keeps only searched LINK endpoints and necessary timeline context", () => {
  const original = structuredClone(model);
  const scoped = searchResultModel(model, [{ entityType: "LINK", id: "ab" }]);
  expect(scoped.links.map((item) => item.linkId)).toEqual(["ab"]);
  expect(scoped.facts.map((item) => item.factId)).toEqual(["fa", "fb"]);
  expect(scoped.experiences.map((item) => item.experienceId)).toEqual(["a", "b"]);
  expect(model).toEqual(original);
  expect(searchResultModel(model, [{ entityType: "FACT", id: "missing" }]).facts).toEqual([]);
  const hierarchy = {
    people: [], links: [],
    experiences: [
      { experienceId: "parent", parentExperienceIds: [] },
      { experienceId: "child", parentExperienceIds: ["parent"] },
    ],
    facts: [
      { factId: "parent-fact", experienceIds: ["parent"], occurredAt: "2025-01-01" },
      { factId: "child-fact", experienceIds: ["child"], occurredAt: "2025-01-02" },
    ],
  };
  const scopedHierarchy = searchResultModel(hierarchy, [{ entityType: "EXPERIENCE", id: "child" }]);
  expect(scopedHierarchy.facts.map((item) => item.factId)).toEqual(["child-fact"]);
  const shared = { ...model, links: [], facts: [
    { factId: "a-only", experienceIds: ["a"], occurredAt: "2025-01-03" },
    { factId: "b-only", experienceIds: ["b"], occurredAt: "2025-01-03" },
    { factId: "shared", experienceIds: ["a", "b"], occurredAt: "2025-01-01" },
  ] };
  expect(searchResultModel(shared, [
    { entityType: "EXPERIENCE", id: "a" }, { entityType: "EXPERIENCE", id: "b" },
  ]).facts.map((item) => item.factId)).toEqual(["shared"]);
});
