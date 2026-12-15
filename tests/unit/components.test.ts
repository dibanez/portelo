import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createFakeBackend, flush, loadStore, service, type FakeBackend } from "./fakeBackend";

let backend: FakeBackend;
let store: Awaited<ReturnType<typeof loadStore>>;
const mounted: VueWrapper[] = [];

/** Fresh backend and store; components must be imported afterwards to share it. */
async function start(setup?: (b: FakeBackend) => void) {
  backend = createFakeBackend();
  setup?.(backend);
  store = await loadStore(backend);
  await store.init();
  await flush();
  backend.calls.length = 0;
}

async function component(name: string) {
  return (await import(`../../src/components/${name}.vue`)).default;
}

function track<T extends VueWrapper>(wrapper: T): T {
  mounted.push(wrapper);
  return wrapper;
}

beforeEach(async () => {
  localStorage.clear();
  await start();
});

afterEach(() => {
  for (const wrapper of mounted.splice(0)) wrapper.unmount();
});

const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

describe("WorkspaceTile", () => {
  it("shows initials or the logo", async () => {
    const WorkspaceTile = await component("WorkspaceTile");
    expect(mount(WorkspaceTile, { props: { name: "Side projects" } }).text()).toBe("SP");
    expect(mount(WorkspaceTile, { props: { name: "work" } }).text()).toBe("WO");
    const withLogo = mount(WorkspaceTile, { props: { name: "Work", logo: "data:image/png;base64,AA" } });
    expect(withLogo.find("img").attributes("src")).toBe("data:image/png;base64,AA");
    expect(withLogo.text()).toBe("");
  });
});

describe("ServiceAvatar", () => {
  it("prefers the bundled logo, then a downloaded icon, then initials", async () => {
    const ServiceAvatar = await component("ServiceAvatar");
    const bundled = mount(ServiceAvatar, { props: { id: "x", name: "Telegram", catalogId: "telegram" } });
    expect(bundled.find("svg").attributes("aria-label")).toBe("Telegram");

    store.state.icons.own = "data:image/png;base64,AA";
    const downloaded = mount(ServiceAvatar, { props: { id: "own", name: "Panel" } });
    expect(downloaded.find("img").attributes("src")).toBe("data:image/png;base64,AA");

    const initials = mount(ServiceAvatar, { props: { id: "zz", name: "Outlook (Microsoft 365)" } });
    expect(initials.text()).toBe("OM");
  });

  it("puts the icon chosen by the user before any other", async () => {
    const ServiceAvatar = await component("ServiceAvatar");
    store.state.customIcons.x = "data:image/png;base64,CU";
    const chosen = mount(ServiceAvatar, { props: { id: "x", name: "Telegram", catalogId: "telegram" } });
    expect(chosen.find("img").attributes("src")).toBe("data:image/png;base64,CU");
    expect(chosen.find("svg").exists()).toBe(false);
    // A preview can replace it, or hide it to show what is underneath.
    const preview = mount(ServiceAvatar, { props: { id: "x", name: "T", catalogId: "telegram", custom: "data:image/png;base64,PV" } });
    expect(preview.find("img").attributes("src")).toBe("data:image/png;base64,PV");
    const hidden = mount(ServiceAvatar, { props: { id: "x", name: "Telegram", catalogId: "telegram", custom: null } });
    expect(hidden.find("svg").exists()).toBe(true);
  });

  it("reuses the icon of another account of the same brand", async () => {
    await start((b) => {
      b.config.services.push(service("slack1", "w1", { catalogId: "slack" }));
      b.icons.slack1 = "data:image/png;base64,SL";
    });
    const ServiceAvatar = await component("ServiceAvatar");
    const second = mount(ServiceAvatar, { props: { id: "slack2", name: "Slack 2", catalogId: "slack" } });
    expect(second.find("img").attributes("src")).toBe("data:image/png;base64,SL");
  });
});

describe("ModalDialog", () => {
  it("hides the webviews while open and closes with Escape", async () => {
    const ModalDialog = await component("ModalDialog");
    const dialog = mount(ModalDialog, { props: { title: "Hola" }, slots: { default: "<input />" }, attachTo: document.body });
    await flushPromises();
    expect(store.state.overlays).toBe(1);
    expect(dialog.text()).toContain("Hola");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(dialog.emitted("close")).toHaveLength(1);
    await dialog.find('[aria-label="Cerrar"]').trigger("click");
    expect(dialog.emitted("close")).toHaveLength(2);
    dialog.unmount();
    await flushPromises();
    expect(store.state.overlays).toBe(0);
    expect(backend.callsTo("set_overlay_open")).toEqual([{ open: true }, { open: false }]);
  });
});

describe("WorkspaceDialog", () => {
  async function open(workspace: unknown = null) {
    const WorkspaceDialog = await component("WorkspaceDialog");
    return track(mount(WorkspaceDialog, { props: { workspace }, attachTo: document.body }));
  }

  async function chooseFile(dialog: VueWrapper, file: File) {
    const input = dialog.find('input[type="file"]');
    Object.defineProperty(input.element, "files", { value: [file], configurable: true });
    await input.trigger("change");
    await flush();
  }

  it("creates a workspace with a logo", async () => {
    const dialog = await open();
    await dialog.find("input:not([type])").setValue("Side");
    await chooseFile(dialog, new File([PNG], "logo.png", { type: "image/png" }));
    expect(dialog.find("img").attributes("src")).toMatch(/^data:image\/png;base64,/);
    await dialog.find("form").trigger("submit");
    await flush();
    const id = store.selectedWorkspaceId.value as string;
    expect(store.selectedWorkspace.value?.name).toBe("Side");
    expect(backend.callsTo("set_workspace_logo")).toEqual([{ id, data: "iVBORw0KGgo=" }]);
    expect(dialog.emitted("close")).toHaveLength(1);
  });

  it("rejects files larger than 512 KB before uploading", async () => {
    const dialog = await open();
    await chooseFile(dialog, new File([new Uint8Array(512 * 1024 + 1)], "big.png", { type: "image/png" }));
    expect(dialog.find('[role="alert"]').text()).toContain("512 KB");
    expect(dialog.find("img").exists()).toBe(false);
  });

  it("accepts a dropped image", async () => {
    const dialog = await open();
    const zone = dialog.find(".border-dashed");
    await zone.trigger("dragover");
    expect(zone.classes()).toContain("border-sea");
    await zone.trigger("drop", { dataTransfer: { files: [new File([PNG], "l.png", { type: "image/png" })] } });
    await flush();
    expect(dialog.find("img").exists()).toBe(true);
  });

  it("renames and removes the logo of an existing workspace", async () => {
    store.state.workspaceLogos.w1 = "data:image/png;base64,OLD";
    backend.workspaceLogos.w1 = "data:image/png;base64,OLD";
    const dialog = await open({ id: "w1", name: "Work" });
    expect(dialog.find("img").attributes("src")).toBe("data:image/png;base64,OLD");
    await dialog.find("input:not([type])").setValue("Office");
    await dialog.findAll("button").find((b) => b.text() === "Quitar")?.trigger("click");
    expect(dialog.find("img").exists()).toBe(false);
    await dialog.find("form").trigger("submit");
    await flush();
    expect(store.selectedWorkspace.value?.name).toBe("Office");
    expect(backend.callsTo("remove_workspace_logo")).toEqual([{ id: "w1" }]);
  });

  it("does not create the workspace twice when the logo upload fails", async () => {
    backend.failures.set_workspace_logo = { code: "logo_unsupported", message: "" };
    const dialog = await open();
    await dialog.find("input:not([type])").setValue("Side");
    await chooseFile(dialog, new File([PNG], "logo.png", { type: "image/png" }));
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[role="alert"]').text()).toContain("PNG");
    expect(dialog.find('button[type="submit"]').text()).toBe("Guardar");
    delete backend.failures.set_workspace_logo;
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("create_workspace")).toHaveLength(1);
    expect(backend.callsTo("set_workspace_logo")).toHaveLength(2);
    expect(dialog.emitted("close")).toHaveLength(1);
  });

  it("shows backend validation errors", async () => {
    backend.failures.create_workspace = { code: "name_empty", message: "" };
    const dialog = await open();
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[role="alert"]').text()).toBe("Ponle un nombre.");
    expect(dialog.emitted("close")).toBeUndefined();
  });

  it("offers deletion only when another workspace remains", async () => {
    const dialog = await open({ id: "w1", name: "Work" });
    const remove = dialog.findAll("button").find((b) => b.text().startsWith("Eliminar espacio"));
    await remove?.trigger("click");
    expect(dialog.emitted("remove")?.[0]).toEqual([{ id: "w1", name: "Work" }]);

    await start((b) => (b.config.workspaces = [{ id: "w1", name: "Work" }]));
    const last = await open({ id: "w1", name: "Work" });
    const disabled = last.findAll("button").find((b) => b.text().startsWith("Eliminar espacio"));
    expect(disabled?.attributes("disabled")).toBeDefined();
  });
});

