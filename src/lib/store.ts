import { computed, reactive, watch } from "vue";
import {
  api,
  onConfigChanged,
  onDoNotDisturbChanged,
  onFocusChanged,
  onDownload,
  onFindResult,
  onNotificationClicked,
  onOpenInService,
  onPermissionRequest,
  onPermissionRequestDone,
  onMcpApproval,
  onMcpApprovalDone,
  onReminderClicked,
  onServiceNavigation,
  onServiceIcon,
  onServiceStatus,
  onServiceTitle,
  onShortcut,
  onTraySelectWorkspace,
  onUpdateAvailable,
} from "./api";
import { catalogEntry } from "./catalog";
import { configWarningMessage, errorMessage } from "./messages";
import type { ShortcutAction } from "./shortcuts";
import { setLanguage } from "./i18n";
import { applyTheme } from "./theme";
import type {
  AiAccess,
  AiProviderInput,
  AppConfig,
  AppState,
  Bounds,
  Download,
  FocusStatus,
  ImportSummary,
  LockStatus,
  MediaPermission,
  NavigationState,
  NotificationHours,
  McpApproval,
  PermissionPrompt,
  ReminderInput,
  Service,
  ServiceInput,
  Language,
  Settings,
  UpdateStatus,
  ViewStatus,
  ZoomStep,
} from "./types";
import { hoursAllow } from "./schedule";
import { unreadFromTitle } from "./unread";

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
  /** Icons chosen by the user, by service id. */
  customIcons: {} as Record<string, string>,
  /** Desktop language, used while the config chooses none. */
  systemLanguage: "es" as Language,
  updates: { currentVersion: "", supported: false } as UpdateStatus,
  /** The user closed the bar announcing this version. */
  dismissedUpdate: null as string | null,
  installingUpdate: false,
  /** The quick switcher (Ctrl+K) is open. */
  quickSwitch: false,
  /** What is being dragged, shared by the rail and the service list. */
  drag: null as { kind: "service" | "workspace"; id: string } | null,
  notice: null as Notice | null,
  /** Content area in logical pixels; null until it has been measured. */
  bounds: null as Bounds | null,
  overlays: 0,
  /** Service whose webview is being created right now. */
  opening: null as string | null,
  /** Downloads of this session, oldest first. */
  downloads: [] as Download[],
  /** Microphone and camera requests waiting for an answer, oldest first. */
  permissionPrompts: [] as PermissionPrompt[],
  /** Actions of outside agents waiting for an answer, oldest first. */
  mcpApprovals: [] as McpApproval[],
  /** Back and forward availability of loaded services (Linux only). */
  navigation: {} as Record<string, NavigationState>,
  /** Downloads hidden from the downloads bar. */
  dismissedDownloads: [] as number[],
  /** The pomodoro in progress, if any. */
  focus: null as FocusStatus | null,
  /** Whether a password is set, and whether Portelo is locked. */
  lock: { enabled: false, locked: false } as LockStatus,
  /** The current time, updated every second for countdowns and hours. */
  now: Date.now(),
  /** The reminders panel is open. */
  remindersOpen: false,
  /** The AI assistant panel is open. */
  assistantOpen: false,
  /** Reminder to show highlighted when the panel opens. */
  highlightedReminder: null as string | null,
  /** Find in page of the active service. */
  find: {
    open: false,
    query: "",
    /** Matches of the current query; null while nothing was searched. */
    matches: null as number | null,
    /** Incremented to ask the find field to take the focus. */
    focusRequest: 0,
  },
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

const unreadByService = computed(() => {
  const counts: Record<string, number> = {};
  for (const service of state.config?.services ?? []) {
    if (service.disabled) continue;
    const count = unreadFromTitle(state.titles[service.id]);
    if (count > 0) counts[service.id] = count;
  }
  return counts;
});
/** Reminders waiting for the user: their time came. */
const dueReminders = computed(() => (state.config?.reminders ?? []).filter((r) => r.fired && !r.done));

/** Whether a workspace's hours silence its services right now. */
function outsideHours(workspaceId: string): boolean {
  const hours = state.config?.workspaces.find((w) => w.id === workspaceId)?.notificationHours;
  return !!hours && !hoursAllow(hours, new Date(state.now));
}

