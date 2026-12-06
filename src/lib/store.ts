import { computed, reactive } from "vue";
import { api, onServiceIcon, onServiceStatus, onServiceTitle } from "./api";
import { catalogEntry } from "./catalog";
import { configWarningMessage, errorMessage } from "./messages";
import type { AppConfig, Bounds, Service, ServiceInput, ViewStatus } from "./types";

interface Notice {
  kind: "error" | "info";
  text: string;
}

const state = reactive({
  ready: false,
  config: null as AppConfig | null,
  views: {} as Record<string, ViewStatus>,
  titles: {} as Record<string, string>,
  /** Downloaded icons (data URLs) of services without a bundled logo. */
  icons: {} as Record<string, string>,
  /** Logos (data URLs) chosen by the user, by workspace id. */
  workspaceLogos: {} as Record<string, string>,
  notice: null as Notice | null,
  /** Content area in logical pixels; null until it has been measured. */
  bounds: null as Bounds | null,
  overlays: 0,
  /** Service whose webview is being created right now. */
  opening: null as string | null,
});

const workspaces = computed(() => state.config?.workspaces ?? []);
const selectedWorkspaceId = computed(() => state.config?.selectedWorkspaceId ?? null);
const selectedWorkspace = computed(
  () => workspaces.value.find((w) => w.id === selectedWorkspaceId.value) ?? null,
);
const workspaceServices = computed(() =>
  (state.config?.services ?? []).filter((s) => s.workspaceId === selectedWorkspaceId.value),
);
const activeServiceId = computed(() => {
  const ws = selectedWorkspaceId.value;
  if (!ws || !state.config) return null;
  const id = state.config.selectedServiceByWorkspace[ws];
  return workspaceServices.value.some((s) => s.id === id) ? (id ?? null) : null;
});
const activeService = computed<Service | null>(
  () => workspaceServices.value.find((s) => s.id === activeServiceId.value) ?? null,
);

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).replace(/^data:[^,]*,/, ""));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

function servicesOf(workspaceId: string): Service[] {
  return (state.config?.services ?? []).filter((s) => s.workspaceId === workspaceId);
}

function fail(error: unknown) {
  state.notice = { kind: "error", text: errorMessage(error) };
}

function currentBounds(): Bounds {
  return state.bounds ?? { x: 0, y: 0, width: 1, height: 1 };
}

/** Runs an action and turns failures into a notice instead of throwing. */
async function attempt<T>(action: () => Promise<T>): Promise<T | undefined> {
  try {
    return await action();
  } catch (error) {
    fail(error);
    return undefined;
  }
}

/** Services whose icon must come from their site (no bundled logo). */
function needsDownloadedIcon(service: Service): boolean {
  return !catalogEntry(service.catalogId)?.icon;
}

/** Downloads a service icon in the background; failures keep the initials. */
async function fetchIcon(service: Service) {
  if (!needsDownloadedIcon(service)) return;
  try {
    const page = catalogEntry(service.catalogId)?.iconPage ?? null;
    const icon = await api.fetchServiceIcon(service.id, page);
    if (icon) state.icons[service.id] = icon;
  } catch {
    // Unreachable site or no icon: the avatar falls back to initials.
  }
}

async function showService(id: string | null) {
  if (id && !state.views[id]) state.opening = id;
  try {
    state.config = await api.showService(id, currentBounds());
  } catch (error) {
    fail(error);
  } finally {
    state.opening = null;
  }
}