describe("ServiceDialog", () => {
  async function open(serviceProp: unknown = null) {
    const ServiceDialog = await component("ServiceDialog");
    return track(mount(ServiceDialog, { props: { service: serviceProp }, attachTo: document.body }));
  }
  // Catalog tiles: an avatar (logo or initials) followed by the name.
  const tile = (dialog: VueWrapper, name: string) =>
    dialog.findAll("button").find((b) => b.find("span.truncate").exists() && b.find("span.truncate").text() === name);

  it("adds a catalog service without typing a URL", async () => {
    const dialog = await open();
    await tile(dialog, "Telegram")?.trigger("click");
    await flush();
    expect(dialog.text()).toContain("https://web.telegram.org/k/");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("add_service")[0]).toEqual({
      input: { name: "Telegram", url: "https://web.telegram.org/k/", workspaceId: "w1", catalogId: "telegram" },
    });
    expect(dialog.emitted("close")).toHaveLength(1);
  });

  it("adds a service to the workspace it was asked from", async () => {
    const ServiceDialog = await component("ServiceDialog");
    const dialog = track(mount(ServiceDialog, { props: { service: null, workspaceId: "w2" }, attachTo: document.body }));
    await tile(dialog, "Telegram")?.trigger("click");
    await flush();
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("add_service")[0]?.input).toMatchObject({ workspaceId: "w2" });
  });

  it("suggests a numbered name for a second account", async () => {
    await start((b) => b.config.services.push(service("s1", "w1", { name: "Slack", catalogId: "slack" })));
    const dialog = await open();
    await tile(dialog, "Slack")?.trigger("click");
    await flush();
    expect((dialog.find('[data-field="name"]').element as HTMLInputElement).value).toBe("Slack 2");
  });

  it("filters the catalog and picks the first match with Enter", async () => {
    const dialog = await open();
    const search = dialog.find('input[type="search"]');
    await search.setValue("grafa");
    expect(tile(dialog, "Grafana")).toBeDefined();
    expect(tile(dialog, "Telegram")).toBeUndefined();
    await search.setValue("zzzz");
    expect(dialog.text()).toContain("«zzzz» no está en la lista");
    await search.setValue("grafana");
    await search.trigger("keydown", { key: "Enter" });
    await flush();
    expect(dialog.find('[data-field="url"]').attributes("placeholder")).toBe("http://grafana.lan:3000");
  });

  it("builds Atlassian addresses from the site name", async () => {
    const dialog = await open();
    await tile(dialog, "Jira")?.trigger("click");
    await flush();
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[role="alert"]').text()).toContain("nombre del sitio");
    expect(backend.callsTo("add_service")).toHaveLength(0);
    await dialog.find('[data-field="site"]').setValue("acme");
    expect(dialog.text()).toContain("Se abrirá https://acme.atlassian.net/jira/");
    await dialog.find("form").trigger("submit");
    await flush();
    expect((backend.callsTo("add_service")[0]?.input as { url: string }).url).toBe("https://acme.atlassian.net/jira/");
  });

  it("adds any other service by URL and shows how it will be stored", async () => {
    const dialog = await open();
    await dialog.findAll("button").find((b) => b.text().startsWith("Otro servicio"))?.trigger("click");
    await flush();
    await dialog.find('[data-field="name"]').setValue("Panel");
    const url = dialog.find('[data-field="url"]');
    await url.setValue("panel.example.com");
    await url.trigger("blur");
    await flush();
    expect(dialog.text()).toContain("Se guardará como https://panel.example.com");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("add_service")[0]?.input).toMatchObject({ name: "Panel", catalogId: null });
  });

  it("routes backend errors to the matching field", async () => {
    const dialog = await open();
    await dialog.findAll("button").find((b) => b.text().startsWith("Otro servicio"))?.trigger("click");
    await flush();
    backend.failures.add_service = { code: "url_blocked_port", message: "" };
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[data-field="url"]').element.parentElement?.textContent).toContain("puerto");
    backend.failures.add_service = { code: "name_too_long", message: "" };
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[data-field="name"]').element.parentElement?.textContent).toContain("60 caracteres");
    backend.failures.add_service = { code: "storage_error", message: "" };
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.text()).toContain("No se pudo guardar la configuración");
  });

  it("edits a service and warns when it moves to another workspace", async () => {
    const dialog = await open(store.servicesOf("w1")[0]);
    expect(dialog.text()).toContain("Editar servicio");
    await dialog.find("select").setValue("w2");
    expect(dialog.text()).toContain("conserva su sesión");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_service")[0]).toMatchObject({ id: "a", input: { workspaceId: "w2" } });
    // The microphone and camera setting is only sent when it changes.
    expect(backend.callsTo("set_media_permission")).toEqual([]);
  });

  it("sets the proxy and user agent before anything else", async () => {
    const dialog = await open(store.servicesOf("w1")[0]);
    await dialog.find('[data-field="proxy"]').setValue("socks5://127.0.0.1:1080");
    await dialog.findAll("button").find((b) => b.text() === "Usar uno de Chrome")?.trigger("click");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_service_network")).toEqual([
      { id: "a", proxy: "socks5://127.0.0.1:1080", userAgent: expect.stringContaining("Chrome/") },
    ]);
    expect(backend.calls.findIndex((c) => c.command === "set_service_network")).toBeLessThan(
      backend.calls.findIndex((c) => c.command === "update_service"),
    );
    expect(store.servicesOf("w1")[0]?.proxy).toBe("socks5://127.0.0.1:1080");
    expect(dialog.emitted("close")).toHaveLength(1);
  });

  it("saves custom CSS and JavaScript only when they change", async () => {
    const dialog = await open(store.servicesOf("w1")[0]);
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_service_custom_code")).toEqual([]);

    const again = await open(store.servicesOf("w1")[0]);
    await again.find('[data-field="custom-css"]').setValue(" .ad { display: none } ");
    await again.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_service_custom_code")).toEqual([{ id: "a", css: " .ad { display: none } ", js: "" }]);
    expect(store.servicesOf("w1")[0]?.customCss).toBe(".ad { display: none }");
  });

  it("opens the custom code section when the service has some, and shows why it is too long", async () => {
    await start((b) => (b.config.services[0]!.customJs = "console.log(1)"));
    const dialog = await open(store.servicesOf("w1")[0]);
    const details = dialog.findAll("details").find((d) => d.find('[data-field="custom-code"]').exists());
    expect((details?.element as HTMLDetailsElement).open).toBe(true);
    await dialog.find('[data-field="custom-css"]').setValue("x".repeat(70000));
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.text()).toContain("64 KB");
    expect(dialog.emitted("close")).toBeUndefined();
  });

  it("shows why a proxy is not valid and saves nothing", async () => {
    const dialog = await open(store.servicesOf("w1")[0]);
    await dialog.find('[data-field="proxy"]').setValue("ftp://proxy");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[data-field="proxy"] + [role="alert"]').text()).toContain("socks5://");
    expect(backend.callsTo("update_service")).toEqual([]);
    expect(dialog.emitted("close")).toBeUndefined();
  });

  it("lists trusted certificates and removes them", async () => {
    await start((b) => (b.config.services[0]!.trustedCertificates = [{ host: "panel.lan", fingerprint: "AA:BB" }]));
    const dialog = await open(store.servicesOf("w1")[0]);
    expect((dialog.find("details").element as HTMLDetailsElement).open).toBe(true);
    expect(dialog.find("[data-trusted-certificates]").text()).toContain("AA:BB");
    await dialog.find("[data-trusted-certificates] button").trigger("click");
    await flush();
    expect(backend.callsTo("remove_trusted_certificate")).toEqual([{ id: "a", host: "panel.lan" }]);
    expect(dialog.find("[data-trusted-certificates]").exists()).toBe(false);
    // Saving without network changes does not touch them.
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_service_network")).toEqual([]);
  });

  it("sets how microphone and camera requests are answered", async () => {
    const dialog = await open(store.servicesOf("w1")[0]);
    await dialog.find('[data-field="media"]').setValue("allow");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_media_permission")).toEqual([{ id: "a", permission: "allow" }]);
    expect(store.servicesOf("w1")[0]?.mediaPermission).toBe("allow");
    expect(dialog.emitted("close")).toHaveLength(1);
  });

  it("chooses and removes the icon of a service", async () => {
    const dialog = await open(store.servicesOf("w1")[0]);
    const input = dialog.find('[data-field="icon-file"]');
    Object.defineProperty(input.element, "files", {
      value: [new File([PNG], "icon.png", { type: "image/png" })],
      configurable: true,
    });
    await input.trigger("change");
    await flush();
    await vi.waitFor(() => expect(dialog.find("img").exists()).toBe(true));
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_service_icon")).toHaveLength(1);
    expect(store.state.customIcons.a).toMatch(/^data:image\/png;base64,/);

    const again = await open(store.servicesOf("w1")[0]);
    await again.findAll("button").find((b) => b.text() === "Usar el de la web")?.trigger("click");
    await again.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("remove_service_icon")).toEqual([{ id: "a" }]);
    expect(store.state.customIcons.a).toBeUndefined();
  });

  it("rejects icons that are too large", async () => {
    const dialog = await open(store.servicesOf("w1")[0]);
    const input = dialog.find('[data-field="icon-file"]');
    Object.defineProperty(input.element, "files", {
      value: [new File([new Uint8Array(512 * 1024 + 1)], "big.png", { type: "image/png" })],
      configurable: true,
    });
    await input.trigger("change");
    await flush();
    expect(dialog.find('[role="alert"]').text()).toContain("512 KB");
  });

  it("tells which site a remembered answer applies to", async () => {
    await start((b) => Object.assign(b.config.services[0]!, { mediaPermission: "allow", mediaOrigin: "https://calls.example.org" }));
    const dialog = await open(store.servicesOf("w1")[0]);
    expect(dialog.text()).toContain("se aplica a https://calls.example.org");
  });

  it("does not offer the microphone setting when adding", async () => {
    const dialog = await open();
    await dialog.findAll("button").find((b) => b.text().includes("Otro servicio"))?.trigger("click");
    expect(dialog.find('[data-field="media"]').exists()).toBe(false);
  });
});

describe("DeleteWorkspaceDialog", () => {
  async function open(workspace = { id: "w1", name: "Work" }) {
    const DeleteWorkspaceDialog = await component("DeleteWorkspaceDialog");
    return track(mount(DeleteWorkspaceDialog, { props: { workspace }, attachTo: document.body }));
  }
  const confirmButton = (dialog: VueWrapper) => dialog.findAll("button").at(-1);

  it("moves the services by default", async () => {
    const dialog = await open();
    expect(dialog.text()).toContain("Tiene 2 servicios: A, B");
    expect(confirmButton(dialog)?.text()).toBe("Mover y eliminar espacio");
    await confirmButton(dialog)?.trigger("click");
    await flush();
    expect(backend.callsTo("delete_workspace")).toEqual([{ id: "w1", moveServicesTo: "w2" }]);
  });

  it("can delete the services too", async () => {
    const dialog = await open();
    await dialog.find('input[value="delete"]').setValue(true);
    expect(confirmButton(dialog)?.text()).toBe("Eliminar espacio y 2 servicios");
    await confirmButton(dialog)?.trigger("click");
    await flush();
    expect(backend.callsTo("delete_workspace")).toEqual([{ id: "w1", moveServicesTo: null }]);
  });

  it("deletes an empty workspace directly and refuses the last one", async () => {
    const empty = await open({ id: "w2", name: "Home" });
    await start((b) => (b.config.services = []));
    const emptyDialog = await open({ id: "w2", name: "Home" });
    expect(emptyDialog.text()).toContain("Está vacío");
    await confirmButton(emptyDialog)?.trigger("click");
    await flush();
    expect(backend.callsTo("delete_workspace")).toEqual([{ id: "w2", moveServicesTo: null }]);
    empty.unmount();

    await start((b) => (b.config.workspaces = [{ id: "w1", name: "Work" }]));
    const last = await open();
    expect(last.text()).toContain("Debe quedar al menos un espacio");
    expect(confirmButton(last)?.text()).toBe("Cerrar");
  });
});