const totalUnread = computed(() => Object.values(unreadByService.value).reduce((a, b) => a + b, 0));
/** Downloads shown in the downloads bar, newest first. */
const visibleDownloads = computed(() =>
  state.downloads.filter((d) => !state.dismissedDownloads.includes(d.id)).reverse(),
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

/** Fills in missing icons one by one, without blocking anything. */
async function fetchMissingIcons() {
  for (const service of state.config?.services ?? []) {
    if (!state.icons[service.id]) await fetchIcon(service);
  }
}

/** Takes the configuration and the images the backend reports. */
function applyState(next: AppState) {
  state.config = next.config;
  state.views = next.views;
  state.icons = next.icons;
  state.workspaceLogos = next.workspaceLogos;
  state.customIcons = next.customIcons ?? {};
  state.systemLanguage = next.systemLanguage ?? "es";
  if (next.updates) state.updates = next.updates;
  state.focus = next.focus ?? null;
  if (next.lock) state.lock = next.lock;
}

function upsertDownload(download: Download) {
  const index = state.downloads.findIndex((d) => d.id === download.id);
  if (index >= 0) state.downloads[index] = download;
  else state.downloads.push(download);
}

function resetFind() {
  state.find.open = false;
  state.find.query = "";
  state.find.matches = null;
}

async function showService(id: string | null) {
  // Nothing of a service shows while locked; unlocking shows it.
  if (state.lock.locked) return;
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
  dueReminders,
  outsideHours,
  totalUnread,
  visibleDownloads,

  unreadOf(serviceId: string): number {
    return unreadByService.value[serviceId] ?? 0;
  },

  unreadOfWorkspace(workspaceId: string): number {
    return servicesOf(workspaceId).reduce((sum, s) => sum + (unreadByService.value[s.id] ?? 0), 0);
  },

  async init() {
    await onShortcut((action) => void store.runShortcut(action as ShortcutAction));
    await onDownload(upsertDownload);
    await onFindResult(({ serviceId, matches }) => {
      if (state.find.open && serviceId === activeServiceId.value) state.find.matches = matches;
    });
    await onTraySelectWorkspace((id) => void store.selectWorkspace(id));
    await onNotificationClicked((serviceId) => void store.openFromNotification(serviceId));
    await onPermissionRequest((prompt) => {
      if (!state.permissionPrompts.some((p) => p.id === prompt.id)) state.permissionPrompts.push(prompt);
    });
    await onPermissionRequestDone((id) => {
      state.permissionPrompts = state.permissionPrompts.filter((p) => p.id !== id);
    });
    await onMcpApproval((approval) => {
      if (!state.mcpApprovals.some((a) => a.id === approval.id)) state.mcpApprovals.push(approval);
    });
    await onMcpApprovalDone((id) => {
      state.mcpApprovals = state.mcpApprovals.filter((a) => a.id !== id);
    });
    await onServiceNavigation(({ serviceId, canGoBack, canGoForward }) => {
      state.navigation[serviceId] = { canGoBack, canGoForward };
    });
    await onOpenInService(({ serviceId, url }) => void store.openInService(serviceId, url));
    await onUpdateAvailable((update) => {
      state.updates.available = update;
    });
    await onFocusChanged((status) => {
      state.now = Date.now();
      state.focus = status;
    });
    await onConfigChanged((config) => {
      state.config = config;
    });
    await onReminderClicked((id) => void store.openReminder(id));
    await onDoNotDisturbChanged((enabled) => {
      if (state.config) state.config.doNotDisturb = enabled;
    });
    await onServiceStatus(({ serviceId, status }) => {
      if (status) state.views[serviceId] = status;
      else {
        delete state.views[serviceId];
        delete state.navigation[serviceId];
      }
    });
    await onServiceTitle(({ serviceId, title }) => {
      state.titles[serviceId] = title;
    });
    await onServiceIcon(({ serviceId, icon }) => {
      state.icons[serviceId] = icon;
    });
    try {
      const initial = await api.getState();
      applyState(initial);
      state.downloads = initial.downloads ?? [];
      state.permissionPrompts = initial.permissionPrompts ?? [];
      state.mcpApprovals = initial.mcpApprovals ?? [];
      if (initial.loadWarning) {
        state.notice = { kind: "info", text: configWarningMessage(initial.loadWarning) };
      }
    } catch (error) {
      fail(error);
    }
    state.ready = true;
    setInterval(() => {
      state.now = Date.now();
    }, 1000);
    watch(totalUnread, (count) => void api.setUnreadCount(count).catch(() => undefined), {
      immediate: true,
    });
    watch(() => state.config?.theme, applyTheme, { immediate: true });
    watch(() => state.config?.language ?? state.systemLanguage, setLanguage, { immediate: true });
    // The find bar belongs to one service: switching closes it.
    watch(activeServiceId, () => {
      if (state.find.open) resetFind();
    });
    void fetchMissingIcons();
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
    const config = await api.deleteWorkspace(id, moveTo);
    state.config = config;
    delete state.workspaceLogos[id];
    for (const serviceId of Object.keys(state.customIcons)) {
      if (!config.services.some((s) => s.id === serviceId)) delete state.customIcons[serviceId];
    }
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

  /** Moves a workspace up (-1) or down (1) in the rail. */
  async moveWorkspace(id: string, offset: number) {
    const ids = workspaces.value.map((w) => w.id);
    const from = ids.indexOf(id);
    const to = from + offset;
    if (from < 0 || to < 0 || to >= ids.length) return;
    ids.splice(to, 0, ...ids.splice(from, 1));
    await store.reorderWorkspaces(ids);
  },

  async reorderWorkspaces(orderedIds: string[]) {
    const config = await attempt(() => api.reorderWorkspaces(orderedIds));
    if (config) state.config = config;
  },

  /**
   * Moves a service to another workspace, keeping its session: at the end,
   * or just before `beforeId` when it is dropped on a service there.
   */
  async moveServiceToWorkspace(id: string, workspaceId: string, beforeId?: string) {
    const service = state.config?.services.find((s) => s.id === id);
    if (!service || service.workspaceId === workspaceId) return;
    const wasActive = activeServiceId.value === id;
    const config = await attempt(() => api.moveServiceToWorkspace(id, workspaceId));
    if (!config) return;
    state.config = config;
    if (beforeId) {
      const ids = servicesOf(workspaceId).map((s) => s.id).filter((s) => s !== id);
      const at = ids.indexOf(beforeId);
      if (at >= 0) {
        ids.splice(at, 0, id);
        await store.reorder(ids, workspaceId);
      }
    }
    // The service on screen stays on screen, now in its new workspace.
    if (wasActive) await showService(id);
  },

  /** Moves a service up (-1) or down (1) within its workspace. */
  async moveService(id: string, offset: number) {
    const workspaceId = state.config?.services.find((s) => s.id === id)?.workspaceId;
    if (!workspaceId) return;
    const ids = servicesOf(workspaceId).map((s) => s.id);
    const from = ids.indexOf(id);
    const to = from + offset;
    if (from < 0 || to < 0 || to >= ids.length) return;
    ids.splice(to, 0, ...ids.splice(from, 1));
    await this.reorder(ids, workspaceId);
  },

  async reorder(orderedIds: string[], workspaceId: string | null = selectedWorkspaceId.value) {
    const ws = workspaceId;
    if (!ws) return;
    const config = await attempt(() => api.reorderServices(ws, orderedIds));
    if (config) state.config = config;
  },

  async deleteService(id: string) {
    const wasActive = activeServiceId.value === id;
    state.config = await api.deleteService(id);
    delete state.titles[id];
    delete state.icons[id];
    delete state.customIcons[id];
    if (wasActive) await showService(null);
  },

  async reload(id: string) {
    await attempt(() => api.reloadService(id));
  },

  async retry(id: string) {
    await attempt(() => api.retryService(id, currentBounds()));
  },

  /** Adds a copy of a service after it, named like a second account ("Slack 2"), and shows it. */
  async duplicateService(id: string) {
    const original = state.config?.services.find((s) => s.id === id);
    if (!original) return;
    const taken = new Set(servicesOf(original.workspaceId).map((s) => s.name.toLowerCase()));
    const base = original.name.replace(/ \d+$/, "");
    let n = 2;
    while (taken.has(`${base} ${n}`.toLowerCase())) n += 1;
    const copy = await attempt(() => api.duplicateService(id, `${base} ${n}`));
    if (!copy) return;
    // The backend copied the icons too.
    if (state.icons[id]) state.icons[copy.id] = state.icons[id];
    if (state.customIcons[id]) state.customIcons[copy.id] = state.customIcons[id];
    await showService(copy.id);
  },

  /**
   * Clears what a service stored (it signs out) and opens it again, showing
   * it first if it is not loaded. Throws so the dialog can show why.
   */
  async clearServiceData(id: string) {
    if (!state.views[id]) await showService(id);
    await api.clearServiceData(id);
  },

  async setCustomCode(id: string, css: string, js: string) {
    state.config = await api.setServiceCustomCode(id, css, js);
  },

  async setMcpShared(id: string, shared: boolean) {
    await attempt(async () => (state.config = await api.setServiceMcpShared(id, shared)));
  },

  /** Turns the agent server on or off; throws so the panel can show why. */
  async setMcpSettings(enabled: boolean, port: number) {
    state.config = await api.setMcpSettings(enabled, port);
  },

  /** Allows or denies an outside agent's action; it goes away either way. */
  async answerMcpApproval(id: number, allow: boolean) {
    state.mcpApprovals = state.mcpApprovals.filter((a) => a.id !== id);
    // It may have waited too long and been denied already.
    await api.answerMcpApproval(id, allow).catch(() => undefined);
  },

  async setAiAccess(id: string, access: AiAccess) {
    await attempt(async () => (state.config = await api.setServiceAiAccess(id, access)));
  },

  /** Throws so the panel can show why. */
  async setAiInstructions(id: string, instructions: string) {
    state.config = await api.setServiceAiInstructions(id, instructions);
  },

  /** Throws so the provider form can show why. */
  async saveAiProvider(id: string | null, provider: AiProviderInput, apiKey: string | null) {
    state.config = await api.saveAiProvider(id, provider, apiKey);
  },

  async deleteAiProvider(id: string) {
    await attempt(async () => (state.config = await api.deleteAiProvider(id)));
  },

  async selectAiProvider(id: string, model: string | null = null) {
    await attempt(async () => (state.config = await api.selectAiProvider(id, model)));
  },

  /** Sets or changes the lock password; throws so the form can show why. */
  async setLockPassword(current: string | null, password: string) {
    state.lock = await api.setLockPassword(current, password);
  },

  async removeLockPassword(current: string) {
    state.lock = await api.removeLockPassword(current);
  },

  async lock() {
    const status = await attempt(() => api.lockApp());
    if (status) {
      state.lock = status;
      state.quickSwitch = false;
      state.remindersOpen = false;
      resetFind();
    }
  },

  /** Throws on a wrong password, for the lock screen to say so. */
  async unlock(password: string) {
    state.lock = await api.unlockApp(password);
    await showService(activeServiceId.value);
  },

  async unload(id: string) {
    await attempt(() => api.unloadService(id));
  },

  async openInBrowser(id: string) {
    await attempt(() => api.openServiceInBrowser(id));
  },

  /** Runs a keyboard shortcut, from the UI or forwarded from a service. */
  async runShortcut(action: ShortcutAction): Promise<void> {
    // Dialogs keep the keyboard to themselves, and the lock screen everything.
    if (state.overlays > 0 || state.lock.locked) return;
    const workspace = /^workspace:(\d)$/.exec(action);
    if (workspace) {
      const target = workspaces.value[Number(workspace[1]) - 1];
      if (target && target.id !== selectedWorkspaceId.value) await store.selectWorkspace(target.id);
      return;
    }
    switch (action) {
      case "quick-switch":
        state.quickSwitch = true;
        return;
      case "assistant":
        state.assistantOpen = !state.assistantOpen;
        return;
      case "next-service":
        return store.cycleService(1);
      case "previous-service":
        return store.cycleService(-1);
    }
    const service = activeService.value;
    if (!service) return;
    switch (action) {
      case "reload":
        if (state.views[service.id]) await store.reload(service.id);
        return;
      case "find":
        store.openFind();
        return;
      case "zoom-in":
        return store.zoom(service.id, "in");
      case "zoom-out":
        return store.zoom(service.id, "out");
      case "zoom-reset":
        return store.zoom(service.id, "reset");
      case "back":
        return store.goBack(service.id);
      case "forward":
        return store.goForward(service.id);
    }
  },

  async goBack(id: string): Promise<void> {
    if (state.views[id]) await attempt(() => api.goBack(id));
  },

  async goForward(id: string): Promise<void> {
    if (state.views[id]) await attempt(() => api.goForward(id));
  },

  /** A notification was clicked: show its service, whatever the workspace. */
  async openFromNotification(serviceId: string) {
    if (state.config?.services.some((s) => s.id === serviceId)) await showService(serviceId);
  },

  async setMuted(id: string, muted: boolean) {
    const config = await attempt(() => api.setServiceMuted(id, muted));
    if (config) state.config = config;
  },

  async setDoNotDisturb(enabled: boolean) {
    const config = await attempt(() => api.setDoNotDisturb(enabled));
    if (config) state.config = config;
  },

  /** Throws, so the service form can show the error. */
  async setServiceIcon(id: string, file: File) {
    state.customIcons[id] = await api.setServiceIcon(id, await fileToBase64(file));
  },

  async removeServiceIcon(id: string) {
    await api.removeServiceIcon(id);
    delete state.customIcons[id];
  },

  async setKeepLoaded(id: string, keep: boolean) {
    const config = await attempt(() => api.setKeepLoaded(id, keep));
    if (config) state.config = config;
  },

  /** Throws, so the settings form can show the error. */
  async updateSettings(settings: Settings) {
    state.config = await api.updateSettings(settings);
  },

  async setAudioMuted(id: string, muted: boolean) {
    const config = await attempt(() => api.setServiceAudioMuted(id, muted));
    if (config) state.config = config;
  },

  /** Disables a service (unloading it) or enables and opens it again. */
  async setDisabled(id: string, disabled: boolean) {
    const config = await attempt(() => api.setServiceDisabled(id, disabled));
    if (!config) return;
    state.config = config;
    if (disabled) delete state.titles[id];
    else if (activeServiceId.value === id) await showService(id);
  },

  /** Sets the proxy and user agent of a service (empty: the defaults). Throws, so the form can show why. */
  async setNetwork(id: string, proxy: string, userAgent: string) {
    state.config = await api.setServiceNetwork(id, proxy, userAgent);
  },

  /** Trusts the certificate a service was rejected for, and loads it again. */
  async trustCertificate(id: string, host: string, fingerprint: string) {
    const config = await attempt(() => api.trustCertificate(id, host, fingerprint));
    if (config) state.config = config;
  },

  async removeTrustedCertificate(id: string, host: string) {
    const config = await attempt(() => api.removeTrustedCertificate(id, host));
    if (config) state.config = config;
  },

  /** Looks for a new version now. Throws, so Settings can show why. */
  async checkForUpdates() {
    const update = await api.checkForUpdates();
    if (update) state.updates.available = update;
    else delete state.updates.available;
    return update;
  },

  /** Installs the new version; Portelo restarts when it is done. */
  async openReleasePage() {
    await attempt(() => api.openReleasePage());
  },

  async installUpdate() {
    state.installingUpdate = true;
    await attempt(() => api.installUpdate());
    state.installingUpdate = false;
  },

  /** Saves the configuration to the downloads folder. Throws, so Settings can show why. */
  exportConfig(): Promise<string> {
    return api.exportConfig();
  },

  /** What importing `content` would add. Throws when it is not a valid export. */
  previewImport(content: string): Promise<ImportSummary> {
    return api.previewConfigImport(content);
  },

  /**
   * Adds the workspaces and services of an export and, if asked, applies its
   * settings (keeping those of this computer) and keeps the options that lower
   * a protection (certificates, devices, proxies). Throws, so Settings can show why.
   */
  async importConfig(content: string, applySettings: boolean, keepSensitive: boolean): Promise<ImportSummary> {
    const summary = await api.importConfig(content, keepSensitive);
    const config = state.config;
    if (applySettings && summary.settings && config) {
      await store.updateSettings({
        ...summary.settings,
        launchAtLogin: config.launchAtLogin ?? false,
        checkUpdates: config.checkUpdates ?? true,
        focusMinutes: config.focusMinutes ?? 25,
        breakMinutes: config.breakMinutes ?? 5,
      });
    }
    applyState(await api.getState());
    void fetchMissingIcons();
    return summary;
  },

  dismissUpdate() {
    state.dismissedUpdate = state.updates.available?.version ?? null;
  },

  /** Shows a service at a page of its site (a link routed from another service). */
  async openInService(id: string, url: string) {
    const service = state.config?.services.find((s) => s.id === id);
    if (!service || service.disabled) return;
    await showService(id);
    await attempt(() => api.navigateService(id, url));
  },

  closeQuickSwitch() {
    state.quickSwitch = false;
  },

  /** Unloads every hidden service now; returns how many. */
  async unloadIdleNow(): Promise<number> {
    return (await attempt(() => api.unloadIdleNow())) ?? 0;
  },

  /** Throws, so the service form can show the error. */
  async setMediaPermission(id: string, permission: MediaPermission) {
    state.config = await api.setMediaPermission(id, permission);
  },

  /** Answers a microphone or camera request; `remember` stores the answer for the service. */
  async answerPermission(id: number, allow: boolean, remember: boolean) {
    const prompt = state.permissionPrompts.find((p) => p.id === id);
    const config = await attempt(() => api.answerPermissionRequest(id, allow, remember));
    // Answered (or already gone): the prompt goes away either way.
    state.permissionPrompts = state.permissionPrompts.filter(
      (p) => p.id !== id && !(remember && config && p.serviceId === prompt?.serviceId),
    );
    if (config) state.config = config;
  },

  /** Selects the next (1) or previous (-1) service of the workspace, wrapping around. */
  async cycleService(offset: number): Promise<void> {
    const services = workspaceServices.value.filter((s) => !s.disabled || s.id === activeServiceId.value);
    if (services.length === 0) return;
    const current = services.findIndex((s) => s.id === activeServiceId.value);
    const next = services[(Math.max(current, 0) + offset + services.length) % services.length];
    if (next && (current < 0 || next.id !== activeServiceId.value)) await showService(next.id);
  },

  async zoom(id: string, step: ZoomStep): Promise<void> {
    const config = await attempt(() => api.zoomService(id, step));
    if (config) state.config = config;
  },

  openFind() {
    const service = activeService.value;
    if (!service || state.views[service.id]?.state !== "loaded") return;
    state.find.open = true;
    state.find.focusRequest += 1;
  },

  /** Searches `query`; `again` moves to the next (or previous) match. */
  async find(query: string, backwards = false, again = false) {
    const id = activeServiceId.value;
    if (!id) return;
    state.find.query = query;
    if (!query) state.find.matches = null;
    await attempt(() => api.findInService(id, query, backwards, again));
  },

  async closeFind() {
    const id = activeServiceId.value;
    resetFind();
    if (id && state.views[id]) await attempt(() => api.stopFind(id));
  },

  async openDownload(id: number) {
    await attempt(() => api.openDownload(id));
  },

  async showDownloadInFolder(id: number) {
    await attempt(() => api.showDownloadInFolder(id));
  },

  dismissDownload(id: number) {
    state.dismissedDownloads.push(id);
  },

  /** Hides every finished download from the bar. */
  async setWorkspaceHours(id: string, hours: NotificationHours | null) {
    state.config = await api.setWorkspaceHours(id, hours);
  },

  async setNotifyDuringFocus(id: string, allowed: boolean) {
    const config = await attempt(() => api.setNotifyDuringFocus(id, allowed));
    if (config) state.config = config;
  },

  async startFocus() {
    const status = await attempt(() => api.startFocus());
    state.now = Date.now();
    if (status) state.focus = status;
  },

  /** Ends the current phase (focus goes on to the break), or the pomodoro with `stop`. */
  async endFocusPhase(stop: boolean) {
    const status = await attempt(() => api.endFocusPhase(stop));
    state.now = Date.now();
    if (status !== undefined) state.focus = status;
  },

  async addReminder(input: ReminderInput) {
    state.config = await api.addReminder(input);
  },

  async updateReminder(id: string, input: ReminderInput) {
    state.config = await api.updateReminder(id, input);
  },

  async deleteReminder(id: string) {
    const config = await attempt(() => api.deleteReminder(id));
    if (config) state.config = config;
  },

  async setReminderDone(id: string, done: boolean) {
    const config = await attempt(() => api.setReminderDone(id, done));
    if (config) state.config = config;
  },

  async snoozeReminder(id: string, minutes: number) {
    const config = await attempt(() => api.snoozeReminder(id, minutes));
    if (config) state.config = config;
  },

  async clearDoneReminders() {
    const config = await attempt(() => api.clearDoneReminders());
    if (config) state.config = config;
  },

  /** A reminder's notification was clicked: show its service, if it has one, and the reminder. */
  async openReminder(id: string) {
    const reminder = state.config?.reminders?.find((r) => r.id === id);
    if (!reminder) return;
    if (reminder.serviceId) await showService(reminder.serviceId);
    state.highlightedReminder = id;
    state.remindersOpen = true;
  },

  async clearDownloads() {
    const downloads = await attempt(() => api.clearDownloads());
    if (downloads) {
      state.downloads = downloads;
      state.dismissedDownloads = [];
    }
  },
};
