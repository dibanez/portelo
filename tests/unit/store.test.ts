import { beforeEach, describe, expect, it } from "vitest";
import { createFakeBackend, flush, loadStore, service, type FakeBackend } from "./fakeBackend";

let backend: FakeBackend;
let store: Awaited<ReturnType<typeof loadStore>>;

async function start(setup?: (b: FakeBackend) => void) {
  backend = createFakeBackend();
  setup?.(backend);
  store = await loadStore(backend);
  await store.init();
  await flush();
}

beforeEach(async () => {
  await start();
});

describe("init", () => {
  it("loads the state and derives the selection", () => {
    expect(store.state.ready).toBe(true);
    expect(store.selectedWorkspace.value?.name).toBe("Work");
    expect(store.workspaceServices.value.map((s) => s.id)).toEqual(["a", "b"]);
    expect(store.activeServiceId.value).toBe("a");
    expect(store.activeService.value?.id).toBe("a");
    expect(store.servicesOf("w2").map((s) => s.id)).toEqual(["c"]);
  });

  it("shows a notice when the config was replaced", async () => {
    await start((b) => (b.loadWarning = "corrupt|/tmp/backup"));
    expect(store.state.notice).toMatchObject({ kind: "info" });
    expect(store.state.notice?.text).toContain("/tmp/backup");
  });

  it("reports a failing get_state and still becomes ready", async () => {
    await start((b) => (b.failures.get_state = { code: "storage_error", message: "disk" }));
    expect(store.state.ready).toBe(true);
    expect(store.state.notice?.kind).toBe("error");
  });

  it("downloads missing icons only for services without a bundled logo", async () => {
    await start((b) => {
      b.config.services = [
        service("tg", "w1", { catalogId: "telegram" }),
        service("sl", "w1", { catalogId: "slack" }),
        service("own", "w1"),
      ];
      b.icons.own = "data:image/png;base64,AA";
    });
    const fetched = backend.callsTo("fetch_service_icon").map((a) => a?.id);
    expect(fetched).toEqual(["sl"]);
    // Slack's app URL hides its icon behind a login: the catalog points elsewhere.
    expect(backend.callsTo("fetch_service_icon")[0]?.page).toBe("https://slack.com/");
    expect(store.state.icons.own).toBe("data:image/png;base64,AA");
  });

  it("applies backend events", () => {
    backend.emit("service-status", { serviceId: "a", status: { state: "loading" } });
    expect(store.state.views.a).toEqual({ state: "loading" });
    backend.emit("service-status", { serviceId: "a", status: null });
    expect(store.state.views.a).toBeUndefined();
    backend.emit("service-title", { serviceId: "a", title: "(3) Inbox" });
    expect(store.state.titles.a).toBe("(3) Inbox");
    backend.emit("service-icon", { serviceId: "a", icon: "data:," });
    expect(store.state.icons.a).toBe("data:,");
  });
});

describe("content bounds and overlays", () => {
  it("only sends bounds after the first measurement", async () => {
    await store.setBounds({ x: 0, y: 0, width: 10, height: 10 });
    expect(backend.callsTo("set_content_bounds")).toHaveLength(0);
    await store.setBounds({ x: 0, y: 0, width: 20, height: 10 });
    expect(backend.callsTo("set_content_bounds")).toEqual([{ bounds: { x: 0, y: 0, width: 20, height: 10 } }]);
  });

  it("opens the initial service with the measured bounds", async () => {
    await store.setBounds({ x: 5, y: 6, width: 7, height: 8 });
    await store.openInitialService();
    expect(backend.callsTo("show_service").at(-1)).toEqual({ id: "a", bounds: { x: 5, y: 6, width: 7, height: 8 } });
  });

  it("counts nested overlays and only toggles the webview at the edges", async () => {
    await store.pushOverlay();
    await store.pushOverlay();
    await store.popOverlay();
    expect(backend.callsTo("set_overlay_open")).toEqual([{ open: true }]);
    await store.popOverlay();
    await store.popOverlay();
    expect(store.state.overlays).toBe(0);
    expect(backend.callsTo("set_overlay_open")).toEqual([{ open: true }, { open: false }]);
  });
});