describe("DeleteServiceDialog", () => {
  it("deletes the service after confirmation", async () => {
    const DeleteServiceDialog = await component("DeleteServiceDialog");
    const dialog = track(mount(DeleteServiceDialog, { props: { service: store.servicesOf("w1")[0] }, attachTo: document.body }));
    expect(dialog.text()).toContain("(a.example.com)");
    await dialog.findAll("button").at(-1)?.trigger("click");
    await flush();
    expect(backend.callsTo("delete_service")).toEqual([{ id: "a" }]);
    expect(dialog.emitted("close")).toHaveLength(1);
  });
});

describe("ClearServiceDataDialog", () => {
  it("loads the service first, then clears its data", async () => {
    const ClearServiceDataDialog = await component("ClearServiceDataDialog");
    const dialog = track(mount(ClearServiceDataDialog, { props: { service: store.servicesOf("w1")[1] }, attachTo: document.body }));
    expect(dialog.text()).toContain("B");
    await dialog.findAll("button").at(-1)?.trigger("click");
    await flush();
    expect(backend.callsTo("show_service").at(-1)).toMatchObject({ id: "b" });
    expect(backend.callsTo("clear_service_data")).toEqual([{ id: "b" }]);
    expect(dialog.emitted("close")).toHaveLength(1);
  });

  it("stays open with the reason when it fails", async () => {
    store.state.views.a = { state: "loaded" };
    backend.failures.clear_service_data = { code: "webview_error", message: "" };
    const ClearServiceDataDialog = await component("ClearServiceDataDialog");
    const dialog = track(mount(ClearServiceDataDialog, { props: { service: store.servicesOf("w1")[0] }, attachTo: document.body }));
    await dialog.findAll("button").at(-1)?.trigger("click");
    await flush();
    expect(dialog.find('[role="alert"]').text()).toBe("No se pudo mostrar el servicio.");
    expect(dialog.emitted("close")).toBeUndefined();
  });
});

describe("LockScreen", () => {
  it("unlocks with the right password and shows the service again", async () => {
    await start((b) => {
      b.lockPassword = "1234";
      b.locked = true;
    });
    expect(store.state.lock).toEqual({ enabled: true, locked: true });
    // Nothing of a service is shown while locked.
    await store.openInitialService();
    expect(backend.callsTo("show_service")).toEqual([]);

    const LockScreen = await component("LockScreen");
    const screen = track(mount(LockScreen, { attachTo: document.body }));
    await screen.find('[data-field="unlock-password"]').setValue("0000");
    await screen.find("form").trigger("submit");
    await flush();
    expect(screen.find('[role="alert"]').text()).toBe("La contraseña no es correcta.");
    expect((screen.find('[data-field="unlock-password"]').element as HTMLInputElement).value).toBe("");

    await screen.find('[data-field="unlock-password"]').setValue("1234");
    await screen.find("form").trigger("submit");
    await flush();
    expect(store.state.lock.locked).toBe(false);
    expect(backend.callsTo("show_service").at(-1)).toMatchObject({ id: "a" });
  });
});

