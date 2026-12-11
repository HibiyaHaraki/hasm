import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { afterEach, expect, it, vi } from "vitest";
import { computeVisualizerLayoutJS } from "../src/hasm_visualizer/layoutCalculator.js";
import { createCommitGraph, limitRenderedNodes } from "../src/hasm_visualizer/threeCommitGraph.js";
import { getPatternById } from "../src/hasm_color_pattern/src/index.js";
import VisualizerPage from "../src/pages/VisualizerPage";

const mocks = vi.hoisted(() => ({ invoke: vi.fn(), scene: null }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("three", async (importOriginal) => ({
  ...await importOriginal(),
  WebGLRenderer: class {
    constructor() { this.domElement = document.createElement("canvas"); }
    setPixelRatio() {}
    setSize() {}
    render(scene) { mocks.scene = scene; }
    dispose() {}
  },
}));

function intervalModel() {
  return {
    people: [],
    experiences: [
      { experienceId: "root", experienceName: "Root", parentExperienceIds: [] },
      { experienceId: "child", experienceName: "Child", parentExperienceIds: ["root"] },
    ],
    facts: [
      { factId: "instant", factName: "Instant event", occurredAt: "2026-01-02", experienceIds: ["root"] },
      { factId: "interval", factName: "Interval event", occurredAt: "2026-01-01", endTime: "2026-01-03", experienceIds: ["child"] },
    ],
    links: [{ linkId: "relationship", relatedIds: ["instant", "interval", "interval"] }],
  };
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  mocks.invoke.mockReset();
  mocks.scene = null;
});

it.each(["SequentialIndex", "Linear", "Logarithmic"])("TC-03-INTERVAL-001 renders both interval points, translucent spans and two distinct IPC LINK paths in %s", async (mode) => {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function () {
    const height = this.tagName === "TH" || this.tagName === "TR" ? 30 : 400;
    return { left: 0, top: 0, right: 800, bottom: height, width: 800, height };
  });
  const model = intervalModel();
  const payload = computeVisualizerLayoutJS(model, { timeScaleMode: mode });
  const points = payload.nodes3d.filter((node) => node.id === "interval");
  expect(points).toHaveLength(4);
  expect(points.filter((node) => node.isDirectFact)).toHaveLength(2);
  const start = points.find((node) => node.factEndpoint === "start");
  const end = points.find((node) => node.factEndpoint === "end");
  expect(end.z).toBeGreaterThan(start.z);
  expect(payload.lines3d.filter((line) => line.lineType === "LINK")).toHaveLength(2);
  mocks.invoke.mockResolvedValue(payload);
  const { container } = render(<MemoryRouter initialEntries={[{
    pathname: "/visualizer", state: { model, path: "fixture.hasm", isVerified: true,
      visualizerView: { viewMode: "2d", filter: { timeScaleMode: mode, zScaleFactor: 1 } } },
  }]}>
    <Routes>
      <Route path="/visualizer" element={<VisualizerPage />} />
      <Route path="/entity-detail/FACT/interval" element={<div>Interval ticket opened</div>} />
    </Routes>
  </MemoryRouter>);
  await waitFor(() => expect(container.querySelectorAll('[data-fact-interval="interval"]')).toHaveLength(2));
  expect(mocks.invoke).toHaveBeenCalledWith("compute_visualizer_layout", expect.objectContaining({ model }));
  for (const span of container.querySelectorAll("[data-fact-interval]")) {
    expect(span).toHaveAttribute("stroke-opacity", "0.22");
    expect(span).toHaveAttribute("pointer-events", "none");
  }
  const circles = [...container.querySelectorAll('circle[data-fact-id="interval"]')];
  expect(circles).toHaveLength(4);
  expect(new Set(circles.map((circle) => circle.getAttribute("cy"))).size).toBe(2);
  const links = [...container.querySelectorAll("path[stroke-dasharray]")];
  expect(links).toHaveLength(2);
  expect(links[0].getAttribute("d")).not.toBe(links[1].getAttribute("d"));
  fireEvent.click(circles.find((circle) => circle.dataset.factEndpoint === "end"));
  expect(await screen.findByText("Interval ticket opened")).toBeInTheDocument();
});

