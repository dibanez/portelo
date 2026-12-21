import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AiAccess,
  AiProviderInput,
  AiProviderKind,
  AppConfig,
  AssistantTurn,
  ChatEvent,
  ChatMessage,
  AppState,
  Bounds,
  CommandError,
  Download,
  FocusStatus,
  ImportSummary,
  LockStatus,
  McpActivity,
  McpApproval,
  McpStatus,
  MediaPermission,
  MemoryUsage,
  NavigationState,
  NotificationHours,
  PermissionPrompt,
  ReminderInput,
  Service,
  ServiceInput,
  Settings,
  UpdateInfo,
  ViewStatus,
  ZoomStep,
} from "./types";

export function isCommandError(value: unknown): value is CommandError {
  return typeof value === "object" && value !== null && "code" in value && "message" in value;
}

export const api = {
  getState: () => invoke<AppState>("get_state"),
  validateServiceUrl: (url: string) => invoke<string>("validate_service_url", { url }),

  createWorkspace: (name: string) => invoke<AppConfig>("create_workspace", { name }),
  renameWorkspace: (id: string, name: string) => invoke<AppConfig>("rename_workspace", { id, name }),
  deleteWorkspace: (id: string, moveServicesTo: string | null) =>
    invoke<AppConfig>("delete_workspace", { id, moveServicesTo }),
  selectWorkspace: (id: string) => invoke<AppConfig>("select_workspace", { id }),
  /** `data` is the image file in base64. Returns the stored logo as a data URL. */
  setWorkspaceLogo: (id: string, data: string) => invoke<string>("set_workspace_logo", { id, data }),
  removeWorkspaceLogo: (id: string) => invoke<void>("remove_workspace_logo", { id }),

  addService: (input: ServiceInput) => invoke<Service>("add_service", { input }),
  updateService: (id: string, input: ServiceInput) => invoke<AppConfig>("update_service", { id, input }),
  reorderServices: (workspaceId: string, orderedIds: string[]) =>
    invoke<AppConfig>("reorder_services", { workspaceId, orderedIds }),
  deleteService: (id: string) => invoke<AppConfig>("delete_service", { id }),
  /** Adds a copy of a service (same address, options and icon, its own session) after it. */
  duplicateService: (id: string, name: string) => invoke<Service>("duplicate_service", { id, name }),
  /** Clears the cookies, storage and cache of a loaded service and opens it again. */
  clearServiceData: (id: string) => invoke<void>("clear_service_data", { id }),
  setServiceCustomCode: (id: string, css: string, js: string) =>
    invoke<AppConfig>("set_service_custom_code", { id, css, js }),
  setLockPassword: (current: string | null, password: string) =>
    invoke<LockStatus>("set_lock_password", { current, password }),
  removeLockPassword: (current: string) => invoke<LockStatus>("remove_lock_password", { current }),
  lockApp: () => invoke<LockStatus>("lock_app"),
  unlockApp: (password: string) => invoke<LockStatus>("unlock_app", { password }),

  showService: (id: string | null, bounds: Bounds) => invoke<AppConfig>("show_service", { id, bounds }),
  setContentBounds: (bounds: Bounds) => invoke<void>("set_content_bounds", { bounds }),
  setOverlayOpen: (open: boolean) => invoke<void>("set_overlay_open", { open }),
  reloadService: (id: string) => invoke<void>("reload_service", { id }),
  retryService: (id: string, bounds: Bounds) => invoke<void>("retry_service", { id, bounds }),
  unloadService: (id: string) => invoke<void>("unload_service", { id }),
  openServiceInBrowser: (id: string) => invoke<void>("open_service_in_browser", { id }),
  fetchServiceIcon: (id: string, page: string | null) => invoke<string | null>("fetch_service_icon", { id, page }),
  zoomService: (id: string, step: ZoomStep) => invoke<AppConfig>("zoom_service", { id, step }),
  /** `again` moves to the next (or previous) match of the current search. */
  findInService: (id: string, query: string, backwards: boolean, again: boolean) =>
    invoke<void>("find_in_service", { id, query, backwards, again }),
  stopFind: (id: string) => invoke<void>("stop_find", { id }),

  setUnreadCount: (count: number) => invoke<void>("set_unread_count", { count }),
  openDownload: (id: number) => invoke<void>("open_download", { id }),
  showDownloadInFolder: (id: number) => invoke<void>("show_download_in_folder", { id }),
  clearDownloads: () => invoke<Download[]>("clear_downloads"),

  goBack: (id: string) => invoke<void>("go_back", { id }),
  goForward: (id: string) => invoke<void>("go_forward", { id }),
  setServiceMuted: (id: string, muted: boolean) => invoke<AppConfig>("set_service_muted", { id, muted }),
  setDoNotDisturb: (enabled: boolean) => invoke<AppConfig>("set_do_not_disturb", { enabled }),
  setMediaPermission: (id: string, permission: MediaPermission) =>
    invoke<AppConfig>("set_media_permission", { id, permission }),
  answerPermissionRequest: (id: number, allow: boolean, remember: boolean) =>
    invoke<AppConfig>("answer_permission_request", { id, allow, remember }),

  setServiceIcon: (id: string, data: string) => invoke<string>("set_service_icon", { id, data }),
  removeServiceIcon: (id: string) => invoke<void>("remove_service_icon", { id }),
  setKeepLoaded: (id: string, keep: boolean) => invoke<AppConfig>("set_keep_loaded", { id, keep }),
  updateSettings: (settings: Settings) => invoke<AppConfig>("update_settings", { ...settings }),
  unloadIdleNow: () => invoke<number>("unload_idle_now"),
  getMemoryUsage: () => invoke<MemoryUsage | null>("get_memory_usage"),
  setServiceAudioMuted: (id: string, muted: boolean) => invoke<AppConfig>("set_service_audio_muted", { id, muted }),
  setServiceDisabled: (id: string, disabled: boolean) => invoke<AppConfig>("set_service_disabled", { id, disabled }),
  navigateService: (id: string, url: string) => invoke<void>("navigate_service", { id, url }),
  checkForUpdates: () => invoke<UpdateInfo | null>("check_for_updates"),
  installUpdate: () => invoke<void>("install_update"),
  /** Opens the page of the latest release in the browser. */
  openReleasePage: () => invoke<void>("open_release_page"),
  /** Saves the configuration to the downloads folder; returns the file's path. */
  exportConfig: () => invoke<string>("export_config"),
  previewConfigImport: (content: string) => invoke<ImportSummary>("preview_config_import", { content }),
  importConfig: (content: string, keepSensitive: boolean) =>
    invoke<ImportSummary>("import_config", { content, keepSensitive }),
  setServiceNetwork: (id: string, proxy: string, userAgent: string) =>
    invoke<AppConfig>("set_service_network", { id, proxy, userAgent }),
  trustCertificate: (id: string, host: string, fingerprint: string) =>
    invoke<AppConfig>("trust_certificate", { id, host, fingerprint }),
  removeTrustedCertificate: (id: string, host: string) => invoke<AppConfig>("remove_trusted_certificate", { id, host }),
  reorderWorkspaces: (orderedIds: string[]) => invoke<AppConfig>("reorder_workspaces", { orderedIds }),
  moveServiceToWorkspace: (id: string, workspaceId: string) =>
    invoke<AppConfig>("move_service_to_workspace", { id, workspaceId }),

  setWorkspaceHours: (id: string, hours: NotificationHours | null) =>
    invoke<AppConfig>("set_workspace_hours", { id, hours }),
  setNotifyDuringFocus: (id: string, allowed: boolean) =>
    invoke<AppConfig>("set_notify_during_focus", { id, allowed }),
  startFocus: () => invoke<FocusStatus>("start_focus"),
  /** Ends the current phase (focus goes on to the break), or the whole pomodoro with `stop`. */
  endFocusPhase: (stop: boolean) => invoke<FocusStatus | null>("end_focus_phase", { stop }),

  addReminder: (input: ReminderInput) => invoke<AppConfig>("add_reminder", { input }),
  updateReminder: (id: string, input: ReminderInput) => invoke<AppConfig>("update_reminder", { id, input }),
  deleteReminder: (id: string) => invoke<AppConfig>("delete_reminder", { id }),
  setReminderDone: (id: string, done: boolean) => invoke<AppConfig>("set_reminder_done", { id, done }),
  snoozeReminder: (id: string, minutes: number) => invoke<AppConfig>("snooze_reminder", { id, minutes }),
  clearDoneReminders: () => invoke<AppConfig>("clear_done_reminders"),

  /** Ids of the AI providers that have a key stored. */
  aiKeys: () => invoke<string[]>("ai_keys"),
  /** `id` null adds a provider. `apiKey` null keeps the stored key; empty removes it. */
  saveAiProvider: (id: string | null, provider: AiProviderInput, apiKey: string | null) =>
    invoke<AppConfig>("save_ai_provider", { id, provider, apiKey }),
  deleteAiProvider: (id: string) => invoke<AppConfig>("delete_ai_provider", { id }),
  selectAiProvider: (id: string, model: string | null) => invoke<AppConfig>("select_ai_provider", { id, model }),
  listAiModels: (id: string | null, kind: AiProviderKind, baseUrl: string, apiKey: string | null) =>
    invoke<string[]>("list_ai_models", { id, kind, baseUrl, apiKey }),
  setServiceAiAccess: (id: string, access: AiAccess) => invoke<AppConfig>("set_service_ai_access", { id, access }),
  /** Streams the answer's text to `onText` and resolves with the whole turn. */
  aiChat: (requestId: string, serviceId: string | null, messages: ChatMessage[], onText: (delta: string) => void) => {
    const onEvent = new Channel<ChatEvent>();
    onEvent.onmessage = (event) => {
      if (event.type === "text") onText(event.delta);
    };
    return invoke<AssistantTurn>("ai_chat", { requestId, serviceId, messages, onEvent });
  },
  aiCancel: (requestId: string) => invoke<void>("ai_cancel", { requestId }),
  aiPageTool: (serviceId: string, tool: string, args: Record<string, unknown>) =>
    invoke<unknown>("ai_page_tool", { serviceId, tool, arguments: args }),
  setServiceAiInstructions: (id: string, instructions: string) =>
    invoke<AppConfig>("set_service_ai_instructions", { id, instructions }),
  /** Opens a link of an answer in the service it belongs to or in the browser. */
  openAiLink: (serviceId: string | null, url: string) => invoke<void>("open_ai_link", { serviceId, url }),
  mcpStatus: () => invoke<McpStatus>("mcp_status"),
  setMcpSettings: (enabled: boolean, port: number) => invoke<AppConfig>("set_mcp_settings", { enabled, port }),
  regenerateMcpToken: () => invoke<McpStatus>("regenerate_mcp_token"),
  setServiceMcpShared: (id: string, shared: boolean) => invoke<AppConfig>("set_service_mcp_shared", { id, shared }),
  answerMcpApproval: (id: number, allow: boolean) => invoke<void>("answer_mcp_approval", { id, allow }),
  mcpActivity: () => invoke<McpActivity[]>("mcp_activity"),
};