describe("AppSidebar", () => {
  async function open() {
    const AppSidebar = await component("AppSidebar");
    return track(mount(AppSidebar, { attachTo: document.body }));
  }
  const item = (sidebar: VueWrapper, text: string) =>
    sidebar.findAll('[role="menuitem"]').find((b) => b.text().includes(text));

  it("lists every workspace with its services, unread counts and status", async () => {
    store.state.titles.b = "(12) Inbox";
    store.state.views.a = { state: "failed", code: "network", detail: "", url: "" };
    const sidebar = await open();
    expect(sidebar.find('[aria-label="Work"]').attributes("aria-current")).toBe("true");
    expect(sidebar.find('[aria-label="Home"]').attributes("aria-current")).toBeUndefined();
    expect(sidebar.find('[aria-label="Servicios de Work"]').text()).toContain("b.example.com");
    expect(sidebar.find('[aria-label="Servicios de Home"]').text()).toContain("c.example.com");
    expect(sidebar.find('[title="12 sin leer"]').exists()).toBe(true);
    expect(sidebar.find('[title="Error de carga"]').exists()).toBe(true);
  });

  it("shows initials or the logo of each workspace", async () => {
    store.state.workspaceLogos.w2 = "data:image/png;base64,HOME";
    const sidebar = await open();
    expect(sidebar.find('[aria-label="Work"]').text()).toContain("WO");
    expect(sidebar.find('[aria-label="Home"] img').attributes("src")).toBe("data:image/png;base64,HOME");
  });

  it("selects a service of any workspace on click", async () => {
    const sidebar = await open();
    await sidebar.findAll("li button").find((b) => b.text().includes("C"))?.trigger("click");
    await flush();
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("c");
    expect(store.selectedWorkspaceId.value).toBe("w2");
    expect(sidebar.find('[aria-label="Home"]').attributes("aria-current")).toBe("true");
  });

  it("folds a workspace, shows its unread count and remembers it", async () => {
    store.state.titles.c = "(120) Inbox";
    const sidebar = await open();
    const home = () => sidebar.find('[aria-label="Home"]');
    expect(home().find('[title$="sin leer"]').exists()).toBe(false);
    await home().trigger("click");
    expect(home().attributes("aria-expanded")).toBe("false");
    expect(sidebar.find('[aria-label="Servicios de Home"]').exists()).toBe(false);
    expect(home().find('[title="120 sin leer"]').text()).toBe("99+");
    expect(JSON.parse(localStorage.getItem("portelo.closedWorkspaces") ?? "")).toEqual(["w2"]);
    sidebar.unmount();
    const again = await open();
    expect(again.find('[aria-label="Home"]').attributes("aria-expanded")).toBe("false");
    expect(again.find('[aria-label="Servicios de Work"]').exists()).toBe(true);
  });

  it("opens the folded workspace of the service on screen", async () => {
    localStorage.setItem("portelo.closedWorkspaces", JSON.stringify(["w2"]));
    const sidebar = await open();
    await store.selectService("c");
    await flush();
    expect(sidebar.find('[aria-label="Home"]').attributes("aria-expanded")).toBe("true");
  });

  it("folds the whole sidebar and remembers the choice", async () => {
    const sidebar = await open();
    await sidebar.find('[aria-label="Plegar la barra lateral"]').trigger("click");
    expect(localStorage.getItem("portelo.sidebarCollapsed")).toBe("1");
    expect(sidebar.text()).not.toContain("b.example.com");
    expect(sidebar.find('[aria-label="B"]').exists()).toBe(true);
    sidebar.unmount();
    const again = await open();
    expect(again.find('[aria-label="Desplegar la barra lateral"]').exists()).toBe(true);
  });

  it("opens the options menu above a row near the bottom of the window", async () => {
    const sidebar = await open();
    const row = sidebar.find("li [data-row]");
    const rect = (top: number, height: number) => ({ top, bottom: top + height, left: 16, right: 248, width: 232, height }) as DOMRect;
    vi.spyOn(row.element, "getBoundingClientRect").mockReturnValue(rect(window.innerHeight - 60, 48));
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(300);
    await row.find("[data-sidebar-menu]").trigger("click");
    await flush();
    const menu = sidebar.find('[role="menu"]').element as HTMLElement;
    expect(menu.style.top).toBe(`${window.innerHeight - 60 - 300 - 4}px`);
    expect(menu.style.left).toBe("16px");
    height.mockRestore();
  });

  it("opens the options menu of a service and runs its actions", async () => {
    store.state.views.a = { state: "loaded" };
    const sidebar = await open();
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    expect(item(sidebar, "Descargar vista")).toBeDefined();
    await item(sidebar, "Bajar")?.trigger("click");
    await flush();
    expect(backend.callsTo("reorder_services")).toEqual([{ workspaceId: "w1", orderedIds: ["b", "a"] }]);
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    await item(sidebar, "Editar")?.trigger("click");
    expect(sidebar.emitted("editService")?.[0]?.[0]).toMatchObject({ id: "a" });
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    await item(sidebar, "Eliminar")?.trigger("click");
    expect(sidebar.emitted("removeService")?.[0]?.[0]).toMatchObject({ id: "a" });
  });

  it("moves a service of another workspace within its own", async () => {
    await start((b) => b.config.services.push(service("d", "w2")));
    const sidebar = await open();
    await sidebar.find('[aria-label="Opciones de D"]').trigger("click");
    await item(sidebar, "Subir")?.trigger("click");
    await flush();
    expect(backend.callsTo("reorder_services")).toEqual([{ workspaceId: "w2", orderedIds: ["d", "c"] }]);
  });

  it("mutes the sound and disables a service from its menu", async () => {
    const sidebar = await open();
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    await item(sidebar, "Silenciar sonido")?.trigger("click");
    await flush();
    expect(sidebar.find('[aria-label="Sonido silenciado"]').exists()).toBe(true);
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    await item(sidebar, "Desactivar servicio")?.trigger("click");
    await flush();
    expect(backend.callsTo("set_service_disabled")).toEqual([{ id: "a", disabled: true }]);
    expect(sidebar.find('[data-disabled="true"]').exists()).toBe(true);
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    expect(item(sidebar, "Activar servicio")).toBeDefined();
  });

  it("keeps a service always loaded", async () => {
    const sidebar = await open();
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    const keep = () => sidebar.findAll('[role="menuitemcheckbox"]').find((b) => b.text().includes("Mantener"))!;
    expect(keep().attributes("aria-checked")).toBe("false");
    await keep().trigger("click");
    await flush();
    expect(backend.callsTo("set_keep_loaded")).toEqual([{ id: "a", keep: true }]);
    await sidebar.find('[aria-label="Opciones de A"]').trigger("click");
    expect(keep().attributes("aria-checked")).toBe("true");
  });

  it("edits, deletes or adds a service from the workspace menu", async () => {
    const sidebar = await open();
    await sidebar.find('[aria-label="Home"]').trigger("contextmenu");
    await item(sidebar, "Editar")?.trigger("click");
    expect(sidebar.emitted("editWorkspace")?.[0]).toEqual([{ id: "w2", name: "Home" }]);
    await sidebar.find('[aria-label="Opciones del espacio Home"]').trigger("click");
    await item(sidebar, "Eliminar")?.trigger("click");
    expect(sidebar.emitted("removeWorkspace")?.[0]).toEqual([{ id: "w2", name: "Home" }]);
    await sidebar.find('[aria-label="Home"]').trigger("contextmenu");
    await item(sidebar, "Añadir servicio")?.trigger("click");
    expect(sidebar.emitted("addService")?.[0]).toEqual(["w2"]);
    await sidebar.find('[aria-label="Nuevo espacio de trabajo"]').trigger("click");
    expect(sidebar.emitted("createWorkspace")).toHaveLength(1);
  });

  it("offers to add a service to an empty workspace", async () => {
    await start((b) => b.config.workspaces.push({ id: "w3", name: "Empty" }));
    const sidebar = await open();
    await sidebar.find('[aria-label="Servicios de Empty"] button').trigger("click");
    expect(sidebar.emitted("addService")?.[0]).toEqual(["w3"]);
  });

  it("disables deleting or moving the only workspace", async () => {
    await start((b) => (b.config.workspaces = [{ id: "w1", name: "Work" }]));
    const sidebar = await open();
    await sidebar.find('[aria-label="Work"]').trigger("contextmenu");
    expect(item(sidebar, "Eliminar")?.attributes("disabled")).toBeDefined();
    expect(item(sidebar, "Subir")?.attributes("disabled")).toBeDefined();
    expect(item(sidebar, "Bajar")?.attributes("disabled")).toBeDefined();
  });

  it("moves workspaces from the menu", async () => {
    const sidebar = await open();
    await sidebar.find('[aria-label="Home"]').trigger("contextmenu");
    await item(sidebar, "Subir")?.trigger("click");
    await flush();
    expect(backend.callsTo("reorder_workspaces")).toEqual([{ orderedIds: ["w2", "w1"] }]);
    expect(sidebar.findAll("section")[0]?.attributes("data-workspace")).toBe("w2");
  });

  it("hides the webview while the folded menu sticks out over it", async () => {
    localStorage.setItem("portelo.sidebarCollapsed", "1");
    const sidebar = await open();
    await sidebar.findAll("li [data-row]")[0]?.trigger("contextmenu");
    await flush();
    expect(store.state.overlays).toBe(1);
    window.dispatchEvent(new MouseEvent("mousedown"));
    await flush();
    expect(store.state.overlays).toBe(0);
  });

  it("duplicates a service with the next free number", async () => {
    await start((b) => b.config.services.push(service("a2", "w1", { name: "A 2" })));
    const sidebar = await open();
    await sidebar.findAll("li [data-row]")[0]?.trigger("contextmenu");
    await flush();
    await sidebar.find('[data-action="duplicate-service"]').trigger("click");
    await flush();
    expect(backend.callsTo("duplicate_service")).toEqual([{ id: "a", name: "A 3" }]);
    const names = store.servicesOf("w1").map((s) => s.name);
    expect(names.slice(0, 2)).toEqual(["A", "A 3"]);
    expect(store.activeServiceId.value).toBe(backend.config.services[1]!.id);
  });

  it("asks before clearing data, and only offers it for enabled services", async () => {
    const sidebar = await open();
    await sidebar.findAll("li [data-row]")[0]?.trigger("contextmenu");
    await flush();
    await sidebar.find('[data-action="clear-service-data"]').trigger("click");
    expect(sidebar.emitted("clearServiceData")?.[0]?.[0]).toMatchObject({ id: "a" });
    expect(backend.callsTo("clear_service_data")).toEqual([]);

    await store.setDisabled("a", true);
    await sidebar.findAll("li [data-row]")[0]?.trigger("contextmenu");
    await flush();
    expect(sidebar.find('[data-action="clear-service-data"]').exists()).toBe(false);
  });

  it("locks Portelo from the footer only when a password is set", async () => {
    let sidebar = await open();
    expect(sidebar.find('[data-action="lock"]').exists()).toBe(false);
    await start((b) => (b.lockPassword = "1234"));
    sidebar = await open();
    await sidebar.find('[data-action="lock"]').trigger("click");
    await flush();
    expect(store.state.lock).toEqual({ enabled: true, locked: true });
  });

  it("keeps the webview while the menu fits in the open sidebar", async () => {
    const sidebar = await open();
    await sidebar.find('[aria-label="Home"]').trigger("contextmenu");
    await flush();
    expect(sidebar.find('[role="menu"]').exists()).toBe(true);
    expect(store.state.overlays).toBe(0);
  });

  it("toggles do not disturb", async () => {
    const sidebar = await open();
    const button = () => sidebar.find('[aria-label="No molestar"]');
    expect(button().attributes("aria-pressed")).toBe("false");
    await button().trigger("click");
    await flush();
    expect(backend.callsTo("set_do_not_disturb")).toEqual([{ enabled: true }]);
    expect(button().attributes("aria-pressed")).toBe("true");
    // Turned off from the tray menu.
    backend.emit("do-not-disturb-changed", { enabled: false });
    await flushPromises();
    expect(button().attributes("aria-pressed")).toBe("false");
  });

  const transfer = { dataTransfer: { setData: vi.fn(), effectAllowed: "" } };

  it("reorders services by drag and drop", async () => {
    const sidebar = await open();
    const [first, second] = sidebar.findAll('[aria-label="Servicios de Work"] li');
    await first?.trigger("dragstart", transfer);
    await second?.trigger("dragover");
    expect(store.state.drag).toEqual({ kind: "service", id: "a" });
    await second?.trigger("drop");
    await flush();
    expect(backend.callsTo("reorder_services")).toEqual([{ workspaceId: "w1", orderedIds: ["b", "a"] }]);
    expect(store.state.drag).toBeNull();
  });

  it("reorders workspaces by dragging", async () => {
    const sidebar = await open();
    const row = (name: string) => sidebar.find(`[aria-label="${name}"]`).element.closest("[data-row]") as HTMLElement;
    row("Home").dispatchEvent(Object.assign(new Event("dragstart"), transfer));
    row("Work").dispatchEvent(new Event("dragover", { cancelable: true }));
    await flush();
    expect(sidebar.find('[aria-label="Work"]').attributes("data-drop-target")).toBe("true");
    row("Work").dispatchEvent(new Event("drop", { cancelable: true }));
    await flush();
    expect(backend.callsTo("reorder_workspaces")).toEqual([{ orderedIds: ["w2", "w1"] }]);
    expect(store.state.drag).toBeNull();
  });

  it("moves a dragged service to the workspace it is dropped on, keeping it on screen", async () => {
    const sidebar = await open();
    const row = (name: string) => sidebar.find(`[aria-label="${name}"]`).element.closest("[data-row]") as HTMLElement;
    store.state.drag = { kind: "service", id: "a" };
    // Its own workspace is not a target.
    row("Work").dispatchEvent(new Event("dragover", { cancelable: true }));
    await flush();
    expect(sidebar.find('[aria-label="Work"]').attributes("data-drop-target")).toBeUndefined();
    row("Home").dispatchEvent(new Event("dragover", { cancelable: true }));
    row("Home").dispatchEvent(new Event("drop", { cancelable: true }));
    await flush();
    expect(backend.callsTo("move_service_to_workspace")).toEqual([{ id: "a", workspaceId: "w2" }]);
    expect(store.servicesOf("w2").map((s) => s.id)).toEqual(["c", "a"]);
    expect(store.activeServiceId.value).toBe("a");
    expect(store.selectedWorkspaceId.value).toBe("w2");
  });

  it("drops a service on one of another workspace to take its place", async () => {
    const sidebar = await open();
    const [, b] = sidebar.findAll('[aria-label="Servicios de Work"] li');
    const [c] = sidebar.findAll('[aria-label="Servicios de Home"] li');
    await b?.trigger("dragstart", transfer);
    await c?.trigger("dragover");
    await c?.trigger("drop");
    await flush();
    expect(backend.callsTo("move_service_to_workspace")).toEqual([{ id: "b", workspaceId: "w2" }]);
    expect(backend.callsTo("reorder_services")).toEqual([{ workspaceId: "w2", orderedIds: ["b", "c"] }]);
    expect(store.servicesOf("w2").map((s) => s.id)).toEqual(["b", "c"]);
  });
});

describe("QuickSwitcher", () => {
  async function open() {
    const QuickSwitcher = await component("QuickSwitcher");
    const dialog = track(mount(QuickSwitcher, { attachTo: document.body }));
    await flush();
    return dialog;
  }

  it("filters services of every workspace and opens the chosen one", async () => {
    const dialog = await open();
    expect(dialog.findAll('[role="option"]')).toHaveLength(3);
    const input = dialog.find('input[aria-label="Buscar servicio"]');
    expect(document.activeElement).toBe(input.element);
    await input.setValue("home");
    expect(dialog.findAll('[role="option"]')).toHaveLength(1);
    expect(dialog.find('[role="option"]').text()).toContain("Home");
    await input.setValue("zzz");
    expect(dialog.text()).toContain("Ningún servicio coincide con «zzz»");
    await input.setValue("");
    await input.trigger("keydown", { key: "ArrowDown" });
    await input.trigger("keydown", { key: "ArrowDown" });
    expect(dialog.findAll('[role="option"]')[2]?.attributes("aria-selected")).toBe("true");
    await input.trigger("keydown", { key: "Enter" });
    await flush();
    expect(dialog.emitted("close")).toHaveLength(1);
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("c");
    expect(store.selectedWorkspaceId.value).toBe("w2");
  });

  it("opens a service with a click", async () => {
    const dialog = await open();
    await dialog.findAll('[role="option"]')[1]?.trigger("click");
    await flush();
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("b");
  });
});

