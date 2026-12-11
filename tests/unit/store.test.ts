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

describe("unread counts", () => {
  it("adds up the counts in page titles and reports the total", async () => {
    backend.emit("service-title", { serviceId: "a", title: "(3) Chat" });
    backend.emit("service-title", { serviceId: "c", title: "Inbox (2) - me" });
    backend.emit("service-title", { serviceId: "b", title: "Dashboard" });
    await flush();
    expect(store.unreadOf("a")).toBe(3);
    expect(store.unreadOf("b")).toBe(0);
    expect(store.unreadOfWorkspace("w1")).toBe(3);
    expect(store.unreadOfWorkspace("w2")).toBe(2);
    expect(store.totalUnread.value).toBe(5);
    expect(backend.callsTo("set_unread_count").at(-1)).toEqual({ count: 5 });
  });
});

describe("shortcuts", () => {
  it("selects workspaces by position", async () => {
    await store.runShortcut("workspace:2");
    expect(store.selectedWorkspaceId.value).toBe("w2");
    // No ninth workspace: nothing happens.
    await store.runShortcut("workspace:9");
    expect(store.selectedWorkspaceId.value).toBe("w2");
  });

  it("cycles the services of the workspace, wrapping around", async () => {
    await store.runShortcut("next-service");
    expect(store.activeServiceId.value).toBe("b");
    await store.runShortcut("next-service");
    expect(store.activeServiceId.value).toBe("a");
    await store.runShortcut("previous-service");
    expect(store.activeServiceId.value).toBe("b");
  });

  it("reloads and zooms the active service", async () => {
    backend.views.a = { state: "loaded" };
    store.state.views.a = { state: "loaded" };
    await store.runShortcut("reload");
    expect(backend.callsTo("reload_service")).toEqual([{ id: "a" }]);
    await store.runShortcut("zoom-in");
    expect(backend.callsTo("zoom_service")).toEqual([{ id: "a", step: "in" }]);
    expect(store.activeService.value?.zoom).toBe(1.1);
    await store.runShortcut("zoom-reset");
    expect(store.activeService.value?.zoom).toBeUndefined();
  });

  it("does nothing while a dialog is open", async () => {
    await store.pushOverlay();
    await store.runShortcut("workspace:2");
    await store.runShortcut("next-service");
    expect(store.selectedWorkspaceId.value).toBe("w1");
    expect(store.activeServiceId.value).toBe("a");
  });

  it("runs shortcuts forwarded from service webviews", async () => {
    backend.emit("shortcut", { action: "workspace:2" });
    await flush();
    expect(store.selectedWorkspaceId.value).toBe("w2");
  });

  it("selects the workspace chosen in the tray menu", async () => {
    backend.emit("tray-select-workspace", { id: "w2" });
    await flush();
    expect(store.selectedWorkspaceId.value).toBe("w2");
  });
});

describe("find in page", () => {
  beforeEach(() => {
    store.state.views.a = { state: "loaded" };
  });

  it("only opens for a loaded service", async () => {
    store.state.views.a = { state: "loading" };
    await store.runShortcut("find");
    expect(store.state.find.open).toBe(false);
    store.state.views.a = { state: "loaded" };
    await store.runShortcut("find");
    expect(store.state.find.open).toBe(true);
    expect(store.state.find.focusRequest).toBe(1);
  });

  it("searches, shows the match count and closes", async () => {
    store.openFind();
    await store.find("hola");
    await store.find("hola", true, true);
    expect(backend.callsTo("find_in_service")).toEqual([
      { id: "a", query: "hola", backwards: false, again: false },
      { id: "a", query: "hola", backwards: true, again: true },
    ]);
    backend.emit("find-result", { serviceId: "a", matches: 4 });
    expect(store.state.find.matches).toBe(4);
    // Results of another service are ignored.
    backend.emit("find-result", { serviceId: "b", matches: 9 });
    expect(store.state.find.matches).toBe(4);
    await store.closeFind();
    expect(store.state.find).toMatchObject({ open: false, query: "", matches: null });
    expect(backend.callsTo("stop_find")).toEqual([{ id: "a" }]);
  });

  it("closes when another service is selected", async () => {
    store.openFind();
    await store.selectService("b");
    await flush();
    expect(store.state.find.open).toBe(false);
  });
});