export interface StatusEvent {
  serviceId: string;
  status: ViewStatus | null;
}

export interface TitleEvent {
  serviceId: string;
  title: string;
}

export function onServiceStatus(handler: (event: StatusEvent) => void): Promise<UnlistenFn> {
  return listen<StatusEvent>("service-status", (e) => handler(e.payload));
}

export interface IconEvent {
  serviceId: string;
  icon: string;
}

export function onServiceIcon(handler: (event: IconEvent) => void): Promise<UnlistenFn> {
  return listen<IconEvent>("service-icon", (e) => handler(e.payload));
}

export function onServiceTitle(handler: (event: TitleEvent) => void): Promise<UnlistenFn> {
  return listen<TitleEvent>("service-title", (e) => handler(e.payload));
}

export function onShortcut(handler: (action: string) => void): Promise<UnlistenFn> {
  return listen<{ action: string }>("shortcut", (e) => handler(e.payload.action));
}

export function onDownload(handler: (download: Download) => void): Promise<UnlistenFn> {
  return listen<Download>("download", (e) => handler(e.payload));
}

export interface FindResultEvent {
  serviceId: string;
  matches: number;
}

export function onFindResult(handler: (event: FindResultEvent) => void): Promise<UnlistenFn> {
  return listen<FindResultEvent>("find-result", (e) => handler(e.payload));
}

