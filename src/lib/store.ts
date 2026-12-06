import { computed, reactive } from "vue";
import { api, onServiceStatus, onServiceTitle } from "./api";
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
    try {
      const initial = await api.getState();
      state.config = initial.config;
      state.views = initial.views;
      if (initial.loadWarning) {
        state.notice = { kind: "info", text: configWarningMessage(initial.loadWarning) };
      }
    } catch (error) {
      fail(error);
    }
    state.ready = true;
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
    state.overlays = Math.max(0, state.overlays - 1);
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

  async createWorkspace(name: string) {
    state.config = await api.createWorkspace(name);
    await showService(null);
  },

  async renameWorkspace(id: string, name: string) {
    state.config = await api.renameWorkspace(id, name);
  },

  /** Deletes a workspace, moving its services to `moveTo` or deleting them. */
  async deleteWorkspace(id: string, moveTo: string | null) {
    state.config = await api.deleteWorkspace(id, moveTo);
    await showService(activeServiceId.value);
  },

  selectService: showService,

  async addService(input: ServiceInput) {
    const service = await api.addService(input);
    await showService(service.id);
  },

  async updateService(id: string, input: ServiceInput) {
    state.config = await api.updateService(id, input);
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