describe("SettingsDialog", () => {
  async function open() {
    const SettingsDialog = await component("SettingsDialog");
    const dialog = track(mount(SettingsDialog, { attachTo: document.body }));
    await flush();
    return dialog;
  }

  it("sets, changes and removes the lock password", async () => {
    let dialog = await open();
    await dialog.find('[data-action="lock-password"]').trigger("click");
    expect(dialog.find('[data-field="lock-current"]').exists()).toBe(false);
    await dialog.find('[data-field="lock-password"]').setValue("1234");
    await dialog.find('[data-field="lock-repeat"]').setValue("1243");
    await dialog.find('[data-action="save-lock-password"]').trigger("click");
    await flush();
    expect(dialog.find("[data-lock] [role=status]").text()).toBe("Las dos contraseñas no coinciden.");
    expect(backend.callsTo("set_lock_password")).toEqual([]);

    await dialog.find('[data-field="lock-repeat"]').setValue("1234");
    await dialog.find('[data-action="save-lock-password"]').trigger("click");
    await flush();
    expect(backend.callsTo("set_lock_password")).toEqual([{ current: null, password: "1234" }]);
    expect(store.state.lock.enabled).toBe(true);
    expect(dialog.find("[data-lock-form]").exists()).toBe(false);

    dialog = await open();
    await dialog.find('[data-action="lock-password"]').trigger("click");
    await dialog.find('[data-field="lock-current"]').setValue("0000");
    await dialog.find('[data-action="remove-lock-password"]').trigger("click");
    await flush();
    expect(dialog.find("[data-lock] [role=status]").text()).toBe("La contraseña no es correcta.");
    await dialog.find('[data-field="lock-current"]').setValue("1234");
    await dialog.find('[data-action="remove-lock-password"]').trigger("click");
    await flush();
    expect(store.state.lock.enabled).toBe(false);
  });

  it("shows the memory in use and unloads hidden views", async () => {
    store.state.views.a = { state: "loaded" };
    store.state.views.b = { state: "loaded" };
    backend.idleUnloaded = 1;
    const dialog = await open();
    expect(dialog.find("[data-memory]").text()).toContain("512 MB");
    expect(dialog.find("[data-memory]").text()).toContain("2 vistas cargadas");
    await dialog.findAll("button").find((b) => b.text() === "Descargar ahora")?.trigger("click");
    await flush();
    expect(dialog.find('[role="status"]').text()).toBe("Se descargó 1 vista.");
  });

  it("says when memory cannot be measured", async () => {
    backend.memoryUsage = null;
    const dialog = await open();
    expect(dialog.text()).toContain("Uso de memoria no disponible");
  });

  it("saves the theme and the idle time", async () => {
    const dialog = await open();
    await dialog.find('input[value="dark"]').setValue(true);
    await dialog.find('[data-field="unload"]').setValue("30");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_settings")).toEqual([{ theme: "dark", unloadAfterMinutes: 30, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 }]);
    expect(dialog.emitted("close")).toHaveLength(1);
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    await store.updateSettings({ theme: "system", unloadAfterMinutes: null, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
  });

  it("switches the interface to English and back", async () => {
    const dialog = await open();
    await dialog.find('[data-field="language"]').setValue("en");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_settings")[0]).toMatchObject({ language: "en" });
    const AppSidebar = await component("AppSidebar");
    const sidebar = track(mount(AppSidebar));
    expect(sidebar.text()).toContain("Add service");
    expect(document.documentElement.lang).toBe("en");
    await store.updateSettings({ theme: "system", unloadAfterMinutes: null, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
    await flush();
    expect(sidebar.text()).toContain("Añadir servicio");
  });

  it("exports the configuration and says where", async () => {
    const dialog = await open();
    await dialog.find('[data-action="export-config"]').trigger("click");
    await flush();
    expect(backend.callsTo("export_config")).toHaveLength(1);
    expect(dialog.find("[data-backup-message]").text()).toBe("Guardada en /home/u/Descargas/portelo-config-2026-12-07.json");
  });

  async function chooseImport(dialog: Awaited<ReturnType<typeof open>>, content: string) {
    const input = dialog.find('[data-field="import-file"]');
    const file = new File([content], "portelo.json", { type: "application/json" });
    Object.defineProperty(input.element, "files", { value: [file], configurable: true });
    await input.trigger("change");
    await flush();
  }

  const EXPORT = JSON.stringify({
    format: "portelo-config",
    version: 1,
    workspaces: [
      { name: "work", services: [{ name: "A", url: "https://a.example.com/" }, { name: "Calls", url: "https://calls.example/", mediaPermission: "allow" }] },
      { name: "Side", services: [{ name: "Wiki", url: "https://wiki.example/" }] },
    ],
    settings: { theme: "dark", unloadAfterMinutes: 30, routeLinks: false, language: null },
  });

  it("previews an import, then adds it and applies its settings when asked", async () => {
    const dialog = await open();
    await chooseImport(dialog, EXPORT);
    const preview = dialog.find("[data-import-preview]");
    expect(preview.text()).toContain("Servicios que se añaden: 2");
    expect(preview.text()).toContain("Espacios nuevos: 1");
    expect(preview.text()).toContain("Servicios que ya tienes (no se repiten): 1");
    expect(dialog.find("[data-import-sensitive]").text()).toContain(
      "Calls: usa el micrófono y la cámara sin preguntar en https://calls.example",
    );
    // The preview changes nothing.
    expect(backend.callsTo("import_config")).toHaveLength(0);

    await dialog.find('[data-field="import-settings"]').setValue(true);
    await dialog.find('[data-field="import-sensitive"]').setValue(true);
    await dialog.find('[data-action="confirm-import"]').trigger("click");
    await flush();
    expect(backend.callsTo("import_config")[0]).toMatchObject({ keepSensitive: true });
    expect(dialog.find("[data-import-preview]").exists()).toBe(false);
    expect(dialog.find("[data-backup-message]").text()).toBe("Servicios importados: 2. Tendrás que iniciar sesión en ellos.");
    expect(store.state.config?.workspaces.map((w) => w.name)).toEqual(["Work", "Home", "Side"]);
    expect(store.state.config?.services.map((s) => s.name)).toContain("Wiki");
    // Settings of this computer are kept; the form now shows the imported ones.
    expect(backend.callsTo("update_settings")).toEqual([
      { theme: "dark", unloadAfterMinutes: 30, routeLinks: false, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 },
    ]);
    expect((dialog.find('[data-field="unload"]').element as HTMLSelectElement).value).toBe("30");
    await store.updateSettings({ theme: "system", unloadAfterMinutes: null, routeLinks: true, language: null, launchAtLogin: false, checkUpdates: true, focusMinutes: 25, breakMinutes: 5 });
  });

  it("imports without the settings unless asked, and refuses other files", async () => {
    const dialog = await open();
    await chooseImport(dialog, EXPORT);
    await dialog.find('[data-action="confirm-import"]').trigger("click");
    await flush();
    expect(backend.callsTo("import_config")).toEqual([{ content: EXPORT, keepSensitive: false }]);
    expect(backend.callsTo("update_settings")).toHaveLength(0);

    await chooseImport(dialog, '{"hello": "world"}');
    expect(dialog.find("[data-import-preview]").exists()).toBe(false);
    expect(dialog.find("[data-backup-message]").text()).toBe("El fichero no es una exportación de Portelo válida.");
  });

  it("saves the launch at login", async () => {
    const dialog = await open();
    await dialog.find('[data-field="autostart"]').setValue(true);
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_settings")[0]).toMatchObject({ launchAtLogin: true, checkUpdates: true });
    expect(store.state.config?.launchAtLogin).toBe(true);
  });

  it("explains that a development build does not look for updates", async () => {
    const dialog = await open();
    expect(dialog.find('[data-field="check-updates"]').attributes("disabled")).toBeDefined();
    expect(dialog.find("[data-updates]").text()).toContain("no busca actualizaciones");
    expect(dialog.find("[data-updates]").text()).toContain("Versión 0.1.0");
    expect(dialog.findAll("button").some((b) => b.text() === "Buscar ahora")).toBe(false);
  });

  it("looks for new versions of a packaged copy, which its package manager installs", async () => {
    await start((b) => (b.updates = { currentVersion: "0.1.0", supported: false, checks: true, package: "flatpak" }));
    const dialog = await open();
    expect(dialog.find('[data-field="check-updates"]').attributes("disabled")).toBeUndefined();
    expect(dialog.find("[data-updates]").text()).toContain("La instala tu gestor de paquetes.");
    backend.nextUpdate = { version: "0.2.0" };
    await dialog.findAll("button").find((b) => b.text() === "Buscar ahora")!.trigger("click");
    await flush();
    expect(dialog.find("[data-update-check]").text()).toBe("Portelo 0.2.0 está disponible.");
  });

  it("checks for updates on demand", async () => {
    await start((b) => (b.updates.supported = true));
    const dialog = await open();
    const checkNow = () => dialog.findAll("button").find((b) => b.text() === "Buscar ahora")!.trigger("click");
    await checkNow();
    await flush();
    expect(dialog.find("[data-update-check]").text()).toBe("Tienes la última versión.");
    backend.nextUpdate = { version: "0.2.0" };
    await checkNow();
    await flush();
    expect(dialog.find("[data-update-check]").text()).toBe("Portelo 0.2.0 está disponible.");
    expect(store.state.updates.available?.version).toBe("0.2.0");
    await dialog.find('[data-field="check-updates"]').setValue(false);
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_settings")[0]).toMatchObject({ checkUpdates: false });
  });

  it("can keep links in the system browser", async () => {
    const dialog = await open();
    await dialog.find('[data-field="route-links"]').setValue(false);
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_settings")[0]).toMatchObject({ routeLinks: false });
  });

  it("shows why the settings could not be saved", async () => {
    backend.failures.update_settings = { code: "invalid_idle_time", message: "" };
    const dialog = await open();
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[role="alert"]').text()).toBe("Elige entre 5 minutos y 24 horas.");
    expect(dialog.emitted("close")).toBeUndefined();
  });
});

describe("ServiceToolbar", () => {
  it("shows the active service and runs its actions", async () => {
    const ServiceToolbar = await component("ServiceToolbar");
    store.state.titles.a = "Inbox";
    const toolbar = track(mount(ServiceToolbar));
    expect(toolbar.text()).toContain("Vista no cargada");
    expect(toolbar.find('[aria-label="Recargar"]').attributes("disabled")).toBeDefined();
    store.state.views.a = { state: "loaded" };
    await flushPromises();
    expect(toolbar.text()).toContain("Inbox");
    await toolbar.find('[aria-label="Recargar"]').trigger("click");
    await toolbar.find('[title="Abrir en el navegador"]').trigger("click");
    await toolbar.find('[title^="Descargar vista"]').trigger("click");
    await flush();
    expect(backend.callsTo("reload_service")).toEqual([{ id: "a" }]);
    expect(backend.callsTo("open_service_in_browser")).toEqual([{ id: "a" }]);
    expect(backend.callsTo("unload_service")).toEqual([{ id: "a" }]);
  });

  it("goes back and forward, following the page history", async () => {
    const ServiceToolbar = await component("ServiceToolbar");
    const toolbar = track(mount(ServiceToolbar));
    const back = () => toolbar.find('[aria-label="Atrás"]');
    const forward = () => toolbar.find('[aria-label="Adelante"]');
    expect(back().attributes("disabled")).toBeDefined();
    store.state.views.a = { state: "loaded" };
    await flushPromises();
    // No history information yet (other platforms): both enabled.
    expect(back().attributes("disabled")).toBeUndefined();
    backend.emit("service-navigation", { serviceId: "a", canGoBack: true, canGoForward: false });
    await flushPromises();
    expect(forward().attributes("disabled")).toBeDefined();
    await back().trigger("click");
    await flush();
    expect(backend.callsTo("go_back")).toEqual([{ id: "a" }]);
  });

  it("shows the zoom level and resets it", async () => {
    await start((b) => (b.config.services[0]!.zoom = 1.25));
    const ServiceToolbar = await component("ServiceToolbar");
    const toolbar = track(mount(ServiceToolbar));
    const zoom = toolbar.find('[aria-label="Zoom 125 %, restablecer"]');
    expect(zoom.text()).toBe("125 %");
    await zoom.trigger("click");
    await flush();
    expect(backend.callsTo("zoom_service")).toEqual([{ id: "a", step: "reset" }]);
    expect(toolbar.find('[aria-label^="Zoom"]').exists()).toBe(false);
  });

  it("opens the find bar for a loaded service", async () => {
    const ServiceToolbar = await component("ServiceToolbar");
    const toolbar = track(mount(ServiceToolbar, { attachTo: document.body }));
    expect(toolbar.find('[aria-label="Buscar en la página"]').attributes("disabled")).toBeDefined();
    store.state.views.a = { state: "loaded" };
    await flushPromises();
    await toolbar.find('button[aria-label="Buscar en la página"]').trigger("click");
    await flushPromises();
    expect(toolbar.find('[role="search"]').exists()).toBe(true);
  });

  it("shows the app name without an active service", async () => {
    await start((b) => (b.config.selectedServiceByWorkspace = {}));
    const ServiceToolbar = await component("ServiceToolbar");
    expect(track(mount(ServiceToolbar)).text()).toBe("Portelo");
  });
});

describe("FindBar", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    store.state.views.a = { state: "loaded" };
    store.openFind();
  });
  afterEach(() => vi.useRealTimers());

  async function open() {
    const FindBar = await component("FindBar");
    const bar = track(mount(FindBar, { attachTo: document.body }));
    await flushPromises();
    return bar;
  }

  it("takes the focus and searches as you type", async () => {
    const bar = await open();
    const input = bar.find("input");
    expect(document.activeElement).toBe(input.element);
    await input.setValue("hola");
    vi.advanceTimersByTime(200);
    await flushPromises();
    expect(backend.callsTo("find_in_service")).toEqual([{ id: "a", query: "hola", backwards: false, again: false }]);
    backend.emit("find-result", { serviceId: "a", matches: 3 });
    await flushPromises();
    expect(bar.text()).toContain("3 coincidencias");
  });

  it("moves between matches with Enter and the arrows", async () => {
    const bar = await open();
    const input = bar.find("input");
    await input.setValue("hola");
    await input.trigger("keydown", { key: "Enter" });
    backend.emit("find-result", { serviceId: "a", matches: 1 });
    await flushPromises();
    expect(bar.text()).toContain("1 coincidencia");
    await input.trigger("keydown", { key: "Enter", shiftKey: true });
    await bar.find('[aria-label="Coincidencia siguiente"]').trigger("click");
    await flushPromises();
    expect(backend.callsTo("find_in_service").map((a) => [a?.backwards, a?.again])).toEqual([
      [false, false],
      [true, true],
      [false, true],
    ]);
  });

  it("reports no matches and closes with Escape", async () => {
    const bar = await open();
    const input = bar.find("input");
    await input.setValue("zzz");
    vi.advanceTimersByTime(200);
    backend.emit("find-result", { serviceId: "a", matches: 0 });
    await flushPromises();
    expect(bar.text()).toContain("Sin resultados");
    await input.trigger("keydown", { key: "Escape" });
    await flushPromises();
    expect(store.state.find.open).toBe(false);
    expect(backend.callsTo("stop_find")).toEqual([{ id: "a" }]);
  });
});

describe("PermissionBar", () => {
  async function open() {
    const PermissionBar = await component("PermissionBar");
    return track(mount(PermissionBar));
  }

  it("asks for the microphone and camera, naming the service and the page", async () => {
    const bar = await open();
    expect(bar.find("section").exists()).toBe(false);
    backend.permissionPrompts = [{ id: 1, serviceId: "a", kind: "microphoneAndCamera", origin: "https://meet.example.com" }];
    backend.emit("permission-request", backend.permissionPrompts[0]);
    await flushPromises();
    expect(bar.text()).toContain("A (https://meet.example.com) quiere usar el micrófono y la cámara.");
    await bar.findAll("button").find((b) => b.text() === "Permitir")?.trigger("click");
    await flush();
    expect(backend.callsTo("answer_permission_request")).toEqual([{ id: 1, allow: true, remember: true }]);
    expect(store.servicesOf("w1")[0]?.mediaPermission).toBe("allow");
    expect(bar.find("section").exists()).toBe(false);
  });

  it("can deny once without remembering", async () => {
    const bar = await open();
    backend.permissionPrompts = [{ id: 2, serviceId: "b", kind: "camera", origin: "" }];
    backend.emit("permission-request", backend.permissionPrompts[0]);
    await flushPromises();
    expect(bar.text()).toContain("B quiere usar la cámara.");
    await bar.find('input[type="checkbox"]').setValue(false);
    await bar.findAll("button").find((b) => b.text() === "Denegar")?.trigger("click");
    await flush();
    expect(backend.callsTo("answer_permission_request")).toEqual([{ id: 2, allow: false, remember: false }]);
    expect(store.servicesOf("w1")[1]?.mediaPermission).toBeUndefined();
  });

  it("drops prompts answered elsewhere", async () => {
    const bar = await open();
    backend.emit("permission-request", { id: 3, serviceId: "a", kind: "microphone", origin: "" });
    await flushPromises();
    expect(bar.text()).toContain("el micrófono");
    backend.emit("permission-request-done", { id: 3 });
    await flushPromises();
    expect(bar.find("section").exists()).toBe(false);
  });
});

describe("DownloadsBar", () => {
  async function open() {
    const DownloadsBar = await component("DownloadsBar");
    return track(mount(DownloadsBar));
  }
  const base = { serviceId: "a", fileName: "informe.pdf", risky: false } as const;

  it("stays hidden without downloads", async () => {
    expect((await open()).find("section").exists()).toBe(false);
  });

  it("shows progress, then offers to open the file or its folder", async () => {
    const bar = await open();
    backend.emit("download", { ...base, id: 1, state: "inProgress" });
    await flushPromises();
    expect(bar.text()).toContain("informe.pdf");
    expect(bar.text()).toContain("Descargando…");
    expect(bar.text()).toContain("desde A");
    expect(bar.find('[aria-label^="Quitar"]').exists()).toBe(false);

    backend.emit("download", { ...base, id: 1, state: "completed" });
    await flushPromises();
    await bar.findAll("button").find((b) => b.text() === "Abrir")?.trigger("click");
    await bar.findAll("button").find((b) => b.text().includes("Mostrar en la carpeta"))?.trigger("click");
    await flush();
    expect(backend.callsTo("open_download")).toEqual([{ id: 1 }]);
    expect(backend.callsTo("show_download_in_folder")).toEqual([{ id: 1 }]);

    await bar.find('[aria-label="Quitar informe.pdf de la lista"]').trigger("click");
    expect(bar.find("section").exists()).toBe(false);
  });

  it("only offers the folder for files that are not known to be inert, and reports failures", async () => {
    const bar = await open();
    backend.emit("download", { ...base, id: 2, fileName: "setup.exe", risky: true, state: "completed" });
    backend.emit("download", { ...base, id: 3, fileName: "roto.zip", state: "failed" });
    await flushPromises();
    const risky = bar.find('[data-download="2"]');
    expect(risky.text()).toContain("ábrelo desde su carpeta");
    expect(risky.findAll("button").some((b) => b.text() === "Abrir")).toBe(false);
    expect(bar.find('[data-download="3"]').text()).toContain("La descarga ha fallado");
  });

  it("collapses long lists and clears finished downloads", async () => {
    const bar = await open();
    for (let id = 1; id <= 5; id++) backend.emit("download", { ...base, id, state: "completed" });
    backend.downloads = [];
    await flushPromises();
    expect(bar.findAll("li")).toHaveLength(3);
    expect(bar.text()).toContain("Y 2 más");
    await bar.findAll("button").find((b) => b.text() === "Limpiar terminadas")?.trigger("click");
    await flush();
    expect(bar.find("section").exists()).toBe(false);
  });
});

describe("ContentStage", () => {
  beforeEach(() => {
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      },
    );
    vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => setTimeout(() => cb(0), 0) as unknown as number);
    vi.stubGlobal("cancelAnimationFrame", (id: number) => clearTimeout(id));
  });
  afterEach(() => vi.unstubAllGlobals());

  async function open() {
    const ContentStage = await component("ContentStage");
    return track(mount(ContentStage, { attachTo: document.body }));
  }

  it("measures itself and then opens the selected service", async () => {
    await open();
    await flush();
    expect(store.state.bounds).not.toBeNull();
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("a");
  });

  it("invites to add a service in an empty workspace", async () => {
    await start((b) => (b.config.services = []));
    const stage = await open();
    expect(stage.text()).toContain("Este espacio está vacío");
    await stage.find("button").trigger("click");
    expect(stage.emitted("add")).toHaveLength(1);
  });

  it("shows load failures with retry and open in browser", async () => {
    store.state.views.a = { state: "failed", code: "tls_error", detail: "bad cert", url: "https://a.example.com/" };
    const stage = await open();
    expect(stage.text()).toContain("El certificado del servidor no es de confianza");
    expect(stage.text()).toContain("bad cert");
    const buttons = stage.findAll('[role="alert"] button');
    await buttons.find((b) => b.text().includes("navegador"))?.trigger("click");
    await buttons.find((b) => b.text().includes("Reintentar"))?.trigger("click");
    await flush();
    expect(backend.callsTo("open_service_in_browser")).toEqual([{ id: "a" }]);
    expect(backend.callsTo("retry_service")[0]?.id).toBe("a");
  });

  it("shows a rejected certificate and trusts it for the service", async () => {
    const certificate = {
      host: "panel.lan",
      fingerprint: "AA:BB:CC",
      subject: "CN=panel.lan",
      issuer: "CN=panel.lan",
      expires: "2030-01-31T00:00:00Z",
      problems: ["unknownAuthority" as const],
      changed: false,
    };
    backend.views.a = { state: "failed", code: "tls_error", detail: "", url: "https://panel.lan/login", certificate };
    store.state.views.a = backend.views.a;
    const stage = await open();
    expect(stage.find("[data-fingerprint]").text()).toBe("AA:BB:CC");
    expect(stage.text()).toContain("autofirmado");
    expect(stage.text()).toContain("2030");
    await stage.find('[data-action="trust-certificate"]').trigger("click");
    await flush();
    expect(backend.callsTo("trust_certificate")).toEqual([{ id: "a", host: "panel.lan", fingerprint: "AA:BB:CC" }]);
    expect(store.state.config?.services[0]?.trustedCertificates).toEqual([{ host: "panel.lan", fingerprint: "AA:BB:CC" }]);
  });

  it("warns when a trusted certificate changed, and never trusts a revoked one", async () => {
    const certificate = { host: "panel.lan", fingerprint: "DD", problems: ["revoked" as const], changed: true };
    store.state.views.a = { state: "failed", code: "tls_error", detail: "", url: "https://panel.lan/", certificate };
    const stage = await open();
    expect(stage.text()).toContain("ha cambiado desde que confiaste");
    expect(stage.text()).toContain("revocado");
    expect(stage.find('[data-action="trust-certificate"]').exists()).toBe(false);
  });

  it("offers to enable a disabled service", async () => {
    await start((b) => (b.config.services[0]!.disabled = true));
    const stage = await open();
    await flush();
    expect(stage.text()).toContain("A está desactivado");
    await stage.findAll("button").find((b) => b.text() === "Activar")?.trigger("click");
    await flush();
    expect(backend.callsTo("set_service_disabled")).toEqual([{ id: "a", disabled: false }]);
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("a");
  });

  it("offers to reopen an unloaded service", async () => {
    const stage = await open();
    await flush();
    delete store.state.views.a;
    await flushPromises();
    expect(stage.text()).toContain("La vista está descargada");
  });
});