export function onTraySelectWorkspace(handler: (id: string) => void): Promise<UnlistenFn> {
  return listen<{ id: string }>("tray-select-workspace", (e) => handler(e.payload.id));
}

export function onNotificationClicked(handler: (serviceId: string) => void): Promise<UnlistenFn> {
  return listen<{ serviceId: string }>("notification-clicked", (e) => handler(e.payload.serviceId));
}

export function onPermissionRequest(handler: (prompt: PermissionPrompt) => void): Promise<UnlistenFn> {
  return listen<PermissionPrompt>("permission-request", (e) => handler(e.payload));
}

export function onPermissionRequestDone(handler: (id: number) => void): Promise<UnlistenFn> {
  return listen<{ id: number }>("permission-request-done", (e) => handler(e.payload.id));
}

export function onMcpApproval(handler: (approval: McpApproval) => void): Promise<UnlistenFn> {
  return listen<McpApproval>("mcp-approval", (e) => handler(e.payload));
}

export function onMcpApprovalDone(handler: (id: number) => void): Promise<UnlistenFn> {
  return listen<{ id: number }>("mcp-approval-done", (e) => handler(e.payload.id));
}

export function onMcpActivity(handler: (activity: McpActivity) => void): Promise<UnlistenFn> {
  return listen<McpActivity>("mcp-activity", (e) => handler(e.payload));
}