describe("downloads", () => {
  const pdf = { id: 1, serviceId: "a", fileName: "a.pdf", state: "inProgress", risky: false } as const;

  it("loads, updates and dismisses downloads", async () => {
    await start((b) => (b.downloads = [{ ...pdf, id: 7, state: "completed" }]));
    expect(store.visibleDownloads.value.map((d) => d.id)).toEqual([7]);
    backend.emit("download", pdf);
    backend.emit("download", { ...pdf, id: 8, fileName: "b.zip" });
    expect(store.visibleDownloads.value.map((d) => d.id)).toEqual([8, 1, 7]);
    backend.emit("download", { ...pdf, state: "completed" });
    expect(store.state.downloads.find((d) => d.id === 1)?.state).toBe("completed");
    store.dismissDownload(8);
    expect(store.visibleDownloads.value.map((d) => d.id)).toEqual([1, 7]);
  });

  it("opens files and folders through the backend", async () => {
    await store.openDownload(3);
    await store.showDownloadInFolder(3);
    expect(backend.callsTo("open_download")).toEqual([{ id: 3 }]);
    expect(backend.callsTo("show_download_in_folder")).toEqual([{ id: 3 }]);
    backend.failures.open_download = { code: "download_unsafe", message: "" };
    await store.openDownload(3);
    expect(store.state.notice?.text).toContain("desde su carpeta");
  });

  it("clears finished downloads", async () => {
    backend.downloads = [{ ...pdf }, { ...pdf, id: 2, state: "failed" }];
    store.state.downloads = structuredClone(backend.downloads);
    store.dismissDownload(1);
    await store.clearDownloads();
    expect(store.state.downloads.map((d) => d.id)).toEqual([1]);
    expect(store.state.dismissedDownloads).toEqual([]);
  });
});

describe("notifications", () => {
  it("mutes a service and turns do not disturb on", async () => {
    await store.setMuted("a", true);
    expect(backend.callsTo("set_service_muted")).toEqual([{ id: "a", muted: true }]);
    expect(store.activeService.value?.muted).toBe(true);
    await store.setDoNotDisturb(true);
    expect(store.state.config?.doNotDisturb).toBe(true);
    backend.emit("do-not-disturb-changed", { enabled: false });
    expect(store.state.config?.doNotDisturb).toBe(false);
  });

  it("opens the service of a clicked notification, in any workspace", async () => {
    backend.emit("notification-clicked", { serviceId: "c" });
    await flush();
    expect(store.selectedWorkspaceId.value).toBe("w2");
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("c");
    // A deleted service is ignored.
    const calls = backend.callsTo("show_service").length;
    backend.emit("notification-clicked", { serviceId: "gone" });
    await flush();
    expect(backend.callsTo("show_service")).toHaveLength(calls);
  });
});

describe("microphone and camera", () => {
  const prompt = { id: 1, serviceId: "a", kind: "microphone", origin: "a.example.com" } as const;

  it("loads waiting requests and answers them", async () => {
    await start((b) => (b.permissionPrompts = [{ ...prompt }, { ...prompt, id: 2 }, { ...prompt, id: 3, serviceId: "c" }]));
    expect(store.state.permissionPrompts.map((p) => p.id)).toEqual([1, 2, 3]);
    await store.answerPermission(1, true, true);
    // Remembering also answers the other requests of the same service.
    expect(store.state.permissionPrompts.map((p) => p.id)).toEqual([3]);
    expect(store.servicesOf("w1")[0]?.mediaPermission).toBe("allow");
  });

  it("drops a request that is no longer waiting", async () => {
    store.state.permissionPrompts = [{ ...prompt, id: 9 }];
    await store.answerPermission(9, false, false);
    expect(store.state.permissionPrompts).toEqual([]);
    expect(store.state.notice?.text).toContain("ya no está pendiente");
  });

  it("follows requests opened and closed by the backend", () => {
    backend.emit("permission-request", prompt);
    backend.emit("permission-request", prompt);
    expect(store.state.permissionPrompts).toHaveLength(1);
    backend.emit("permission-request-done", { id: 1 });
    expect(store.state.permissionPrompts).toEqual([]);
  });

  it("stores the permission from the service settings", async () => {
    await store.setMediaPermission("a", "deny");
    expect(backend.callsTo("set_media_permission")).toEqual([{ id: "a", permission: "deny" }]);
    expect(store.activeService.value?.mediaPermission).toBe("deny");
  });
});

describe("history", () => {
  it("goes back and forward in loaded services only", async () => {
    await store.runShortcut("back");
    expect(backend.callsTo("go_back")).toEqual([]);
    store.state.views.a = { state: "loaded" };
    await store.runShortcut("back");
    await store.runShortcut("forward");
    expect(backend.callsTo("go_back")).toEqual([{ id: "a" }]);
    expect(backend.callsTo("go_forward")).toEqual([{ id: "a" }]);
  });

  it("tracks the history state and forgets it on unload", () => {
    backend.emit("service-navigation", { serviceId: "a", canGoBack: true, canGoForward: false });
    expect(store.state.navigation.a).toEqual({ canGoBack: true, canGoForward: false });
    backend.emit("service-status", { serviceId: "a", status: null });
    expect(store.state.navigation.a).toBeUndefined();
  });
});