it("TC-03-INTERVAL-002 keeps legacy Instants single, emits all four interval-to-interval links and budgets endpoint groups atomically", () => {
  const model = intervalModel();
  const legacy = computeVisualizerLayoutJS({ ...model, facts: [model.facts[0]] }, {});
  expect(legacy.nodes3d.filter((node) => node.entityType === "FACT")).toHaveLength(1);
  expect(legacy.lines3d.some((line) => line.lineType === "FACT_INTERVAL")).toBe(false);
  model.facts[0].endTime = "2026-01-04";
  const payload = computeVisualizerLayoutJS(model, {});
  expect(payload.lines3d.filter((line) => line.lineType === "LINK")).toHaveLength(4);
  const { payload: limited } = limitRenderedNodes(payload, 5);
  for (const id of ["instant", "interval"]) {
    const nodes = limited.nodes3d.filter((node) => node.id === id);
    expect(nodes.length === 0 || nodes.some((node) => node.factEndpoint === "start") && nodes.some((node) => node.factEndpoint === "end")).toBe(true);
  }
  expect(limited.lines3d.filter((line) => line.lineType === "FACT_INTERVAL")
    .every((line) => limited.nodes3d.some((node) => node.id === line.id))).toBe(true);
  model.facts[1].endTime = "2025-01-01";
  expect(() => computeVisualizerLayoutJS(model, {})).toThrow("InvalidFactTime");
  model.facts[1].occurredAt = "2026-02-30";
  model.facts[1].endTime = "2026-03-02";
  expect(() => computeVisualizerLayoutJS(model, {})).toThrow("InvalidFactTime");
  const sameDay = { ...intervalModel(), facts: [{
    factId: "short", occurredAt: "2026-01-02T00:00:00+09:00", endTime: "2026-01-01T23:00:00Z", experienceIds: ["root"],
  }] };
  for (const timeScaleMode of ["SequentialIndex", "Linear", "Logarithmic"]) {
    const points = computeVisualizerLayoutJS(sameDay, { timeScaleMode }).nodes3d.filter((node) => node.entityType === "FACT");
    expect(points).toHaveLength(2);
    expect(points[1].z).toBeGreaterThan(points[0].z);
  }
  sameDay.facts[0].endTime = "2026-01-01T15:00:00Z";
  expect(computeVisualizerLayoutJS(sameDay, {}).nodes3d.filter((node) => node.entityType === "FACT")).toHaveLength(1);
});

it("TC-03-INTERVAL-005 builds two 3D endpoint meshes and a transparent non-depth-writing duration tube", () => {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(400);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ fillText() {} });
  const payload = computeVisualizerLayoutJS(intervalModel(), {});
  const container = document.createElement("div");
  const dispose = createCommitGraph(container, payload, getPatternById("classic").colors, vi.fn(), vi.fn());
  const markers = mocks.scene.children.filter((mesh) => mesh.userData?.id === "interval");
  expect(markers).toHaveLength(4);
  expect(new Set(markers.map((mesh) => mesh.position.z)).size).toBe(2);
  const spans = mocks.scene.children.filter((mesh) => mesh.geometry?.type === "TubeGeometry" && mesh.material.opacity === 0.22);
  expect(spans).toHaveLength(2);
  expect(spans.every((mesh) => mesh.material.transparent && !mesh.material.depthWrite)).toBe(true);
  const links = mocks.scene.children.filter((mesh) => mesh.userData?.entityType === "LINK");
  expect(links).toHaveLength(2);
  expect([...links[0].geometry.getAttribute("position").array])
    .not.toEqual([...links[1].geometry.getAttribute("position").array]);
  dispose();
});
