/**
 * In-memory stand-in for the Rust commands, used to test the store and the
 * components without Tauri. It mimics the backend's observable behaviour,
 * not its validation rules (those are tested in Rust).
 */
import { vi } from "vitest";
import type {
  AppConfig,
  Download,
  FocusStatus,
  PermissionPrompt,
  Reminder,
  Service,
  UpdateInfo,
  UpdateStatus,
  ViewStatus,
} from "../../src/lib/types";

export interface FakeBackend {
  config: AppConfig;
  views: Record<string, ViewStatus>;
  icons: Record<string, string>;
  workspaceLogos: Record<string, string>;
  customIcons: Record<string, string>;
  systemLanguage: "es" | "en";
  updates: UpdateStatus;
  /** What `check_for_updates` finds. */
  nextUpdate: UpdateInfo | null;
  /** Hidden services that `unload_idle_now` reports as unloaded. */
  idleUnloaded: number;
  /** What `get_memory_usage` returns; null where it cannot be measured. */
  memoryUsage: { totalBytes: number; processes: number } | null;
  downloads: Download[];
  permissionPrompts: PermissionPrompt[];
  loadWarning: string | null;
  /** The pomodoro in progress. */
  focus: FocusStatus | null;
  /** The lock password (null: none set) and whether Portelo is locked. */
  lockPassword: string | null;
  locked: boolean;
  /** Commands that must fail, with the error they reject with. */
  failures: Record<string, { code: string; message: string }>;
  calls: { command: string; args: Record<string, unknown> | undefined }[];
  listeners: Record<string, (event: { payload: unknown }) => void>;
  invoke: ReturnType<typeof vi.fn>;
  listen: ReturnType<typeof vi.fn>;
  emit(event: string, payload: unknown): void;
  callsTo(command: string): (Record<string, unknown> | undefined)[];
}

let nextId = 1;
const newId = (prefix: string) => `${prefix}-${nextId++}`;

export function service(id: string, workspaceId: string, extra: Partial<Service> = {}): Service {
  return { id, name: id.toUpperCase(), url: `https://${id}.example.com/`, workspaceId, ...extra };
}