describe("custom icons", () => {
  it("stores, removes and forgets the icon chosen for a service", async () => {
    const file = new File([new Uint8Array([0x89, 0x50])], "icon.png", { type: "image/png" });
    await store.setServiceIcon("a", file);
    expect(store.state.customIcons.a).toMatch(/^data:image\/png;base64,/);
    await store.removeServiceIcon("a");
    expect(store.state.customIcons.a).toBeUndefined();

    await store.setServiceIcon("b", file);
    await store.deleteService("b");
    expect(store.state.customIcons.b).toBeUndefined();
    await store.setServiceIcon("c", file);
    await store.deleteWorkspace("w2", null);
    expect(store.state.customIcons.c).toBeUndefined();
  });

  it("loads the chosen icons at startup", async () => {
    await start((b) => (b.customIcons = { a: "data:image/png;base64,AA" }));
    expect(store.state.customIcons).toEqual({ a: "data:image/png;base64,AA" });
  });
});

describe("settings", () => {
  it("stores the theme and the idle time, and applies the theme", async () => {
    await store.updateSettings({ theme: "dark", unloadAfterMinutes: 30, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
    expect(backend.callsTo("update_settings")).toEqual([{ theme: "dark", unloadAfterMinutes: 30, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 }]);
    expect(store.state.config?.theme).toBe("dark");
    await flush();
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    await store.updateSettings({ theme: "light", unloadAfterMinutes: null, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
    await flush();
    expect(store.state.config?.unloadAfterMinutes).toBeUndefined();
    expect(document.documentElement.classList.contains("dark")).toBe(false);
  });

  it("rejects, so the form can show why", async () => {
    backend.failures.update_settings = { code: "invalid_idle_time", message: "" };
    await expect(store.updateSettings({ theme: "system", unloadAfterMinutes: 1, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 })).rejects.toMatchObject({ code: "invalid_idle_time" });
  });

  it("keeps a service loaded and unloads hidden ones on demand", async () => {
    await store.setKeepLoaded("a", true);
    expect(store.activeService.value?.keepLoaded).toBe(true);
    await store.setKeepLoaded("a", false);
    expect(store.activeService.value?.keepLoaded).toBeUndefined();
    backend.idleUnloaded = 2;
    expect(await store.unloadIdleNow()).toBe(2);
  });
});

describe("quick switch, sound, disabled services and routed links", () => {
  it("opens the quick switcher from its shortcut", async () => {
    await store.runShortcut("quick-switch");
    expect(store.state.quickSwitch).toBe(true);
    store.closeQuickSwitch();
    expect(store.state.quickSwitch).toBe(false);
  });

  it("mutes the sound of a service", async () => {
    await store.setAudioMuted("a", true);
    expect(backend.callsTo("set_service_audio_muted")).toEqual([{ id: "a", muted: true }]);
    expect(store.activeService.value?.audioMuted).toBe(true);
  });

  it("disables a service, drops its unread count and skips it when cycling", async () => {
    store.state.titles.b = "(4) Chat";
    expect(store.unreadOf("b")).toBe(4);
    await store.setDisabled("b", true);
    expect(store.unreadOf("b")).toBe(0);
    expect(store.state.titles.b).toBeUndefined();
    await store.cycleService(1);
    expect(backend.callsTo("show_service").at(-1)?.id ?? "a").toBe("a");

    await store.selectService("b");
    await store.setDisabled("b", false);
    // Enabling the service on screen opens it.
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("b");
  });

  it("opens a routed link in its service, in any workspace", async () => {
    backend.emit("open-in-service", { serviceId: "c", url: "https://c.example.com/page" });
    await flush();
    expect(store.selectedWorkspaceId.value).toBe("w2");
    expect(backend.callsTo("navigate_service")).toEqual([{ id: "c", url: "https://c.example.com/page" }]);
  });

  it("ignores links routed to a disabled or unknown service", async () => {
    await store.setDisabled("c", true);
    backend.emit("open-in-service", { serviceId: "c", url: "https://c.example.com/" });
    backend.emit("open-in-service", { serviceId: "zz", url: "https://z.example.com/" });
    await flush();
    expect(backend.callsTo("navigate_service")).toEqual([]);
  });

  it("switches the interface language and falls back to the system one", async () => {
    const { t } = await import("../../src/lib/i18n");
    await store.updateSettings({ theme: "system", unloadAfterMinutes: null, routeLinks: true, language: "en", launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
    await flush();
    expect(document.documentElement.lang).toBe("en");
    expect(t("Cancelar")).toBe("Cancel");
    await store.updateSettings({ theme: "system", unloadAfterMinutes: null, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
    await flush();
    expect(document.documentElement.lang).toBe("es");
    expect(t("Cancelar")).toBe("Cancelar");
  });

  it("stores whether links are routed", async () => {
    await store.updateSettings({ theme: "system", unloadAfterMinutes: null, routeLinks: false, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
    expect(store.state.config?.routeLinks).toBe(false);
  });
});