describe("App", () => {
  it("renders the shell once ready and shows notices", async () => {
    vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
    vi.stubGlobal("requestAnimationFrame", () => 0);
    vi.stubGlobal("cancelAnimationFrame", () => {});
    const App = (await import("../../src/App.vue")).default;
    const app = track(mount(App, { attachTo: document.body }));
    await flush();
    expect(app.find('aside[aria-label="Espacios y servicios"]').exists()).toBe(true);
    store.state.notice = { kind: "error", text: "Algo falló" };
    await flushPromises();
    expect(app.text()).toContain("Algo falló");
    await app.find('[aria-label="Cerrar aviso"]').trigger("click");
    expect(store.state.notice).toBeNull();
    await app.find('[aria-label="Nuevo espacio de trabajo"]').trigger("click");
    await flushPromises();
    expect(app.text()).toContain("Nuevo espacio de trabajo");
    vi.unstubAllGlobals();
  });

  it("runs keyboard shortcuts pressed in the interface", async () => {
    vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
    vi.stubGlobal("requestAnimationFrame", () => 0);
    vi.stubGlobal("cancelAnimationFrame", () => {});
    const App = (await import("../../src/App.vue")).default;
    track(mount(App, { attachTo: document.body }));
    await flush();
    const event = new KeyboardEvent("keydown", { key: "2", code: "Digit2", ctrlKey: true, cancelable: true });
    window.dispatchEvent(event);
    await flush();
    expect(event.defaultPrevented).toBe(true);
    expect(store.selectedWorkspaceId.value).toBe("w2");
    const plain = new KeyboardEvent("keydown", { key: "a", cancelable: true });
    window.dispatchEvent(plain);
    expect(plain.defaultPrevented).toBe(false);
    vi.unstubAllGlobals();
  });

  it("opens the right dialog for each action", async () => {
    vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
    vi.stubGlobal("requestAnimationFrame", () => 0);
    vi.stubGlobal("cancelAnimationFrame", () => {});
    const App = (await import("../../src/App.vue")).default;
    const AppSidebar = await component("AppSidebar");
    const ContentStage = await component("ContentStage");
    const ModalDialog = await component("ModalDialog");
    const app = track(mount(App, { attachTo: document.body }));
    await flush();
    const title = () => app.findComponent(ModalDialog).props("title");
    const close = async () => {
      await app.find('[aria-label="Cerrar"]').trigger("click");
      await flushPromises();
    };
    const workspace = { id: "w2", name: "Home" };
    const svc = store.servicesOf("w1")[0];

    const sidebar = app.findComponent(AppSidebar);
    sidebar.vm.$emit("editWorkspace", workspace);
    await flushPromises();
    expect(title()).toBe("Editar espacio");
    await app.findAll("button").find((b) => b.text() === "Eliminar espacio…")?.trigger("click");
    await flushPromises();
    expect(title()).toBe("Eliminar espacio");
    await close();

    sidebar.vm.$emit("removeWorkspace", workspace);
    await flushPromises();
    expect(title()).toBe("Eliminar espacio");
    await close();

    sidebar.vm.$emit("createWorkspace");
    await flushPromises();
    expect(title()).toBe("Nuevo espacio de trabajo");
    await close();

    sidebar.vm.$emit("addService", null);
    await flushPromises();
    expect(title()).toBe("Añadir servicio");
    await close();

    app.findComponent(ContentStage).vm.$emit("add");
    await flushPromises();
    expect(title()).toBe("Añadir servicio");
    await close();

    sidebar.vm.$emit("editService", svc);
    await flushPromises();
    expect(title()).toBe("Editar servicio");
    await close();

    sidebar.vm.$emit("removeService", svc);
    await flushPromises();
    expect(title()).toBe("Eliminar servicio");
    await close();

    await app.find('[aria-label="Ajustes"]').trigger("click");
    await flushPromises();
    expect(title()).toBe("Ajustes");
    await close();
    expect(app.findComponent(ModalDialog).exists()).toBe(false);
    vi.unstubAllGlobals();
  });
});