describe("workspaces", () => {
  it("selects a workspace and shows its remembered service", async () => {
    backend.config.selectedServiceByWorkspace.w2 = "c";
    await store.selectWorkspace("w2");
    expect(store.selectedWorkspaceId.value).toBe("w2");
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("c");
  });

  it("turns a failed selection into a notice", async () => {
    backend.failures.select_workspace = { code: "workspace_not_found", message: "" };
    await store.selectWorkspace("zzz");
    expect(store.state.notice?.text).toContain("ya no existe");
    expect(store.selectedWorkspaceId.value).toBe("w1");
  });

  it("creates a workspace, selects it and returns its id", async () => {
    const id = await store.createWorkspace("Side");
    expect(id).toBe(store.selectedWorkspaceId.value);
    expect(store.selectedWorkspace.value?.name).toBe("Side");
    expect(backend.callsTo("show_service").at(-1)?.id).toBeNull();
  });

  it("propagates creation errors to the dialog", async () => {
    backend.failures.create_workspace = { code: "name_empty", message: "" };
    await expect(store.createWorkspace("")).rejects.toMatchObject({ code: "name_empty" });
  });

  it("renames a workspace", async () => {
    await store.renameWorkspace("w1", "Office");
    expect(store.selectedWorkspace.value?.name).toBe("Office");
  });

  it("stores and removes logos as base64", async () => {
    const file = new File([new Uint8Array([137, 80, 78, 71])], "logo.png", { type: "image/png" });
    await store.setWorkspaceLogo("w1", file);
    expect(backend.callsTo("set_workspace_logo")).toEqual([{ id: "w1", data: "iVBORw==" }]);
    expect(store.state.workspaceLogos.w1).toBe("data:image/png;base64,iVBORw==");
    await store.removeWorkspaceLogo("w1");
    expect(store.state.workspaceLogos.w1).toBeUndefined();
  });

  it("deletes a workspace, moving or dropping its services and its logo", async () => {
    store.state.workspaceLogos.w1 = "data:,";
    await store.deleteWorkspace("w1", "w2");
    expect(store.workspaces.value.map((w) => w.id)).toEqual(["w2"]);
    expect(store.servicesOf("w2").map((s) => s.id).sort()).toEqual(["a", "b", "c"]);
    expect(store.state.workspaceLogos.w1).toBeUndefined();
  });
});

describe("services", () => {
  it("adds a service, shows it and fetches its icon", async () => {
    await store.addService({ name: "Panel", url: "http://panel.lan", workspaceId: "w1" });
    await flush();
    const added = store.workspaceServices.value.at(-1);
    expect(added?.name).toBe("Panel");
    expect(store.activeServiceId.value).toBe(added?.id);
    expect(backend.callsTo("fetch_service_icon").map((a) => a?.id)).toContain(added?.id);
  });

  it("refetches the icon only when the URL changes", async () => {
    backend.calls.length = 0;
    await store.updateService("a", { name: "Renamed", url: "https://a.example.com/", workspaceId: "w1" });
    await flush();
    expect(backend.callsTo("fetch_service_icon").map((a) => a?.id)).not.toContain("a");
    await store.updateService("a", { name: "Renamed", url: "https://new.example.com/", workspaceId: "w1" });
    await flush();
    expect(backend.callsTo("fetch_service_icon").map((a) => a?.id)).toContain("a");
  });

  it("hides a service moved to another workspace", async () => {
    await store.updateService("a", { name: "A", url: "https://a.example.com/", workspaceId: "w2" });
    expect(store.workspaceServices.value.map((s) => s.id)).toEqual(["b"]);
    expect(store.activeServiceId.value).toBeNull();
    expect(backend.callsTo("show_service").at(-1)?.id).toBeNull();
  });

  it("moves services up and down within bounds", async () => {
    await store.moveService("b", -1);
    expect(store.workspaceServices.value.map((s) => s.id)).toEqual(["b", "a"]);
    await store.moveService("b", -1);
    await store.moveService("zzz", 1);
    expect(backend.callsTo("reorder_services")).toHaveLength(1);
  });

  it("reports reorder failures as a notice", async () => {
    backend.failures.reorder_services = { code: "invalid_order", message: "" };
    await store.reorder(["b", "a"]);
    expect(store.state.notice?.text).toContain("orden");
    expect(store.workspaceServices.value.map((s) => s.id)).toEqual(["a", "b"]);
  });

  it("deletes a service and forgets its title and icon", async () => {
    store.state.titles.a = "(1) A";
    store.state.icons.a = "data:,";
    await store.deleteService("a");
    expect(store.state.titles.a).toBeUndefined();
    expect(store.state.icons.a).toBeUndefined();
    expect(backend.callsTo("show_service").at(-1)?.id).toBeNull();
  });

  it("marks a service as opening while its webview is created", async () => {
    let finish: () => void = () => {};
    backend.invoke.mockImplementationOnce(
      () => new Promise((resolve) => (finish = () => resolve(structuredClone(backend.config)))),
    );
    const pending = store.selectService("b");
    expect(store.state.opening).toBe("b");
    finish();
    await pending;
    expect(store.state.opening).toBeNull();
  });

  it("does not mark an already loaded service as opening", async () => {
    store.state.views.b = { state: "loaded" };
    const pending = store.selectService("b");
    expect(store.state.opening).toBeNull();
    await pending;
  });

  it("runs view actions and reports their failures", async () => {
    await store.reload("a");
    await store.retry("a");
    await store.unload("a");
    await store.openInBrowser("a");
    expect(backend.callsTo("reload_service")).toEqual([{ id: "a" }]);
    expect(backend.callsTo("retry_service")[0]?.id).toBe("a");
    expect(backend.callsTo("unload_service")).toEqual([{ id: "a" }]);
    expect(backend.callsTo("open_service_in_browser")).toEqual([{ id: "a" }]);
    backend.failures.open_service_in_browser = { code: "open_external_failed", message: "" };
    await store.openInBrowser("a");
    expect(store.state.notice?.text).toContain("navegador");
    store.dismissNotice();
    expect(store.state.notice).toBeNull();
  });
});
