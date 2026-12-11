import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import EntityDetailPage from "../src/pages/EntityDetailPage";
import { externalLinkSite, isExternalUrl } from "../src/features/entityTicket/ExternalLinksEditor";

const openUrl = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl }));
const api = vi.hoisted(() => ({ computeVisualizerLayout: vi.fn(), loadEntityDetail: vi.fn(), checkEntityMtime: vi.fn(), reloadEntityMarkdown: vi.fn(), saveEntityDetail: vi.fn(), switchWorkspaceCleanly: vi.fn(), loadHasmModelDb: vi.fn(), getExternalFavicon: vi.fn() }));
vi.mock("../src/features/hasm/api", async (importOriginal) => ({ ...await importOriginal(), ...api }));
const detail = { name: "Original", markdownBody: "# Detail", loadedMtimeMs: 10, detail: { personName: "Original" } };
function LocationProbe() { const location = useLocation(); return <output data-testid="location">{location.pathname}{location.state?.model ? ":model" : ""}</output>; }
function SavedStateProbe() { const location = useLocation(); return <output data-testid="saved-state">{JSON.stringify(location.state)}</output>; }
function renderTicket(entityType = "PERSON", state = { path: "C:/demo" }) { return render(<MemoryRouter initialEntries={[{ pathname: `/entity-detail/${entityType}/id-1`, state }]}><Routes><Route path="/entity-detail/:entityType/:entityId" element={<EntityDetailPage />} /><Route path="/error-model" element={<LocationProbe />} /><Route path="/error-markdown" element={<LocationProbe />} /><Route path="/visualizer" element={<LocationProbe />} /><Route path="/select" element={<LocationProbe />} /></Routes></MemoryRouter>); }
// [REQ-04-FUNC-301] Flush pending passive effects before dispatching window focus so the
// ticket-bound freshness listener is registered; otherwise the stale (!ticket) listener
// from the loading render can swallow the event and the mtime check never runs (flaky).
async function focusWindow() { await act(async () => {}); window.dispatchEvent(new Event("focus")); }
afterEach(() => { cleanup(); vi.resetAllMocks(); });
beforeEach(() => { api.computeVisualizerLayout.mockResolvedValue({ nodes3d: [], lines3d: [], warnings: [] }); api.getExternalFavicon.mockResolvedValue(null); });
describe("SEQ-04 entity ticket", () => {
  const referenceModel = {
    people: [{ personId: "person-ada", personName: "Ada Lovelace" }],
    experiences: [
      { experienceId: "exp-life", experienceName: "Life in London" },
      { experienceId: "exp-research", experienceName: "Analytical Engine research" },
    ],
    facts: [{ factId: "fact-notes", factName: "Published notes" }],
    links: [
      { linkId: "link-out", linkName: "Inspired research", linkType: "inspires", relatedIds: ["id-1", "exp-research"] },
      { linkId: "link-in", linkName: "Documented by Ada", linkType: "documents", relatedIds: ["person-ada", "id-1"] },
      { linkId: "link-explicit", linkName: "Further reading", linkType: "references", relatedIds: ["person-ada", "exp-life"] },
      { linkId: "link-unrelated", linkName: "Unrelated relationship", linkType: "references", relatedIds: ["person-ada", "fact-notes"] },
    ],
  };
  it("TC-04-OWNER-001 shows distinct recursive owners as navigable PERSON references", async () => {
    const nil = "00000000-0000-0000-0000-000000000000";
    const model = {
      people: [{ personId: "ada", personName: "Ada" }, { personId: "grace", personName: "Grace" }],
      experiences: [
        { experienceId: "root", personId: "ada", parentExperienceIds: [] },
        { experienceId: "other", personId: "grace", parentExperienceIds: [] },
        { experienceId: "parent", personId: nil, parentExperienceIds: ["root", "other"] },
      ], facts: [], links: [],
    };
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { personId: nil, parentExperienceIds: ["parent", "root"] } });
    renderTicket("EXPERIENCE", { path: "C:/demo", model, isVerified: true });
    const region = within(await screen.findByRole("region", { name: "Details" }));
    expect(region.getAllByRole("link", { name: "Open PERSON: Ada" })).toHaveLength(1);
    expect(region.getAllByRole("link", { name: "Open PERSON: Grace" })).toHaveLength(1);
    expect(region.getByRole("link", { name: "Open PERSON: Ada" })).toHaveAttribute("href", "/entity-detail/PERSON/ada");
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
  });

  it("TC-04-OWNER-002 handles missing and cyclic parents without a false nil owner", async () => {
    const nil = "00000000-0000-0000-0000-000000000000";
    const model = { people: [], facts: [], links: [], experiences: [
      { experienceId: "parent", personId: nil, parentExperienceIds: ["id-1", "missing"] },
    ] };
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { personId: nil, parentExperienceIds: ["parent"] } });
    renderTicket("EXPERIENCE", { path: "C:/demo", model, isVerified: true });
    const region = within(await screen.findByRole("region", { name: "Details" }));
    expect(region.getByText("Not set")).toBeInTheDocument();
    expect(region.queryByRole("link", { name: /Open PERSON/ })).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Details" })).not.toHaveTextContent(nil);
  });
  it.each(["PERSON", "EXPERIENCE", "FACT", "LINK"])("TC-04-REACT-REF-009 displays the %s identity and UUID in the header", async (type) => {
    api.loadEntityDetail.mockResolvedValue(detail);
    renderTicket(type);
    const identity = (await screen.findByText("id-1")).closest(".ticket-entity-identity");
    expect(within(identity).getByRole("img", { name: type })).toBeVisible();
    expect(identity).not.toHaveTextContent(type);
  });
  it("TC-04-ICON-001 keeps localized conversion and deletion actions accessible with icon labels", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    renderTicket("FACT", { path: "C:/demo", model: referenceModel, isVerified: true });
    const convert = await screen.findByRole("button", { name: "Convert to EXPERIENCE" });
    expect(convert.querySelector(".HasmEntityIcon_EXPERIENCE")).toBeVisible();
    expect(convert.querySelector('[aria-hidden="true"]')).not.toHaveTextContent("EXPERIENCE");
    fireEvent.change(screen.getByLabelText("Language"), { target: { value: "ja" } });
    expect(screen.getByRole("button", { name: "EXPERIENCEに変換" }).querySelector(".HasmEntityIcon_EXPERIENCE")).toBeVisible();
    const remove = screen.getByRole("button", { name: "FACTを削除" });
    expect(remove.querySelector(".HasmEntityIcon_FACT")).toBeVisible();
    fireEvent.click(remove);
    expect(screen.getByRole("dialog", { name: "FACTを削除しますか？" })).toBeVisible();
  });
  it("TC-04-REACT-DISPLAY-004 presents Markdown and entity information together in the responsive ticket layout", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    renderTicket("PERSON");
    expect(await screen.findByRole("article", { name: "Markdown preview" })).toBeInTheDocument();
    const layout = document.querySelector(".ticket-grid");
    expect(layout.querySelector(".ticket-main-column")).toContainElement(
      screen.getByRole("article", { name: "Markdown preview" }),
    );
    expect(layout.querySelector(".ticket-sidebar")).toContainElement(
      screen.getByRole("region", { name: "Details" }),
    );
    expect(layout.querySelector(".ticket-sidebar")).toContainElement(
      screen.getByRole("region", { name: "External links" }),
    );
  });
  it.each([
    ["2026-10-29", new Intl.DateTimeFormat("en-US", {
      year: "numeric", month: "long", day: "numeric", timeZone: "UTC",
    }).format(new Date("2026-10-29T00:00:00.000Z"))],
    ["2026-10-29T13:45:00Z", new Intl.DateTimeFormat("en-US", {
      year: "numeric", month: "long", day: "numeric", hour: "numeric", minute: "2-digit", timeZoneName: "short",
    }).format(new Date("2026-10-29T13:45:00Z"))],
    ["not-a-date", "not-a-date"],
  ])("TC-04-REACT-TIME-001 shows FACT occurrence %s in readable date/time format", async (occurredAt, expected) => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { occurredAt } });
    renderTicket("FACT");
    const region = within(await screen.findByRole("region", { name: "Details" }));
    expect(region.getByText(expected, { exact: true })).toBeInTheDocument();
  });
  it.each([
    ["PERSON", { birthday: "1815-12-10", die: "1852-11-27" }, "生年月日"],
    ["EXPERIENCE", { personId: "person-ada" }, "所有者"],
    ["FACT", { occurredAt: "2026-10-29" }, "発生日時"],
    ["LINK", { linkType: "references", relatedIds: ["person-ada"] }, "関係の種類"],
  ])("TC-04-REACT-DISPLAY-001 translates %s chrome without changing content or loading again", async (type, fields, label) => {
    api.loadEntityDetail.mockResolvedValue({
      ...detail, markdownBody: "# Details\n\nOriginal English document.", detail: { ...fields, link: ["https://example.org"] },
    });
    renderTicket(type, { path: "C:/demo", model: referenceModel, isVerified: true });
    const preview = await screen.findByRole("article", { name: "Markdown preview" });
    const originalHtml = preview.innerHTML;
    fireEvent.change(screen.getByLabelText("Language"), { target: { value: "ja" } });
    expect(screen.getByRole("main")).toHaveAttribute("lang", "ja");
    expect(screen.getByRole("region", { name: "詳細" })).toHaveTextContent(label);
    expect(screen.getByRole("button", { name: "概要を編集" })).toHaveTextContent("Original");
    expect(screen.getByRole("button", { name: "HASM AppでMarkdownを編集" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "外部リンク1を編集" })).toHaveTextContent("https://example.org");
    expect(preview.innerHTML).toBe(originalHtml);
    if (type === "PERSON") expect(screen.getByRole("region", { name: "詳細" })).toHaveTextContent("1815年12月10日");
    fireEvent.change(screen.getByLabelText("言語"), { target: { value: "en" } });
    expect(screen.getByRole("region", { name: "Details" })).toBeInTheDocument();
    expect(api.loadEntityDetail).toHaveBeenCalledTimes(1);
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
  });
  it.each([
    ["2026-10-29", { year: "numeric", month: "long", day: "numeric", timeZone: "UTC" }],
    ["2026-10-29T13:45:00Z", { year: "numeric", month: "long", day: "numeric", hour: "numeric", minute: "2-digit", timeZoneName: "short" }],
    ["not-a-date", null],
    ["2026-02-30", null],
  ])("TC-04-REACT-DISPLAY-002 localizes occurrence %s and preserves its calendar draft", async (occurredAt, options) => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { occurredAt } });
    renderTicket("FACT");
    fireEvent.change(await screen.findByLabelText("Language"), { target: { value: "ja" } });
    const expected = options ? new Intl.DateTimeFormat("ja-JP", options).format(new Date(occurredAt)) : occurredAt;
    expect(within(screen.getByRole("region", { name: "詳細" })).getByText(expected)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "詳細を編集" }));
    expect(screen.getByLabelText("開始日")).toHaveValue(options ? occurredAt.slice(0, 10) : "");
    fireEvent.change(screen.getByLabelText("開始日"), { target: { value: "2026-11-01" } });
    fireEvent.change(screen.getByLabelText("言語"), { target: { value: "en" } });
    expect(screen.getByLabelText("Start date")).toHaveValue("2026-11-01");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-DISPLAY-003 applies all text sizes without discarding a draft and resets on remount", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    const view = renderTicket();
    fireEvent.click(await screen.findByRole("button", { name: "Edit summary" }));
    fireEvent.change(screen.getByLabelText("Summary"), { target: { value: "Unsaved title" } });
    for (const size of ["small", "large", "medium"]) {
      fireEvent.change(screen.getByLabelText("Text size"), { target: { value: size } });
      expect(screen.getByRole("main")).toHaveClass(`ticket-text-${size}`);
      expect(screen.getByLabelText("Summary")).toHaveValue("Unsaved title");
    }
    fireEvent.change(screen.getByLabelText("Language"), { target: { value: "ja" } });
    fireEvent.change(screen.getByLabelText("文字サイズ"), { target: { value: "small" } });
    expect(screen.getByLabelText("概要")).toHaveValue("Unsaved title");
    view.unmount();
    renderTicket();
    expect(await screen.findByLabelText("Language")).toHaveValue("en");
    expect(screen.getByLabelText("Text size")).toHaveValue("medium");
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-DISPLAY-004 translates validation, relationship fallbacks and external-link editors", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { personIds: ["missing"], link: [] } });
    renderTicket("FACT", { path: "C:/demo", model: referenceModel, isVerified: true });
    fireEvent.change(await screen.findByLabelText("Language"), { target: { value: "ja" } });
    expect(screen.getByRole("region", { name: "詳細" })).toHaveTextContent("PERSONは利用できません");
    fireEvent.click(screen.getByRole("button", { name: "詳細を編集" }));
    fireEvent.click(screen.getByRole("button", { name: "保存" }));
    expect(screen.getByText("人物には有効なエンティティのUUIDを入力してください。")).toHaveAttribute("role", "status");
    fireEvent.change(screen.getByLabelText("言語"), { target: { value: "en" } });
    expect(screen.getByText("People must contain valid entity UUIDs.")).toHaveAttribute("role", "status");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    fireEvent.change(screen.getByLabelText("Language"), { target: { value: "ja" } });
    fireEvent.click(screen.getByRole("button", { name: "外部リンクを編集" }));
    fireEvent.click(screen.getByRole("button", { name: "リンクを追加" }));
    expect(screen.getByLabelText("リンク1")).toHaveValue("");
    expect(screen.getByRole("button", { name: "リンク1を削除" })).toBeInTheDocument();
    expect(screen.getByText("認証情報や空白を含まないHTTP(S)の絶対URLを入力してください。")).toBeInTheDocument();
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
  });
  it.each([
    ["PERSON", { linkIds: ["link-out"] }, "LINK", "link-out", "Inspired research"],
    ["EXPERIENCE", { personId: "person-ada" }, "PERSON", "person-ada", "Ada Lovelace"],
    ["EXPERIENCE", { parentExperienceIds: ["exp-life"] }, "EXPERIENCE", "exp-life", "Life in London"],
    ["EXPERIENCE", { linkIds: ["link-out"] }, "LINK", "link-out", "Inspired research"],
    ["FACT", { personIds: ["person-ada"] }, "PERSON", "person-ada", "Ada Lovelace"],
    ["FACT", { experienceIds: ["exp-life"] }, "EXPERIENCE", "exp-life", "Life in London"],
    ["FACT", { linkIds: ["link-out"] }, "LINK", "link-out", "Inspired research"],
    ["LINK", { relatedIds: ["person-ada"] }, "PERSON", "person-ada", "Ada Lovelace"],
    ["LINK", { relatedIds: ["exp-life"] }, "EXPERIENCE", "exp-life", "Life in London"],
    ["LINK", { relatedIds: ["fact-notes"] }, "FACT", "fact-notes", "Published notes"],
    ["LINK", { relatedIds: ["link-out"] }, "LINK", "link-out", "Inspired research"],
  ])("TC-04-REACT-REF-007 opens a %s Details reference without editing (case %#)", async (source, fields, target, id, title) => {
    api.loadEntityDetail.mockImplementation(async (_root, type, requestedId) => requestedId === "id-1"
      ? { ...detail, detail: fields }
      : { ...detail, name: title, detail: { [`${type.toLowerCase()}Name`]: title } });
    renderTicket(source, { path: "C:/demo", model: referenceModel, isVerified: true });
    const region = within(await screen.findByRole("region", { name: "Details" }));
    const reference = region.getByRole("link", { name: `Open ${target}: ${title}` });
    expect(reference).toHaveAttribute("href", `/entity-detail/${target}/${id}`);
    expect(reference).toHaveClass("badge", "ticket-entity-badge", "ticket-entity-reference");
    expect(screen.queryByRole("form")).not.toBeInTheDocument();
    fireEvent.click(reference);
    expect(await screen.findByRole("heading", { name: title })).toBeInTheDocument();
    expect(api.loadEntityDetail).toHaveBeenLastCalledWith("C:/demo", target, id);
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-REF-008 disables Details navigation during drafts and after save", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { personIds: ["person-ada"] } });
    api.saveEntityDetail.mockResolvedValue({});
    renderTicket("FACT", { path: "C:/demo", model: referenceModel, isVerified: true });
    const region = within(await screen.findByRole("region", { name: "Details" }));
    expect(region.getByRole("link", { name: "Open PERSON: Ada Lovelace" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Edit summary" }));
    expect(region.queryByRole("link")).not.toBeInTheDocument();
    expect(region.getByText("Ada Lovelace")).toHaveAttribute("aria-disabled", "true");
    expect(region.getByText("Ada Lovelace")).not.toHaveClass("ticket-entity-badge");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(region.getByRole("link", { name: "Open PERSON: Ada Lovelace" }))
      .toHaveClass("badge", "ticket-entity-badge");
    fireEvent.click(screen.getByRole("button", { name: "Edit summary" }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByText("Metadata saved. Workspace requires re-verification.");
    expect(region.queryByRole("link")).not.toBeInTheDocument();
    expect(region.getByText("Ada Lovelace")).toHaveAttribute("aria-disabled", "true");
    expect(region.getByText("Return to Visualizer to re-verify before opening referenced entities.")).toBeInTheDocument();
  });
  it.each(["PERSON", "EXPERIENCE", "FACT", "LINK"])("TC-04-REACT-INLINE-005 explicitly edits and cancels %s Details", async (type) => {
    api.loadEntityDetail.mockResolvedValue(detail);
    renderTicket(type);
    fireEvent.click(await screen.findByRole("button", { name: "Edit details" }));
    expect(screen.getByRole("form", { name: "Edit details" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save" })).toBeInTheDocument();
    const input = screen.getByLabelText({ PERSON: "Birthday", EXPERIENCE: "Owner person", FACT: "Start date", LINK: "Relationship type" }[type]);
    expect(input).toHaveFocus();
    fireEvent.change(input, { target: { value: input.type === "date" ? "2024-02-29" : "Discard this" } });
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("form")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit details" })).toHaveFocus();
    expect(screen.getByRole("region", { name: "Details" })).not.toHaveTextContent("Discard this");
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
  });
  it.each([
    ["EXPERIENCE", { personId: "person-ada", parentExperienceIds: ["exp-life"] }, ["Ada Lovelace", "Life in London"]],
    ["FACT", { personIds: ["person-ada"], experienceIds: ["exp-life", "exp-research"] }, ["Ada Lovelace", "Life in London", "Analytical Engine research"]],
    ["LINK", { relatedIds: ["person-ada", "exp-research"] }, ["Ada Lovelace", "Analytical Engine research"]],
  ])("TC-04-REACT-REF-001 displays titles instead of IDs in %s reference information", async (type, fields, titles) => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: fields });
    const view = renderTicket(type, { path: "C:/demo", model: referenceModel });
    const values = await screen.findByRole("region", { name: "Details" });
    for (const title of titles) expect(values).toHaveTextContent(title);
    for (const id of ["person-ada", "exp-life", "exp-research", "id-1"]) expect(values).not.toHaveTextContent(id);
    for (const id of ["person-ada", "exp-life", "exp-research"]) expect(view.container).not.toHaveTextContent(id);
    expect(view.container.querySelector("form, input, textarea")).toBeNull();
    expect(screen.getAllByRole("combobox")).toHaveLength(2);
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-REF-001 displays graph links as readable, wrapping bullets", async () => {
    api.loadEntityDetail.mockResolvedValue({
      ...detail,
      detail: { linkIds: ["link-out", "link-explicit"] },
    });
    const view = renderTicket("PERSON", { path: "C:/demo", model: referenceModel, isVerified: true });
    const region = within(await screen.findByRole("region", { name: "Details" }));
    const bullets = region.getByRole("list");
    expect(bullets).toHaveClass("ticket-detail-references");
    expect(within(bullets).getAllByRole("listitem")).toHaveLength(2);
    expect(within(bullets).getByRole("link", { name: "Open LINK: Inspired research" })).toHaveTextContent("Inspired research");
    expect(within(bullets).getByRole("link", { name: "Open LINK: Further reading" })).toHaveTextContent("Further reading");
    expect(view.container).not.toHaveTextContent("link-out");
    expect(view.container).not.toHaveTextContent("link-explicit");
  });
  it.each([
    [["person-ada", "exp-research"], [["PERSON", "Ada Lovelace"], ["EXPERIENCE", "Analytical Engine research"]]],
    [["fact-second", "fact-notes"], [["FACT", "Another fact"], ["FACT", "Published notes"]]],
    [["fact-second", "person-ada", "fact-notes"], [["FACT", "Another fact"], ["PERSON", "Ada Lovelace"], ["FACT", "Published notes"]]],
    [["link-out", "missing-endpoint"], [["LINK", "Inspired research"], [null, "Unavailable entity"]]],
  ])("TC-04-REACT-REF-010 displays LINK endpoint types with nested title bullets (case %#)", async (relatedIds, endpoints) => {
    api.loadEntityDetail.mockResolvedValue({
      ...detail,
      detail: { relatedIds },
    });
    const model = { ...referenceModel, facts: [...referenceModel.facts, { factId: "fact-second", factName: "Another fact" }] };
    const view = renderTicket("LINK", { path: "C:/demo", model, isVerified: true });
    const region = within(await screen.findByRole("region", { name: "Details" }));
    const bullets = region.getAllByRole("list")[0];
    expect(bullets).toHaveClass("ticket-detail-references");
    const types = [...new Set(endpoints.map(([type]) => type))];
    expect(bullets.children).toHaveLength(types.length);
    types.forEach((type, index) => {
      const item = bullets.children[index];
      if (type) expect(within(item).getAllByRole("img", { name: type })[0]).toBeVisible();
      else expect(item).toHaveTextContent("Unavailable entity");
      const nested = within(item).getByRole("list");
      const groupedEndpoints = endpoints.map(([endpointType, title], endpointIndex) => ({
        type: endpointType, title, id: relatedIds[endpointIndex],
      })).filter((endpoint) => endpoint.type === type);
      const titles = within(nested).getAllByRole("listitem");
      expect(titles).toHaveLength(groupedEndpoints.length);
      groupedEndpoints.forEach(({ title, id }, titleIndex) => {
        expect(titles[titleIndex]).toHaveTextContent(title);
        if (type) {
          expect(within(titles[titleIndex]).getByRole("link", { name: `Open ${type}: ${title}` }))
            .toHaveAttribute("href", `/entity-detail/${type}/${id}`);
        } else {
          expect(within(titles[titleIndex]).queryByRole("link")).not.toBeInTheDocument();
        }
      });
    });
    for (const id of relatedIds) expect(view.container).not.toHaveTextContent(id);
  });
  it.each(["PERSON", "EXPERIENCE", "FACT"])("TC-04-REACT-REF-002 lists incoming, outgoing and explicit LINK entities once for %s", async (type) => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { linkIds: ["link-out", "link-out", "link-explicit"], link: ["https://example.org"] } });
    renderTicket(type, { path: "C:/demo", model: referenceModel });
    const region = await screen.findByRole("region", { name: "Related LINK entities" });
    const links = within(region);
    const relationships = region.querySelector(".ticket-relationships");
    expect(relationships.children).toHaveLength(3);
    const inspired = links.getByRole("button", { name: "Open LINK: Inspired research" }).parentElement;
    expect(within(inspired).getByText("Inspired research")).toHaveClass("badge", "ticket-entity-badge");
    const inspiredDetails = within(inspired).getByText("Relationship details");
    expect(inspiredDetails.closest("details")).not.toHaveAttribute("open");
    fireEvent.click(inspiredDetails);
    expect(inspired).toHaveTextContent("Relationship type: inspires");
    expect(inspired).toHaveTextContent("Connected entities:");
    expect(within(inspired).getByText("Original")).toBeInTheDocument();
    expect(within(inspired).getByText("Analytical Engine research")).toBeInTheDocument();
    expect(within(inspired).getAllByRole("list")).toHaveLength(2);
    const documentedByAda = links.getByRole("button", { name: "Open LINK: Documented by Ada" }).parentElement;
    fireEvent.click(within(documentedByAda).getByText("Relationship details"));
    expect(within(documentedByAda).getByText("Ada Lovelace")).toBeInTheDocument();
    expect(within(documentedByAda).getByText("Original")).toBeInTheDocument();
    const furtherReading = links.getByRole("button", { name: "Open LINK: Further reading" }).parentElement;
    fireEvent.click(within(furtherReading).getByText("Relationship details"));
    expect(within(furtherReading).getByText("Ada Lovelace")).toBeInTheDocument();
    expect(within(furtherReading).getByText("Life in London")).toBeInTheDocument();
    expect(links.queryByText("Unrelated relationship")).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "External links" })).toHaveTextContent("https://example.org");
    fireEvent.click(screen.getByRole("button", { name: "Edit summary" }));
    expect(links.getByRole("button", { name: "Open LINK: Inspired research" })).toBeDisabled();
    expect(within(inspired).getByText("Inspired research")).not.toHaveClass("ticket-entity-badge");
  });
  it("TC-04-REACT-REF-003 handles unavailable references without displaying opaque IDs", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { personIds: ["missing-person"], experienceIds: ["missing-experience"], linkIds: ["missing-link"] } });
    const view = renderTicket("FACT", { path: "C:/demo", model: referenceModel });
    const values = await screen.findByRole("region", { name: "Details" });
    expect(values).toHaveTextContent("Unavailable PERSON");
    expect(values).toHaveTextContent("Unavailable EXPERIENCE");
    expect(values).toHaveTextContent("Unavailable LINK");
    expect(screen.getByText("Referenced LINK information is unavailable.")).toBeInTheDocument();
    expect(view.container).not.toHaveTextContent("missing-person");
    expect(view.container).not.toHaveTextContent("missing-experience");
    expect(view.container).not.toHaveTextContent("missing-link");
    expect(within(values).queryByRole("link")).not.toBeInTheDocument();
  });
  it("TC-04-REACT-REF-004 shows empty and missing-workspace relationship states explicitly", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    renderTicket("PERSON", { path: "C:/demo", model: { people: [], experiences: [], facts: [], links: [] } });
    expect(await screen.findByText("No related LINK entities.")).toBeInTheDocument();
    cleanup();
    renderTicket();
    expect(await within(await screen.findByRole("region", { name: "Related LINK entities" })).findByText("Workspace relationship information is unavailable.")).toBeInTheDocument();
  });
  it("TC-04-REACT-REF-005 opens a related LINK with the workspace context", async () => {
    api.loadEntityDetail.mockImplementation(async (_root, type, id) => type === "LINK"
      ? { ...detail, name: "Inspired research", detail: referenceModel.links.find((link) => link.linkId === id) }
      : detail);
    renderTicket("PERSON", { path: "C:/demo", model: referenceModel, isVerified: true });
    fireEvent.click(await screen.findByRole("button", { name: "Open LINK: Inspired research" }));
    expect(await screen.findByRole("heading", { name: "Inspired research" })).toBeInTheDocument();
    expect(api.loadEntityDetail).toHaveBeenLastCalledWith("C:/demo", "LINK", "link-out");
    expect(screen.getByRole("region", { name: "Details" })).toHaveTextContent("Analytical Engine research");
    expect(screen.queryByRole("region", { name: "Related LINK entities" })).not.toBeInTheDocument();
  });
  it("TC-04-REACT-REF-006 updates endpoint titles after save and preserves re-verification before related navigation", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.saveEntityDetail.mockResolvedValue({});
    renderTicket("PERSON", { path: "C:/demo", model: referenceModel, isVerified: true });
    fireEvent.click(await screen.findByRole("button", { name: "Edit summary" }));
    fireEvent.change(screen.getByLabelText("Summary"), { target: { value: "Updated title" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByRole("heading", { name: "Updated title" });
    const link = screen.getByRole("button", { name: "Open LINK: Inspired research" });
    const relationship = link.parentElement;
    expect(relationship).toHaveTextContent("Updated title");
    expect(within(relationship).getByText("Analytical Engine research")).toBeInTheDocument();
    expect(link).toBeDisabled();
    expect(within(relationship).getByText("Inspired research")).not.toHaveClass("ticket-entity-badge");
    expect(within(screen.getByRole("region", { name: "Related LINK entities" })).getByText("Return to Visualizer to re-verify before opening related entities.")).toBeInTheDocument();
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
  });
  it.each(["PERSON", "EXPERIENCE", "FACT", "LINK"])("TC-04-REACT-INLINE-001 opens %s in reading mode without editing forms", async (type) => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { ...detail.detail, link: ["https://example.org"] } });
    const view = renderTicket(type);
    expect(await screen.findByRole("heading", { name: "Original" })).toBeInTheDocument();
    expect(screen.getByRole("article", { name: "Markdown preview" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit external link 1" })).toHaveTextContent("https://example.org");
    expect(view.container.querySelector("form, input, textarea")).toBeNull();
    expect(screen.getAllByRole("combobox")).toHaveLength(2);
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-INLINE-002 edits only the clicked summary, cancels with Escape and saves explicitly", async () => {
    const loaded = { ...detail, detail: { personName: "Original", birthday: "1815-12-10", link: ["https://example.org"] } };
    api.loadEntityDetail.mockResolvedValue(loaded);
    api.saveEntityDetail.mockResolvedValue({});
    renderTicket();
    const summary = await screen.findByRole("button", { name: "Edit summary" });
    fireEvent.click(summary);
    const input = screen.getByRole("textbox", { name: "Summary" });
    expect(input).toHaveFocus();
    expect(screen.getAllByRole("textbox")).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Edit details" })).toBeDisabled();
    fireEvent.change(input, { target: { value: "Not saved" } });
    fireEvent.blur(input);
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
    fireEvent.keyDown(input, { key: "Escape" });
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Original" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit summary" })).toHaveFocus();
    fireEvent.click(screen.getByRole("button", { name: "Edit summary" }));
    fireEvent.change(screen.getByLabelText("Summary"), { target: { value: "Updated" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("heading", { name: "Updated" })).toBeInTheDocument();
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(api.saveEntityDetail).toHaveBeenCalledWith("PERSON", "C:/demo", { ...loaded.detail, personName: "Updated" });
  });
  it.each([
    ["PERSON", { personName: "Original", birthday: "", die: "", linkIds: [] }, "Birthday", "1815-12-10", { birthday: "1815-12-10", die: "", linkIds: [] }],
    ["EXPERIENCE", { experienceName: "Original", personId: "11111111-1111-1111-1111-111111111111", parentExperienceIds: [], linkIds: [] }, "Owner person", "22222222-2222-2222-2222-222222222222", { personId: "22222222-2222-2222-2222-222222222222", parentExperienceIds: [], linkIds: [] }],
    ["FACT", { factName: "Original", occurredAt: "", experienceIds: [], personIds: [], linkIds: [] }, "Start date", "2026-10-29", { occurredAt: "2026-10-29", endTime: "2026-10-29", experienceIds: [], personIds: [], linkIds: [] }],
    ["LINK", { linkName: "Original", linkType: "references", relatedIds: [] }, "Relationship type", "supports", { linkType: "supports", relatedIds: [] }],
  ])("TC-04-REACT-INLINE-003 edits typed %s details without changing summary, Markdown or external links", async (type, metadata, label, value, patch) => {
    const stored = { ...metadata, link: ["https://example.org"], markdown: "# Unchanged", markdownPath: "entity/main.md" };
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: stored });
    api.saveEntityDetail.mockResolvedValue({});
    renderTicket(type);
    fireEvent.click(await screen.findByRole("button", { name: "Edit details" }));
    expect(screen.queryByRole("textbox", { name: "Summary" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add link" })).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByText("Metadata saved. Workspace requires re-verification.");
    expect(api.saveEntityDetail).toHaveBeenCalledWith(type, "C:/demo", { ...stored, ...patch });
    const displayedValue = type === "FACT" || type === "PERSON"
      ? new Intl.DateTimeFormat("en-US", {
        year: "numeric", month: "long", day: "numeric", timeZone: "UTC",
      }).format(new Date(`${value}T00:00:00.000Z`))
      : type === "EXPERIENCE" ? "Unavailable PERSON" : value;
    expect(screen.getByRole("region", { name: "Details" })).toHaveTextContent(displayedValue);
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  });
  it("TC-04-REACT-INLINE-004 keeps the editor on validation/save failure and prevents duplicate saves", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { ...detail.detail, linkIds: [] } });
    let rejectSave;
    api.saveEntityDetail.mockImplementation(() => new Promise((_resolve, reject) => { rejectSave = reject; }));
    renderTicket();
    fireEvent.click(await screen.findByRole("button", { name: "Edit details" }));
    const ids = screen.getByLabelText("Graph links");
    fireEvent.change(ids, { target: { value: "not-a-uuid" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByText("Graph links must contain valid entity UUIDs.")).toHaveAttribute("role", "status");
    expect(ids).toHaveValue("not-a-uuid");
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
    fireEvent.change(ids, { target: { value: "11111111-1111-1111-1111-111111111111" } });
    const form = ids.closest("form");
    fireEvent.submit(form);
    fireEvent.submit(form);
    expect(api.saveEntityDetail).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Refresh Markdown" })).toBeDisabled();
    rejectSave(new Error("Database is locked"));
    expect(await screen.findByText("Database is locked")).toHaveAttribute("role", "status");
    expect(ids).toHaveValue("11111111-1111-1111-1111-111111111111");
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Details" })).toHaveTextContent("None");
    expect(screen.getByRole("button", { name: "Edit details" })).toHaveFocus();
  });
  it.each(["PERSON", "EXPERIENCE", "FACT", "LINK"])("TC-04-REACT-PREVIEW-001 renders formatted Markdown for %s", async (type) => {
    api.loadEntityDetail.mockResolvedValue({
      ...detail,
      markdownBody: "# Reading\n\nA **strong** and *quiet* page.\n\n- First item\n- Second item\n\n> Quotation\n\n```js\nconst value = 1;\n```\n\n| Name | Value |\n| --- | --- |\n| Ink | Paper |",
    });
    renderTicket(type);
    const preview = within(await screen.findByRole("article", { name: "Markdown preview" }));
    expect(preview.getByRole("heading", { name: "Reading", level: 1 })).toBeInTheDocument();
    expect(preview.getByText("strong").tagName).toBe("STRONG");
    expect(preview.getByText("quiet").tagName).toBe("EM");
    expect(preview.getAllByRole("listitem")).toHaveLength(2);
    expect(preview.getByText("Quotation").closest("blockquote")).toBeInTheDocument();
    expect(preview.getByText("const value = 1;").closest("pre")).toBeInTheDocument();
    expect(preview.getByRole("table")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit Markdown in HASM App" }).closest(".markdown-panel")).toBeInTheDocument();
  });
  it("TC-04-REACT-PREVIEW-002 escapes raw HTML and rejects executable Markdown URLs", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, markdownBody: '<script>alert(1)</script>\n\n<img src=x onerror="alert(1)">\n\n[Unsafe](javascript:alert(1))' });
    renderTicket();
    const preview = await screen.findByRole("article", { name: "Markdown preview" });
    expect(preview.querySelector("script, img, [onerror]")).toBeNull();
    expect(within(preview).queryByRole("link")).not.toBeInTheDocument();
    expect(preview).toHaveTextContent("<script>alert(1)</script>");
  });
  it("TC-04-REACT-PREVIEW-003 opens preview links through the OS and displays failures", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, markdownBody: "[Reference](https://example.org/page)\n\n[Relative](other.md)" });
    openUrl.mockRejectedValue(new Error("Browser unavailable"));
    renderTicket();
    fireEvent.click(await screen.findByRole("link", { name: "Reference" }));
    expect(openUrl).toHaveBeenCalledWith("https://example.org/page");
    expect(await screen.findByRole("alert")).toHaveTextContent("Browser unavailable");
    fireEvent.click(screen.getByRole("link", { name: "Relative" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Only absolute HTTP(S)");
    expect(openUrl).toHaveBeenCalledTimes(1);
  });
  it("TC-04-REACT-LINK-001 edits, saves, cancels and clears external links for every entity", async () => {
    for (const type of ["PERSON", "EXPERIENCE", "FACT", "LINK"]) {
      api.getExternalFavicon.mockResolvedValue("data:image/png;base64,Zm9v");
      const original = ["https://x.com/ada/status/1", "https://www.google.com/maps/place/Tokyo"];
      api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { link: original, [`${type.toLowerCase()}Name`]: "Original" } });
      api.saveEntityDetail.mockResolvedValue({});
      renderTicket(type);
      await screen.findByRole("button", { name: "Edit summary" });
      await vi.waitFor(() => expect(screen.getByRole("button", { name: "Edit external link 1" }).querySelector(".external-link-favicon"))
        .toHaveAttribute("src", "data:image/png;base64,Zm9v"));
      expect(screen.getByRole("button", { name: "Edit external link 2" }).querySelector(".external-link-favicon"))
        .toHaveAttribute("src", "data:image/png;base64,Zm9v");
      fireEvent.click(screen.getByRole("button", { name: "Edit external link 1" }));
      const addLinkButton = screen.getByRole("button", { name: "Add link" });
      expect(addLinkButton).toHaveClass("btn-add-item");
      expect(addLinkButton.querySelector(".btn-add-item-mark")).toHaveTextContent("+");
      expect(addLinkButton.querySelector(".btn-add-item-mark")).toHaveAttribute("aria-hidden", "true");
      expect(screen.getByLabelText("Link 1")).toHaveValue(original[0]);
      expect(screen.getByRole("button", { name: "Remove link 1" })).toBeInTheDocument();
      expect(document.querySelector(".external-link-preview")).toBeNull();
      expect(screen.queryByText(original[0], { exact: true })).not.toBeInTheDocument();
      fireEvent.click(addLinkButton);
      fireEvent.change(screen.getByLabelText("Link 3"), { target: { value: "https://example.org/page?a=1#part" } });
      expect(document.querySelector(".external-link-preview")).toBeNull();
      expect(screen.queryByText("https://example.org/page?a=1#part", { exact: true })).not.toBeInTheDocument();
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await vi.waitFor(() => expect(api.saveEntityDetail).toHaveBeenCalledWith(type, "C:/demo", {
        link: [...original, "https://example.org/page?a=1#part"], [`${type.toLowerCase()}Name`]: "Original",
      }));
      fireEvent.click(await screen.findByRole("button", { name: "Edit external link 1" }));
      fireEvent.change(screen.getByLabelText("Link 1"), { target: { value: "https://google.com/search?q=HASM" } });
      expect(document.querySelector(".external-link-preview")).toBeNull();
      expect(screen.queryByText("https://google.com/search?q=HASM", { exact: true })).not.toBeInTheDocument();
      fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
      expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
      fireEvent.click(screen.getByRole("button", { name: "Edit external link 1" }));
      expect(screen.getByLabelText("Link 1")).toHaveValue(original[0]);
      for (let index = 0; index < 3; index += 1) fireEvent.click(screen.getByRole("button", { name: "Remove link 1" }));
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await vi.waitFor(() => expect(api.saveEntityDetail).toHaveBeenLastCalledWith(type, "C:/demo", expect.objectContaining({ link: [] })));
      cleanup(); vi.resetAllMocks();
    }
  });
  it("TC-04-REACT-LINK-007 loads page favicons in reading mode without duplicating URLs in the editor", async () => {
    const url = "https://example.org/articles?id=private#section";
    const favicon = "data:image/png;base64,aWNvbg==";
    api.getExternalFavicon.mockResolvedValue(favicon);
    api.loadEntityDetail.mockResolvedValue({
      ...detail,
      detail: { personName: "Original", link: [url] },
    });
    renderTicket();
    const linkText = await screen.findByRole("button", { name: "Edit external link 1" });
    await vi.waitFor(() => expect(linkText.querySelector(".external-link-favicon")).toHaveAttribute("src", favicon));
    expect(api.getExternalFavicon).toHaveBeenCalledWith(url);
    expect(linkText.firstElementChild).toBe(linkText.querySelector(".external-link-favicon"));

    fireEvent.click(linkText);
    expect(screen.getByLabelText("Link 1")).toHaveValue(url);
    expect(document.querySelector(".external-link-preview")).toBeNull();
    expect(screen.queryByText(url, { exact: true })).not.toBeInTheDocument();
    expect(api.getExternalFavicon).toHaveBeenCalledTimes(1);
  });
  it("TC-04-REACT-LINK-008 falls back to local icons when page favicon lookup fails or URLs are invalid", async () => {
    api.getExternalFavicon.mockImplementation((url) => Promise.resolve(
      url === "https://example.org/" ? "data:image/png;base64,broken" : null,
    ));
    api.loadEntityDetail.mockResolvedValue({
      ...detail,
      detail: { personName: "Original", link: ["https://example.org/", "https://other.example.org/", "javascript:alert(1)"] },
    });
    renderTicket();
    const validLinkText = await screen.findByRole("button", { name: "Edit external link 1" });
    await vi.waitFor(() => expect(validLinkText.querySelector(".external-link-favicon")).toHaveAttribute("src", "data:image/png;base64,broken"));
    fireEvent.error(validLinkText.querySelector(".external-link-favicon"));
    expect(within(validLinkText).getByRole("img", { name: "Web page icon" })).toBeInTheDocument();

    const unavailableLinkText = screen.getByRole("button", { name: "Edit external link 2" });
    await vi.waitFor(() => expect(api.getExternalFavicon).toHaveBeenCalledWith("https://other.example.org/"));
    expect(within(unavailableLinkText).getByRole("img", { name: "Web page icon" })).toBeInTheDocument();
    const invalidLinkText = screen.getByRole("button", { name: "Edit external link 3" });
    expect(api.getExternalFavicon).toHaveBeenCalledTimes(2);
    expect(invalidLinkText.querySelector(".external-link-favicon")).toBeNull();
    expect(within(invalidLinkText).getByRole("img", { name: "Web page icon" })).toBeInTheDocument();
  });
  it("TC-04-REACT-LINK-002 preserves links when saving fails and rejects unsafe URLs", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { link: [] } });
    api.saveEntityDetail.mockRejectedValue(new Error("Database is locked"));
    renderTicket();
    fireEvent.click(await screen.findByRole("button", { name: "Edit external links" }));
    fireEvent.click(screen.getByRole("button", { name: "Add link" }));
    const input = screen.getByLabelText("Link 1");
    fireEvent.change(input, { target: { value: "https://example.org" } });
    fireEvent.submit(screen.getByRole("button", { name: "Save" }).closest("form"));
    expect(await screen.findByText("Database is locked")).toBeInTheDocument();
    expect(input).toHaveValue("https://example.org");
    api.saveEntityDetail.mockClear();
    fireEvent.change(input, { target: { value: "javascript:alert(1)" } });
    fireEvent.submit(input.closest("form"));
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
    expect(screen.getByText("Each external link must be an absolute HTTP(S) URL without credentials or whitespace.")).toHaveAttribute("role", "status");
    expect(screen.queryByRole("link")).not.toBeInTheDocument();
  });
  it("TC-04-REACT-LINK-003 opens URLs through the OS opener and surfaces failures", async () => {
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { link: ["https://x.com/ada/status/1"] } });
    openUrl.mockRejectedValue(new Error("Browser unavailable"));
    renderTicket();
    const link = await screen.findByRole("link", { name: /Open link 1:/ });
    const editableLink = screen.getByRole("button", { name: "Edit external link 1" });
    expect(link).toHaveClass("external-link-open", "btn-hasm-outline");
    expect(link.closest("li")).toBe(editableLink.closest("li"));
    expect(link).toHaveAttribute("rel", "noopener noreferrer");
    fireEvent.click(link);
    expect(openUrl).toHaveBeenCalledWith("https://x.com/ada/status/1");
    expect(await screen.findByRole("alert")).toHaveTextContent("Browser unavailable");
  });
  it("TC-04-REACT-LINK-004 classifies real hosts only and validates URL schemes", () => {
    for (const value of ["javascript:alert(1)", "file:///secret", "https:example.org", "https://user:pass@example.org", "https://example.org/a b", "example.org"]) {
      expect(isExternalUrl(value)).toBe(false);
    }
    expect(isExternalUrl("http://example.org/?q=a%20b#fragment")).toBe(true);
    expect(externalLinkSite("https://x.com.evil.org")).toEqual({ name: "Web page", icon: "web" });
    expect(externalLinkSite("https://maps.app.goo.gl/example").name).toBe("Google Maps");
    expect(externalLinkSite("https://twitter.com/ada").name).toBe("X");
  });
  it("TC-04-REACT-LINK-005 keeps unsaved URL edits through Markdown refresh", async () => {
    const loaded = { ...detail, detail: { link: ["https://example.org/original"] } };
    api.loadEntityDetail.mockResolvedValue(loaded);
    api.reloadEntityMarkdown.mockResolvedValue({ ...loaded, markdownBody: "# Refreshed" });
    renderTicket();
    fireEvent.click(await screen.findByRole("button", { name: "Edit external link 1" }));
    const input = screen.getByLabelText("Link 1");
    fireEvent.change(input, { target: { value: "https://example.org/unsaved" } });
    fireEvent.click(screen.getByRole("button", { name: "Refresh Markdown" }));
    await screen.findByText("Markdown refreshed.");
    expect(input).toHaveValue("https://example.org/unsaved");
    expect(within(screen.getByRole("article", { name: "Markdown preview" })).getByRole("heading", { name: "Refreshed" })).toBeInTheDocument();
  });
  it("TC-04-REACT-LINK-006 patches route model URLs and invalidates verification on save", async () => {
    const model = { people: [{ personId: "id-1", personName: "Original", link: [] }], experiences: [], facts: [], links: [] };
    api.loadEntityDetail.mockResolvedValue({ ...detail, detail: { personId: "id-1", personName: "Original", link: [] } });
    api.saveEntityDetail.mockResolvedValue({});
    render(<MemoryRouter initialEntries={[{ pathname: "/entity-detail/PERSON/id-1", state: { path: "C:/demo", model, isVerified: true } }]}>
      <Routes><Route path="/entity-detail/:entityType/:entityId" element={<EntityDetailPage />} /><Route path="/visualizer" element={<SavedStateProbe />} /></Routes>
    </MemoryRouter>);
    fireEvent.click(await screen.findByRole("button", { name: "Edit external links" }));
    fireEvent.click(screen.getByRole("button", { name: "Add link" }));
    fireEvent.change(screen.getByLabelText("Link 1"), { target: { value: "https://example.org/source" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByText("Metadata saved. Workspace requires re-verification.");
    fireEvent.click(screen.getByRole("button", { name: "Back to Visualizer" }));
    const state = JSON.parse((await screen.findByTestId("saved-state")).textContent);
    expect(state.isVerified).toBe(false);
    expect(state.model.people[0].link).toEqual(["https://example.org/source"]);
    expect(state.model.experiences).toEqual([]);
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-001 loads and saves every entity type", async () => {
    for (const type of ["PERSON", "EXPERIENCE", "FACT", "LINK"]) {
      api.loadEntityDetail.mockResolvedValue({ ...detail, entityType: type, detail: { [`${type.toLowerCase()}Name`]: "Original" } }); api.saveEntityDetail.mockResolvedValue({}); renderTicket(type);
      fireEvent.click(await screen.findByRole("button", { name: "Edit summary" }));
      const input = screen.getByRole("textbox", { name: "Summary" }); fireEvent.change(input, { target: { value: "Updated" } }); fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await vi.waitFor(() => expect(api.saveEntityDetail).toHaveBeenCalled()); cleanup(); vi.resetAllMocks();
    }
  });
  it("TC-04-REACT-007 and TC-04-REACT-009 highlight deletion and route refresh failure", async () => {
    api.loadEntityDetail.mockResolvedValue(detail); api.checkEntityMtime.mockResolvedValue({ isModified: false, isDeleted: true }); api.reloadEntityMarkdown.mockRejectedValue(new Error("ERR_MARKDOWN_FILE_NOT_FOUND")); renderTicket(); await screen.findByRole("button", { name: "Edit summary" }); await focusWindow(); await vi.waitFor(() => expect(api.checkEntityMtime).toHaveBeenCalled()); fireEvent.click(screen.getByRole("button", { name: "Refresh Markdown" })); expect(await screen.findByTestId("location")).toHaveTextContent("/error-markdown");
  });
  it("TC-04-E2E-004 returns to the visualizer without losing model state", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    renderTicket("PERSON", { path: "C:/demo", model: { people: [{}], experiences: [], facts: [], links: [] }, isVerified: true });
    await screen.findByRole("button", { name: "Edit summary" });
    fireEvent.click(screen.getByRole("button", { name: "Back to Visualizer" }));
    expect(await screen.findByTestId("location")).toHaveTextContent("/visualizer:model");
  });
  it("TC-04-REACT-PERF-001 saves a ticket without reloading the whole package", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.saveEntityDetail.mockResolvedValue({});
    renderTicket("PERSON", { path: "C:/demo", model: { people: [{}], experiences: [], facts: [], links: [] }, isVerified: true });
    fireEvent.click(await screen.findByRole("button", { name: "Edit summary" }));
    const input = screen.getByRole("textbox", { name: "Summary" });
    fireEvent.change(input, { target: { value: "Updated" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => expect(api.saveEntityDetail).toHaveBeenCalledTimes(1));
    // A 60k-entity package must not be re-read because one ticket was saved.
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
    expect(api.loadEntityDetail).toHaveBeenCalledTimes(1);
  });
  it("TC-04-REACT-PERF-002 polls freshness on focus without reloading the package", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.checkEntityMtime.mockResolvedValue({ isModified: false, isDeleted: false, currentMtimeMs: 10 });
    await act(async () => { renderTicket(); });
    await screen.findByRole("button", { name: "Edit summary" });
    await focusWindow();
    await vi.waitFor(() => expect(api.checkEntityMtime).toHaveBeenCalledTimes(1));
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
    expect(api.reloadEntityMarkdown).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-002 initializes loading state and routes a missing entity to the model error page", async () => {
    let rejectLoad;
    api.loadEntityDetail.mockImplementation(() => new Promise((_resolve, reject) => { rejectLoad = reject; }));
    renderTicket();
    // [REQ-04-FUNC-102] loading state renders until the detail payload settles.
    expect(screen.getByText("Loading ticket...")).toBeInTheDocument();
    rejectLoad(new Error("ERR_ENTITY_NOT_FOUND: id-1"));
    expect(await screen.findByTestId("location")).toHaveTextContent("/error-model");
    expect(screen.queryByRole("article", { name: "Markdown preview" })).not.toBeInTheDocument();
  });
  it.each([
    "ERR_MARKDOWN_FILE_NOT_FOUND: C:/demo/PERSON/id-1/main.md",
    "ERR_MARKDOWN_TIMEOUT: 8000",
    "ERR_MARKDOWN_VERIFICATION_FAILED: exit code 2",
  ])("TC-04-REACT-003 routes load failure %s to the markdown error page", async (message) => {
    api.loadEntityDetail.mockRejectedValue(new Error(message));
    renderTicket();
    expect(await screen.findByTestId("location")).toHaveTextContent("/error-markdown");
    expect(screen.queryByRole("article", { name: "Markdown preview" })).not.toBeInTheDocument();
  });
  it("TC-04-REACT-004 resets saving state and keeps the draft when domain validation rejects", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.saveEntityDetail.mockRejectedValue(new Error("ERR_ENTITY_VERIFICATION_FAILED: start time must precede end time"));
    renderTicket();
    fireEvent.click(await screen.findByRole("button", { name: "Edit summary" }));
    fireEvent.change(screen.getByLabelText("Summary"), { target: { value: "Inverted" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("ERR_ENTITY_VERIFICATION_FAILED: start time must precede end time")).toHaveAttribute("role", "status");
    expect(screen.getByLabelText("Summary")).toHaveValue("Inverted");
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
  });
  it.each([
    "ERR_SAVE_TIMEOUT: 5000",
    "ERR_DATABASE_SAVE_FAILED: database is locked",
  ])("TC-04-REACT-005 reports rolled-back persistence failure %s and preserves input", async (message) => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.saveEntityDetail.mockRejectedValue(new Error(message));
    renderTicket();
    fireEvent.click(await screen.findByRole("button", { name: "Edit summary" }));
    fireEvent.change(screen.getByLabelText("Summary"), { target: { value: "Unpersisted" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText(message)).toHaveAttribute("role", "status");
    // [REQ-04-RULE-004] the unpersisted draft survives the rollback for correction.
    expect(screen.getByLabelText("Summary")).toHaveValue("Unpersisted");
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
  });
  it("TC-04-REACT-008 highlights external deletion with the danger refresh style and warning", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.checkEntityMtime.mockResolvedValue({ isModified: false, isDeleted: true, currentMtimeMs: 0 });
    renderTicket();
    await screen.findByRole("button", { name: "Edit summary" });
    await focusWindow();
    expect(await screen.findByText("Markdown file deleted on disk")).toHaveAttribute("role", "status");
    expect(screen.getByRole("button", { name: "Refresh Markdown" })).toHaveClass("refresh-danger");
    expect(api.reloadEntityMarkdown).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-010 keeps the rendered body and alert style when refresh verification fails", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.checkEntityMtime.mockResolvedValue({ isModified: true, isDeleted: false, currentMtimeMs: 50 });
    api.reloadEntityMarkdown.mockRejectedValue(new Error("Verification failed: hasm_markdown exit code 2"));
    renderTicket();
    await screen.findByRole("button", { name: "Edit summary" });
    await focusWindow();
    await vi.waitFor(() => expect(screen.getByRole("button", { name: "Refresh Markdown" })).toHaveClass("refresh-alert"));
    fireEvent.click(screen.getByRole("button", { name: "Refresh Markdown" }));
    expect(await screen.findByText("Verification failed: hasm_markdown exit code 2")).toHaveAttribute("role", "status");
    expect(within(screen.getByRole("article", { name: "Markdown preview" })).getByRole("heading", { name: "Detail" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Refresh Markdown" })).toHaveClass("refresh-alert");
    expect(screen.queryByTestId("location")).not.toBeInTheDocument();
  });
  it("TC-04-REACT-011 refreshes externally modified Markdown and resets the alert state", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.checkEntityMtime.mockResolvedValue({ isModified: true, isDeleted: false, currentMtimeMs: 50 });
    api.reloadEntityMarkdown.mockResolvedValue({ ...detail, markdownBody: "# Fresh body", loadedMtimeMs: 99 });
    renderTicket();
    await screen.findByRole("button", { name: "Edit summary" });
    await focusWindow();
    await vi.waitFor(() => expect(screen.getByRole("button", { name: "Refresh Markdown" })).toHaveClass("refresh-alert"));
    fireEvent.click(screen.getByRole("button", { name: "Refresh Markdown" }));
    expect(await screen.findByText("Markdown refreshed.")).toHaveAttribute("role", "status");
    expect(api.reloadEntityMarkdown).toHaveBeenCalledWith("C:/demo", "PERSON", "id-1");
    expect(within(screen.getByRole("article", { name: "Markdown preview" })).getByRole("heading", { name: "Fresh body" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Refresh Markdown" })).toHaveClass("btn-hasm-outline");
    expect(screen.getByRole("button", { name: "Refresh Markdown" })).not.toHaveClass("refresh-danger");
    expect(api.loadHasmModelDb).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-012 redirects a ticket mounted without workspace state to selection", async () => {
    renderTicket("PERSON", null);
    expect(await screen.findByTestId("location")).toHaveTextContent("/select");
    expect(api.loadEntityDetail).not.toHaveBeenCalled();
  });
  it("TC-04-REACT-DISPLAY-005 keeps display preferences in memory without IPC, storage writes or Markdown changes", async () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem");
    api.loadEntityDetail.mockResolvedValue(detail);
    renderTicket();
    const preview = await screen.findByRole("article", { name: "Markdown preview" });
    const originalHtml = preview.innerHTML;
    for (const size of ["small", "large", "medium"]) {
      fireEvent.change(screen.getByLabelText("Text size"), { target: { value: size } });
    }
    fireEvent.change(screen.getByLabelText("Language"), { target: { value: "ja" } });
    fireEvent.change(screen.getByLabelText("言語"), { target: { value: "en" } });
    // [REQ-04-RULE-026] chrome preferences never restyle the Markdown body itself.
    expect(preview.innerHTML).toBe(originalHtml);
    expect(api.saveEntityDetail).not.toHaveBeenCalled();
    expect(api.reloadEntityMarkdown).not.toHaveBeenCalled();
    expect(api.loadEntityDetail).toHaveBeenCalledTimes(1);
    expect(setItem).not.toHaveBeenCalled();
    setItem.mockRestore();
  });
  it("TC-04-REACT-INLINE-006 blocks editor activation while a refresh is pending", async () => {
    api.loadEntityDetail.mockResolvedValue(detail);
    api.reloadEntityMarkdown.mockImplementation(() => new Promise(() => {}));
    renderTicket();
    await screen.findByRole("button", { name: "Edit summary" });
    fireEvent.click(screen.getByRole("button", { name: "Refresh Markdown" }));
    expect(screen.getByRole("button", { name: "Edit summary" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Edit details" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Edit summary" }));
    expect(document.querySelector("form, input, textarea")).toBeNull();
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
  });
});