export interface NavigationEvent extends NavigationState {
  serviceId: string;
}

export function onServiceNavigation(handler: (event: NavigationEvent) => void): Promise<UnlistenFn> {
  return listen<NavigationEvent>("service-navigation", (e) => handler(e.payload));
}

/** A link clicked in a service belongs to another service's site. */
export function onUpdateAvailable(handler: (update: UpdateInfo) => void): Promise<UnlistenFn> {
  return listen<UpdateInfo>("update-available", (e) => handler(e.payload));
}

export function onOpenInService(handler: (payload: { serviceId: string; url: string }) => void): Promise<UnlistenFn> {
  return listen<{ serviceId: string; url: string }>("open-in-service", (e) => handler(e.payload));
}

export function onDoNotDisturbChanged(handler: (enabled: boolean) => void): Promise<UnlistenFn> {
  return listen<{ enabled: boolean }>("do-not-disturb-changed", (e) => handler(e.payload.enabled));
}

/** The pomodoro moved on to another phase, or ended (null). */
export function onFocusChanged(handler: (status: FocusStatus | null) => void): Promise<UnlistenFn> {
  return listen<FocusStatus | null>("focus-changed", (e) => handler(e.payload));
}

/** The configuration changed outside a command (a reminder became due). */
export function onConfigChanged(handler: (config: AppConfig) => void): Promise<UnlistenFn> {
  return listen<AppConfig>("config-changed", (e) => handler(e.payload));
}

/** The notification of a reminder was clicked. */
export function onReminderClicked(handler: (id: string) => void): Promise<UnlistenFn> {
  return listen<{ id: string }>("reminder-clicked", (e) => handler(e.payload.id));
}