export const store = {
  state,
  workspaces,
  selectedWorkspace,
  selectedWorkspaceId,
  workspaceServices,
  activeServiceId,
  activeService,
  servicesOf,

  async init() {
    await onServiceStatus(({ serviceId, status }) => {
      if (status) state.views[serviceId] = status;
      else delete state.views[serviceId];
    });
    await onServiceTitle(({ serviceId, title }) => {
      state.titles[serviceId] = title;
    });
    await onServiceIcon(({ serviceId, icon }) => {
      state.icons[serviceId] = icon;
    });
    try {
      const initial = await api.getState();
      state.config = initial.config;
      state.views = initial.views;
      state.icons = initial.icons;
      state.workspaceLogos = initial.workspaceLogos;
      if (initial.loadWarning) {
        state.notice = { kind: "info", text: configWarningMessage(initial.loadWarning) };
      }
    } catch (error) {
      fail(error);
    }
    state.ready = true;
    // Fill in missing icons one by one, without blocking startup.
    void (async () => {
      for (const service of state.config?.services ?? []) {
        if (!state.icons[service.id]) await fetchIcon(service);
      }
    })();
  },

  /** Called once the content area has been measured: opens only the selected service. */
  async openInitialService() {
    await showService(activeServiceId.value);
  },

  async setBounds(bounds: Bounds) {
    const previous = state.bounds;
    state.bounds = bounds;
    if (!previous) return;
    await attempt(() => api.setContentBounds(bounds));
  },

  async pushOverlay() {
    state.overlays += 1;
    if (state.overlays === 1) await attempt(() => api.setOverlayOpen(true));
  },

  async popOverlay() {
    // An unbalanced pop must not toggle the webview again.
    if (state.overlays === 0) return;
    state.overlays -= 1;
    if (state.overlays === 0) await attempt(() => api.setOverlayOpen(false));
  },

  dismissNotice() {
    state.notice = null;
  },

  async selectWorkspace(id: string) {
    const config = await attempt(() => api.selectWorkspace(id));
    if (!config) return;
    state.config = config;
    await showService(activeServiceId.value);
  },

  /** Creates a workspace and returns its id. */
  async createWorkspace(name: string): Promise<string | null> {
    state.config = await api.createWorkspace(name);
    await showService(null);
    return state.config.selectedWorkspaceId;
  },

  /** Stores `file` as the logo of a workspace (checked again in Rust). */
  async setWorkspaceLogo(id: string, file: File) {
    state.workspaceLogos[id] = await api.setWorkspaceLogo(id, await fileToBase64(file));
  },

  async removeWorkspaceLogo(id: string) {
    await api.removeWorkspaceLogo(id);
    delete state.workspaceLogos[id];
  },

  async renameWorkspace(id: string, name: string) {
    state.config = await api.renameWorkspace(id, name);
  },

  /** Deletes a workspace, moving its services to `moveTo` or deleting them. */
  async deleteWorkspace(id: string, moveTo: string | null) {
    state.config = await api.deleteWorkspace(id, moveTo);
    delete state.workspaceLogos[id];
    await showService(activeServiceId.value);
  },

  selectService: showService,

  async addService(input: ServiceInput) {
    const service = await api.addService(input);
    await showService(service.id);
    void fetchIcon(service);
  },

  async updateService(id: string, input: ServiceInput) {
    const previousUrl = state.config?.services.find((s) => s.id === id)?.url;
    state.config = await api.updateService(id, input);
    const updated = state.config.services.find((s) => s.id === id);
    if (updated && updated.url !== previousUrl) void fetchIcon(updated);
    // A service moved away from the visible workspace must not stay on screen.
    if (!workspaceServices.value.some((s) => s.id === id) || activeServiceId.value === null) {
      await showService(activeServiceId.value);
    }
  },

  async moveService(id: string, offset: number) {
    const ids = workspaceServices.value.map((s) => s.id);
    const from = ids.indexOf(id);
    const to = from + offset;
    if (from < 0 || to < 0 || to >= ids.length) return;
    ids.splice(to, 0, ...ids.splice(from, 1));
    await this.reorder(ids);
  },

  async reorder(orderedIds: string[]) {
    const ws = selectedWorkspaceId.value;
    if (!ws) return;
    const config = await attempt(() => api.reorderServices(ws, orderedIds));
    if (config) state.config = config;
  },

  async deleteService(id: string) {
    const wasActive = activeServiceId.value === id;
    state.config = await api.deleteService(id);
    delete state.titles[id];
    delete state.icons[id];
    if (wasActive) await showService(null);
  },

  async reload(id: string) {
    await attempt(() => api.reloadService(id));
  },

  async retry(id: string) {
    await attempt(() => api.retryService(id, currentBounds()));
  },

  async unload(id: string) {
    await attempt(() => api.unloadService(id));
  },

  async openInBrowser(id: string) {
    await attempt(() => api.openServiceInBrowser(id));
  },
};