describe("language", () => {
  it("follows the system language when none is chosen", async () => {
    await start((b) => (b.systemLanguage = "en"));
    const AppSidebar = await component("AppSidebar");
    const sidebar = track(mount(AppSidebar));
    expect(sidebar.text()).toContain("Add service");
    expect(document.documentElement.lang).toBe("en");
    const { setLanguage } = await import("../../src/lib/i18n");
    setLanguage("es");
  });
});

describe("UpdateBar", () => {
  it("announces a new version, installs it or waits until later", async () => {
    await start((b) => (b.updates = { currentVersion: "0.1.0", supported: true, available: { version: "0.2.0" } }));
    const UpdateBar = await component("UpdateBar");
    const bar = track(mount(UpdateBar));
    expect(bar.text()).toContain("Portelo 0.2.0 está disponible.");
    await bar.findAll("button").find((b) => b.text() === "Instalar y reiniciar")!.trigger("click");
    await flush();
    expect(backend.callsTo("install_update")).toHaveLength(1);
    await bar.find('[aria-label="Más tarde"]').trigger("click");
    expect(bar.find("[data-update-bar]").exists()).toBe(false);
    // A newer version shows the bar again.
    backend.emit("update-available", { version: "0.3.0" });
    await flush();
    expect(bar.text()).toContain("Portelo 0.3.0 está disponible.");
  });

  it("tells a packaged copy how to update and opens the release page", async () => {
    const cases = [
      ["system", "Descarga el paquete nuevo", "Descargar"],
      ["flatpak", "flatpak update", "Ver novedades"],
      ["snap", "snap refresh portelo", "Ver novedades"],
    ] as const;
    for (const [pkg, how, action] of cases) {
      await start(
        (b) =>
          (b.updates = { currentVersion: "0.1.0", supported: false, checks: true, package: pkg, available: { version: "0.2.0" } }),
      );
      const UpdateBar = await component("UpdateBar");
      const bar = track(mount(UpdateBar));
      expect(bar.text()).toContain("Portelo 0.2.0 está disponible.");
      expect(bar.find("[data-update-how]").text()).toContain(how);
      expect(bar.findAll("button").some((b) => b.text() === "Instalar y reiniciar")).toBe(false);
      await bar.findAll("button").find((b) => b.text() === action)!.trigger("click");
      await flush();
      expect(backend.callsTo("open_release_page")).toHaveLength(1);
      expect(backend.callsTo("install_update")).toHaveLength(0);
    }
  });

  it("stays hidden without an update", async () => {
    const UpdateBar = await component("UpdateBar");
    expect(track(mount(UpdateBar)).find("[data-update-bar]").exists()).toBe(false);
  });
});