export function createFakeBackend(config?: Partial<AppConfig>): FakeBackend {
  const backend: FakeBackend = {
    config: {
      version: 1,
      workspaces: [
        { id: "w1", name: "Work" },
        { id: "w2", name: "Home" },
      ],
      services: [service("a", "w1"), service("b", "w1"), service("c", "w2")],
      selectedWorkspaceId: "w1",
      selectedServiceByWorkspace: { w1: "a" },
      ...config,
    },
    views: {},
    icons: {},
    workspaceLogos: {},
    customIcons: {},
    systemLanguage: "es",
    updates: { currentVersion: "0.1.0", supported: false },
    nextUpdate: null,
    idleUnloaded: 0,
    memoryUsage: { totalBytes: 512 * 1024 * 1024, processes: 3 },
    downloads: [],
    permissionPrompts: [],
    loadWarning: null,
    focus: null,
    lockPassword: null,
    locked: false,
    failures: {},
    calls: [],
    listeners: {},
    invoke: vi.fn(),
    listen: vi.fn(),
    emit(event, payload) {
      backend.listeners[event]?.({ payload });
    },
    callsTo(command) {
      return backend.calls.filter((c) => c.command === command).map((c) => c.args);
    },
  };

  const snapshot = () => structuredClone(backend.config);
  const lockStatus = () => ({ enabled: backend.lockPassword !== null, locked: backend.locked });
  const checkPassword = (password: unknown) => {
    if (password !== backend.lockPassword) throw { code: "lock_wrong_password", message: "" };
  };
  /** Adds an export's workspaces (joining those of the same name) and services to `into`. */
  const importExport = (content: string, into: AppConfig) => {
    let file: { format?: string; workspaces?: { name: string; services?: { name: string; url: string; mediaPermission?: string }[] }[]; settings?: unknown };
    try {
      file = JSON.parse(content);
    } catch {
      throw { code: "import_invalid", message: "not JSON" };
    }
    if (file.format !== "portelo-config") throw { code: "import_invalid", message: "not an export" };
    const summary = { workspaces: 0, services: 0, skipped: 0, sensitive: [] as unknown[], settings: file.settings ?? null };
    for (const imported of file.workspaces ?? []) {
      let workspace = into.workspaces.find((w) => w.name.toLowerCase() === imported.name.toLowerCase());
      if (!workspace) {
        workspace = { id: newId("w"), name: imported.name };
        into.workspaces.push(workspace);
        summary.workspaces++;
      }
      for (const s of imported.services ?? []) {
        if (into.services.some((x) => x.workspaceId === workspace.id && x.url === s.url && x.name === s.name)) {
          summary.skipped++;
          continue;
        }
        if (s.mediaPermission === "allow") summary.sensitive.push({ kind: "media", service: s.name, origin: new URL(s.url).origin });
        into.services.push(service(newId("s"), workspace.id, { name: s.name, url: s.url }));
        summary.services++;
      }
    }
    return summary;
  };
  const c = () => backend.config;

  const handlers: Record<string, (args: Record<string, any>) => unknown> = {
    get_state: () => ({
      config: snapshot(),
      views: { ...backend.views },
      icons: { ...backend.icons },
      workspaceLogos: { ...backend.workspaceLogos },
      customIcons: { ...backend.customIcons },
      systemLanguage: backend.systemLanguage,
      updates: structuredClone(backend.updates),
      downloads: structuredClone(backend.downloads),
      permissionPrompts: structuredClone(backend.permissionPrompts),
      loadWarning: backend.loadWarning,
      focus: backend.focus,
      lock: lockStatus(),
    }),
    validate_service_url: ({ url }) => (/^https?:\/\//.test(url) ? url : `https://${url}`),
    create_workspace: ({ name }) => {
      const id = newId("w");
      c().workspaces.push({ id, name });
      c().selectedWorkspaceId = id;
      return snapshot();
    },
    rename_workspace: ({ id, name }) => {
      const ws = c().workspaces.find((w) => w.id === id);
      if (ws) ws.name = name;
      return snapshot();
    },
    delete_workspace: ({ id, moveServicesTo }) => {
      c().workspaces = c().workspaces.filter((w) => w.id !== id);
      c().services = moveServicesTo
        ? c().services.map((s) => (s.workspaceId === id ? { ...s, workspaceId: moveServicesTo } : s))
        : c().services.filter((s) => s.workspaceId !== id);
      if (c().selectedWorkspaceId === id) c().selectedWorkspaceId = c().workspaces[0]?.id ?? null;
      delete backend.workspaceLogos[id];
      return snapshot();
    },
    select_workspace: ({ id }) => {
      c().selectedWorkspaceId = id;
      return snapshot();
    },
    set_workspace_logo: ({ id, data }) => {
      backend.workspaceLogos[id] = `data:image/png;base64,${data}`;
      return backend.workspaceLogos[id];
    },
    remove_workspace_logo: ({ id }) => {
      delete backend.workspaceLogos[id];
    },
    add_service: ({ input }) => {
      const created = service(newId("s"), input.workspaceId, {
        name: input.name,
        url: input.url,
        ...(input.catalogId ? { catalogId: input.catalogId } : {}),
      });
      c().services.push(created);
      return structuredClone(created);
    },
    update_service: ({ id, input }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) Object.assign(s, { name: input.name, url: input.url, workspaceId: input.workspaceId });
      return snapshot();
    },
    reorder_services: ({ workspaceId, orderedIds }) => {
      const others = c().services.filter((s) => s.workspaceId !== workspaceId);
      const mine = orderedIds.map((id: string) => c().services.find((s) => s.id === id) as Service);
      c().services = [...others, ...mine];
      return snapshot();
    },
    delete_service: ({ id }) => {
      c().services = c().services.filter((s) => s.id !== id);
      return snapshot();
    },
    duplicate_service: ({ id, name }) => {
      const index = c().services.findIndex((s) => s.id === id);
      if (index < 0) throw { code: "service_not_found", message: "" };
      const copy: Service = { ...structuredClone(c().services[index]!), id: newId("s"), name };
      delete copy.disabled;
      c().services.splice(index + 1, 0, copy);
      return structuredClone(copy);
    },
    clear_service_data: ({ id }) => {
      if (!c().services.some((s) => s.id === id)) throw { code: "service_not_found", message: "" };
      if (!backend.views[id]) throw { code: "service_not_loaded", message: "" };
      backend.views[id] = { state: "loading" };
    },
    set_service_custom_code: ({ id, css, js }) => {
      const s = c().services.find((x) => x.id === id);
      if (!s) throw { code: "service_not_found", message: "" };
      if (css.length > 65536 || js.length > 65536) throw { code: "custom_code_too_long", message: "" };
      if (css.trim()) s.customCss = css.trim();
      else delete s.customCss;
      if (js.trim()) s.customJs = js.trim();
      else delete s.customJs;
      return snapshot();
    },
    set_lock_password: ({ current, password }) => {
      if (backend.lockPassword !== null) checkPassword(current);
      if ([...password].length < 4) throw { code: "lock_password_length", message: "" };
      backend.lockPassword = password;
      return lockStatus();
    },
    remove_lock_password: ({ current }) => {
      checkPassword(current);
      backend.lockPassword = null;
      backend.locked = false;
      return lockStatus();
    },
    lock_app: () => {
      if (backend.lockPassword === null) throw { code: "lock_not_set", message: "" };
      backend.locked = true;
      return lockStatus();
    },
    unlock_app: ({ password }) => {
      checkPassword(password);
      backend.locked = false;
      return lockStatus();
    },
    show_service: ({ id }) => {
      if (backend.locked) throw { code: "locked", message: "" };
      // Like Rust, showing a service selects its workspace.
      const owner = c().services.find((x) => x.id === id)?.workspaceId;
      if (owner) c().selectedWorkspaceId = owner;
      const ws = c().selectedWorkspaceId;
      if (id && ws) {
        c().selectedServiceByWorkspace[ws] = id;
        backend.views[id] = { state: "loaded" };
      }
      return snapshot();
    },
    set_content_bounds: () => undefined,
    set_overlay_open: () => undefined,
    reload_service: () => undefined,
    retry_service: () => undefined,
    unload_service: ({ id }) => {
      delete backend.views[id];
    },
    open_service_in_browser: () => undefined,
    fetch_service_icon: ({ id }) => backend.icons[id] ?? null,
    zoom_service: ({ id, step }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) {
        const level = step === "reset" ? 1 : Math.round(((s.zoom ?? 1) + (step === "in" ? 0.1 : -0.1)) * 100) / 100;
        if (level === 1) delete s.zoom;
        else s.zoom = level;
      }
      return snapshot();
    },
    find_in_service: () => undefined,
    stop_find: () => undefined,
    set_unread_count: () => undefined,
    open_download: () => undefined,
    show_download_in_folder: () => undefined,
    go_back: () => undefined,
    go_forward: () => undefined,
    set_service_muted: ({ id, muted }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) {
        if (muted) s.muted = true;
        else delete s.muted;
      }
      return snapshot();
    },
    set_service_icon: ({ id, data }) => {
      backend.customIcons[id] = `data:image/png;base64,${data}`;
      return backend.customIcons[id];
    },
    remove_service_icon: ({ id }) => {
      delete backend.customIcons[id];
    },
    set_keep_loaded: ({ id, keep }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) {
        if (keep) s.keepLoaded = true;
        else delete s.keepLoaded;
      }
      return snapshot();
    },
    check_for_updates: () => {
      if (!backend.updates.supported && !backend.updates.checks) throw { code: "updates_unsupported", message: "" };
      return backend.nextUpdate;
    },
    install_update: () => undefined,
    open_release_page: () => {
      if (!backend.updates.checks) throw { code: "updates_unsupported", message: "" };
    },
    export_config: () => "/home/u/Descargas/portelo-config-2026-12-07.json",
    preview_config_import: ({ content }) => importExport(content, structuredClone(backend.config)),
    import_config: ({ content }) => importExport(content, c()),
    update_settings: ({ theme, unloadAfterMinutes, routeLinks, language, launchAtLogin, checkUpdates, focusMinutes, breakMinutes }) => {
      if (focusMinutes === 25) delete c().focusMinutes;
      else c().focusMinutes = focusMinutes;
      if (breakMinutes === 5) delete c().breakMinutes;
      else c().breakMinutes = breakMinutes;
      if (launchAtLogin) c().launchAtLogin = true;
      else delete c().launchAtLogin;
      if (checkUpdates === false) c().checkUpdates = false;
      else delete c().checkUpdates;
      if (language) c().language = language;
      else delete c().language;
      if (routeLinks === false) c().routeLinks = false;
      else delete c().routeLinks;
      if (theme === "system") delete c().theme;
      else c().theme = theme;
      if (unloadAfterMinutes == null) delete c().unloadAfterMinutes;
      else c().unloadAfterMinutes = unloadAfterMinutes;
      return snapshot();
    },
    unload_idle_now: () => backend.idleUnloaded,
    set_service_audio_muted: ({ id, muted }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) {
        if (muted) s.audioMuted = true;
        else delete s.audioMuted;
      }
      return snapshot();
    },
    set_service_network: ({ id, proxy, userAgent }) => {
      const s = c().services.find((x) => x.id === id);
      if (!s) throw { code: "service_not_found", message: "" };
      if (proxy && !/^(https?|socks[45]?a?):\/\/[^/\s:]+:\d+$/.test(proxy)) throw { code: "proxy_invalid", message: "" };
      if (proxy) s.proxy = proxy;
      else delete s.proxy;
      if (userAgent) s.userAgent = userAgent.trim();
      else delete s.userAgent;
      return snapshot();
    },
    trust_certificate: ({ id, host, fingerprint }) => {
      const view = backend.views[id];
      const certificate = view?.state === "failed" ? view.certificate : undefined;
      if (!certificate || certificate.host !== host || certificate.fingerprint !== fingerprint) {
        throw { code: "certificate_not_pending", message: "" };
      }
      const s = c().services.find((x) => x.id === id)!;
      s.trustedCertificates = [...(s.trustedCertificates ?? []).filter((t) => t.host !== host), { host, fingerprint }];
      backend.views[id] = { state: "loading" };
      return snapshot();
    },
    remove_trusted_certificate: ({ id, host }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) {
        s.trustedCertificates = (s.trustedCertificates ?? []).filter((t) => t.host !== host);
        if (!s.trustedCertificates.length) delete s.trustedCertificates;
      }
      return snapshot();
    },
    set_service_disabled: ({ id, disabled }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) {
        if (disabled) s.disabled = true;
        else delete s.disabled;
      }
      if (disabled) delete backend.views[id];
      return snapshot();
    },
    navigate_service: () => undefined,
    reorder_workspaces: ({ orderedIds }) => {
      c().workspaces = orderedIds.map((id: string) => c().workspaces.find((w) => w.id === id)!);
      return snapshot();
    },
    move_service_to_workspace: ({ id, workspaceId }) => {
      const s = c().services.find((x) => x.id === id);
      if (s && s.workspaceId !== workspaceId) {
        c().services = [...c().services.filter((x) => x.id !== id), { ...s, workspaceId }];
        if (c().selectedServiceByWorkspace[s.workspaceId] === id) delete c().selectedServiceByWorkspace[s.workspaceId];
      }
      return snapshot();
    },
    get_memory_usage: () => backend.memoryUsage,
    set_do_not_disturb: ({ enabled }) => {
      if (enabled) c().doNotDisturb = true;
      else delete c().doNotDisturb;
      return snapshot();
    },
    set_media_permission: ({ id, permission }) => {
      const s = c().services.find((x) => x.id === id);
      if (s) {
        if (permission === "ask") delete s.mediaPermission;
        else s.mediaPermission = permission;
      }
      return snapshot();
    },
    answer_permission_request: ({ id, allow, remember }) => {
      const prompt = backend.permissionPrompts.find((p) => p.id === id);
      if (!prompt) throw { code: "permission_request_not_found", message: String(id) };
      backend.permissionPrompts = backend.permissionPrompts.filter(
        (p) => p.id !== id && !(remember && p.serviceId === prompt.serviceId),
      );
      const s = c().services.find((x) => x.id === prompt.serviceId);
      if (remember && s) s.mediaPermission = allow ? "allow" : "deny";
      return snapshot();
    },
    clear_downloads: () => {
      backend.downloads = backend.downloads.filter((d) => d.state === "inProgress");
      return structuredClone(backend.downloads);
    },
  };

  const reminders = () => (c().reminders ??= []);
  const reminder = (id: string) => {
    const found = reminders().find((r) => r.id === id);
    if (!found) throw { code: "reminder_not_found", message: id };
    return found;
  };
  const fromInput = (input: { text: string; due: number | null; repeat: string; serviceId: string | null }): Partial<Reminder> => {
    if (!input.text.trim()) throw { code: "reminder_text_empty", message: "" };
    return {
      text: input.text.trim(),
      ...(input.due === null ? {} : { due: input.due }),
      ...(input.repeat === "never" ? {} : { repeat: input.repeat as Reminder["repeat"] }),
      ...(input.serviceId ? { serviceId: input.serviceId } : {}),
    };
  };
  const phase = (kind: FocusStatus["phase"], minutes: number): FocusStatus => ({
    phase: kind,
    minutes,
    endsAt: Date.now() + minutes * 60_000,
  });
  Object.assign(handlers, {
    set_workspace_hours: ({ id, hours }: Record<string, any>) => {
      const ws = c().workspaces.find((w) => w.id === id);
      if (!ws) throw { code: "workspace_not_found", message: id };
      if (hours && hours.days.length === 0) throw { code: "invalid_hours", message: "" };
      if (hours) ws.notificationHours = hours;
      else delete ws.notificationHours;
      return snapshot();
    },
    set_notify_during_focus: ({ id, allowed }: Record<string, any>) => {
      const s = c().services.find((x) => x.id === id);
      if (s && allowed) s.notifyDuringFocus = true;
      else if (s) delete s.notifyDuringFocus;
      return snapshot();
    },
    start_focus: () => (backend.focus = phase("focus", c().focusMinutes ?? 25)),
    end_focus_phase: ({ stop }: Record<string, any>) => {
      backend.focus = !stop && backend.focus?.phase === "focus" ? phase("break", c().breakMinutes ?? 5) : null;
      return backend.focus;
    },
    add_reminder: ({ input }: Record<string, any>) => {
      reminders().push({ id: newId("r"), ...fromInput(input) } as Reminder);
      return snapshot();
    },
    update_reminder: ({ id, input }: Record<string, any>) => {
      const r = reminder(id);
      for (const key of ["due", "repeat", "serviceId", "snoozedUntil", "fired"] as const) delete r[key];
      Object.assign(r, fromInput(input));
      return snapshot();
    },
    delete_reminder: ({ id }: Record<string, any>) => {
      reminder(id);
      c().reminders = reminders().filter((r) => r.id !== id);
      return snapshot();
    },
    set_reminder_done: ({ id, done }: Record<string, any>) => {
      const r = reminder(id);
      delete r.fired;
      delete r.snoozedUntil;
      if (done && r.repeat && r.due !== undefined) r.due += 24 * 60 * 60_000;
      else if (done) r.done = true;
      else delete r.done;
      return snapshot();
    },
    snooze_reminder: ({ id, minutes }: Record<string, any>) => {
      const r = reminder(id);
      r.snoozedUntil = Date.now() + minutes * 60_000;
      delete r.fired;
      return snapshot();
    },
    clear_done_reminders: () => {
      c().reminders = reminders().filter((r) => !r.done);
      return snapshot();
    },
  });

  backend.invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
    backend.calls.push({ command, args });
    const failure = backend.failures[command];
    if (failure) throw failure;
    const handler = handlers[command];
    if (!handler) throw new Error(`unexpected command ${command}`);
    return handler(args ?? {});
  });
  backend.listen.mockImplementation(async (event: string, handler: (e: { payload: unknown }) => void) => {
    backend.listeners[event] = handler;
    return () => delete backend.listeners[event];
  });
  return backend;
}

/** Mocks the Tauri modules with `backend` and returns a fresh store module. */
export async function loadStore(backend: FakeBackend) {
  vi.resetModules();
  vi.doMock("@tauri-apps/api/core", () => ({ invoke: backend.invoke }));
  vi.doMock("@tauri-apps/api/event", () => ({ listen: backend.listen }));
  return (await import("../../src/lib/store")).store;
}

/** Lets pending promise chains (fire-and-forget calls) settle. */
export async function flush() {
  for (let i = 0; i < 5; i++) await new Promise((resolve) => setTimeout(resolve, 0));
}