describe("notification hours", () => {
  async function open(workspace: unknown) {
    const WorkspaceDialog = await component("WorkspaceDialog");
    return track(mount(WorkspaceDialog, { props: { workspace }, attachTo: document.body }));
  }

  it("sets office hours on a workspace", async () => {
    const dialog = await open({ id: "w1", name: "Work" });
    expect(dialog.find('[data-field="hours-from"]').exists()).toBe(false);
    await dialog.find('[data-field="hours-enabled"]').setValue(true);
    // Monday to Friday is offered; add Saturday.
    expect(dialog.find('[aria-label="Viernes"]').attributes("aria-pressed")).toBe("true");
    await dialog.find('[aria-label="Sábado"]').trigger("click");
    await dialog.find('[data-field="hours-from"]').setValue("08:30");
    await dialog.find('[data-field="hours-to"]').setValue("15:00");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_workspace_hours")).toEqual([
      { id: "w1", hours: { days: [0, 1, 2, 3, 4, 5], from: 510, to: 900 } },
    ]);
    expect(dialog.emitted("close")).toHaveLength(1);
  });

  it("asks for a day and removes the hours when unticked", async () => {
    const workspace = { id: "w1", name: "Work", notificationHours: { days: [0], from: 540, to: 1080 } };
    const dialog = await open(workspace);
    await dialog.find('[aria-label="Lunes"]').trigger("click");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(dialog.find('[role="alert"]').text()).toBe("Elige al menos un día para el horario.");
    expect(backend.callsTo("set_workspace_hours")).toHaveLength(0);
    await dialog.find('[data-field="hours-enabled"]').setValue(false);
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_workspace_hours")).toEqual([{ id: "w1", hours: null }]);
  });

  it("leaves the hours alone when they did not change", async () => {
    const dialog = await open({ id: "w1", name: "Work" });
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("set_workspace_hours")).toHaveLength(0);
  });

  it("marks a workspace outside its hours in the sidebar", async () => {
    const tomorrow = (new Date().getDay() + 7) % 7; // Monday-based index of tomorrow
    await start((b) => (b.config.workspaces[1]!.notificationHours = { days: [tomorrow], from: 0, to: 0 }));
    const AppSidebar = await component("AppSidebar");
    const sidebar = track(mount(AppSidebar));
    expect(sidebar.find('[aria-label="Home"] [aria-label="Fuera de su horario: no avisa"]').exists()).toBe(true);
    expect(sidebar.find('[aria-label="Work"] [aria-label="Fuera de su horario: no avisa"]').exists()).toBe(false);
  });
});

describe("pomodoro", () => {
  async function sidebar() {
    const AppSidebar = await component("AppSidebar");
    return track(mount(AppSidebar, { attachTo: document.body }));
  }
  const item = (w: VueWrapper, text: string) => w.findAll('[role="menuitem"]').find((b) => b.text().includes(text));

  it("runs focus time, the break and stops", async () => {
    const bar = await sidebar();
    const button = () => bar.find('[data-action="focus"]');
    await button().trigger("click");
    await flush();
    expect(bar.find("[data-focus-status]").text()).toContain("25 min de concentración y 5 min de descanso");
    await item(bar, "Empezar a concentrarme")?.trigger("click");
    await flush();
    expect(backend.callsTo("start_focus")).toHaveLength(1);
    expect(button().text()).toMatch(/^(25:00|24:59)$/);

    await button().trigger("click");
    await item(bar, "Pasar al descanso")?.trigger("click");
    await flush();
    expect(backend.callsTo("end_focus_phase")).toEqual([{ stop: false }]);
    expect(store.state.focus?.phase).toBe("break");

    await button().trigger("click");
    await item(bar, "Terminar el descanso")?.trigger("click");
    await flush();
    expect(backend.callsTo("end_focus_phase")[1]).toEqual({ stop: true });
    expect(store.state.focus).toBeNull();
    expect(button().text()).toBe("");
  });

  it("follows the phases the backend moves on to", async () => {
    const bar = await sidebar();
    backend.emit("focus-changed", { phase: "break", minutes: 5, endsAt: Date.now() + 5 * 60_000 });
    await flush();
    expect(store.state.focus?.phase).toBe("break");
    backend.emit("focus-changed", null);
    await flush();
    expect(bar.find('[data-action="focus"]').text()).toBe("");
  });

  it("lets chosen services notify during focus time", async () => {
    const bar = await sidebar();
    await bar.find('[data-action="focus"]').trigger("click");
    expect(bar.text()).toContain("Durante la concentración no avisa ningún servicio");
    await bar.find('[aria-label="Opciones de B"]').trigger("click");
    await bar.find('[data-action="notify-during-focus"]').trigger("click");
    await flush();
    expect(backend.callsTo("set_notify_during_focus")).toEqual([{ id: "b", allowed: true }]);
    await bar.find('[data-action="focus"]').trigger("click");
    expect(bar.text()).toContain("Durante la concentración solo avisan: B.");
    await bar.find('[aria-label="Opciones de B"]').trigger("click");
    expect(bar.find('[data-action="notify-during-focus"]').attributes("aria-checked")).toBe("true");
  });

  it("stores the lengths in Settings", async () => {
    const SettingsDialog = await component("SettingsDialog");
    const dialog = track(mount(SettingsDialog, { attachTo: document.body }));
    await flush();
    await dialog.find('[data-field="focus-minutes"]').setValue(50);
    await dialog.find('[data-field="break-minutes"]').setValue(10);
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_settings")[0]).toMatchObject({ focusMinutes: 50, breakMinutes: 10 });
    expect(store.state.config?.focusMinutes).toBe(50);
  });
});

describe("reminders", () => {
  async function panel() {
    const RemindersDialog = await component("RemindersDialog");
    const dialog = track(mount(RemindersDialog, { attachTo: document.body }));
    await flush();
    return dialog;
  }

  it("adds reminders with and without a date", async () => {
    const dialog = await panel();
    expect(dialog.text()).toContain("No tienes recordatorios");
    await dialog.find('[data-field="reminder-text"]').setValue("Llamar a Ana");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("add_reminder")[0]).toEqual({
      input: { text: "Llamar a Ana", due: null, repeat: "never", serviceId: null },
    });
    expect(dialog.find('[data-group="undated"]').text()).toContain("Llamar a Ana");

    // Repeating needs a date first.
    expect(dialog.find('[data-field="reminder-repeat"]').attributes("disabled")).toBeDefined();
    await dialog.find('[data-field="reminder-text"]').setValue("Enviar email a Luis");
    await dialog.find('[data-field="reminder-due"]').setValue("2099-01-05T09:30");
    await dialog.find('[data-field="reminder-repeat"]').setValue("weekly");
    await dialog.find('[data-field="reminder-service"]').setValue("b");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("add_reminder")[1]).toEqual({
      input: { text: "Enviar email a Luis", due: new Date(2099, 0, 5, 9, 30).getTime(), repeat: "weekly", serviceId: "b" },
    });
    const later = dialog.find('[data-group="later"]');
    expect(later.text()).toContain("Enviar email a Luis");
    expect(later.text()).toContain("cada semana");
  });

  it("edits, completes, clears and deletes them", async () => {
    await start((b) => {
      b.config.reminders = [
        { id: "r1", text: "Llamar a Ana" },
        { id: "r2", text: "Revisar facturas" },
      ];
    });
    const dialog = await panel();
    await dialog.find('[data-reminder-id="r1"] button').trigger("click");
    expect((dialog.find('[data-field="reminder-text"]').element as HTMLInputElement).value).toBe("Llamar a Ana");
    await dialog.find('[data-field="reminder-text"]').setValue("Llamar a Ana mañana");
    await dialog.find("form").trigger("submit");
    await flush();
    expect(backend.callsTo("update_reminder")[0]).toMatchObject({ id: "r1", input: { text: "Llamar a Ana mañana" } });

    await dialog.find('[aria-label="Marcar «Llamar a Ana mañana» como hecho"]').trigger("change");
    await flush();
    expect(backend.callsTo("set_reminder_done")).toEqual([{ id: "r1", done: true }]);
    expect(dialog.find('[data-group="done"]').text()).toContain("Llamar a Ana mañana");
    await dialog.findAll("button").find((b) => b.text() === "Borrar los hechos")?.trigger("click");
    await flush();
    expect(backend.callsTo("clear_done_reminders")).toHaveLength(1);
    expect(dialog.find('[data-group="done"]').exists()).toBe(false);

    await dialog.find('[aria-label="Eliminar «Revisar facturas»"]').trigger("click");
    await flush();
    expect(backend.callsTo("delete_reminder")).toEqual([{ id: "r2" }]);
    expect(dialog.text()).toContain("No tienes recordatorios");
  });

  it("shows the due ones in a bar until done or snoozed", async () => {
    await start((b) => {
      b.config.reminders = [
        { id: "r1", text: "Llamar a Ana", due: 1, fired: true, serviceId: "b" },
        { id: "r2", text: "Enviar el informe", due: 2, fired: true },
      ];
    });
    const ReminderBar = await component("ReminderBar");
    const bar = track(mount(ReminderBar));
    expect(bar.findAll("[data-reminder]")).toHaveLength(2);
    const row = (text: string) => bar.findAll("[data-reminder]").find((r) => r.text().includes(text))!;
    await row("Llamar a Ana").findAll("button").find((b) => b.text() === "Abrir B")?.trigger("click");
    await flush();
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("b");
    await row("Llamar a Ana").findAll("button").find((b) => b.text() === "10 min más")?.trigger("click");
    await flush();
    expect(backend.callsTo("snooze_reminder")).toEqual([{ id: "r1", minutes: 10 }]);
    await row("Enviar el informe").findAll("button").find((b) => b.text() === "Hecho")?.trigger("click");
    await flush();
    expect(backend.callsTo("set_reminder_done")).toEqual([{ id: "r2", done: true }]);
    expect(bar.find("[data-reminder-bar]").exists()).toBe(false);
  });

  it("follows reminders that become due and opens a clicked one", async () => {
    const AppSidebar = await component("AppSidebar");
    const sidebar = track(mount(AppSidebar));
    const config = structuredClone(backend.config);
    config.reminders = [{ id: "r9", text: "Llamar a Ana", due: 1, fired: true, serviceId: "c" }];
    backend.emit("config-changed", config);
    await flush();
    expect(store.dueReminders.value.map((r) => r.id)).toEqual(["r9"]);
    expect(sidebar.find('[data-action="reminders"]').text()).toBe("1");
    backend.config.reminders = config.reminders;
    backend.emit("reminder-clicked", { id: "r9" });
    await flush();
    expect(backend.callsTo("show_service").at(-1)?.id).toBe("c");
    expect(store.state.remindersOpen).toBe(true);
    expect(store.state.highlightedReminder).toBe("r9");
    await sidebar.find('[data-action="reminders"]').trigger("click");
    expect(store.state.remindersOpen).toBe(true);
  });
});
