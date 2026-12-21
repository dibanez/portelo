export interface Workspace {
  id: string;
  name: string;
  /** When its services may notify; absent means always. */
  notificationHours?: NotificationHours;
}

/**
 * Days and hours a workspace notifies. `from` and `to` are minutes after
 * midnight; `to` before `from` is a night that ends the next day, and
 * `from === to` is the whole day.
 */
export interface NotificationHours {
  /** 0 (Monday) to 6 (Sunday), in order. */
  days: number[];
  from: number;
  to: number;
}

export interface Service {
  id: string;
  name: string;
  url: string;
  workspaceId: string;
  catalogId?: string;
  /** Page zoom level; absent means 100 %. */
  zoom?: number;
  /** Desktop notifications silenced. */
  muted?: boolean;
  /** Stored answer to microphone and camera requests; absent means "ask". */
  mediaPermission?: MediaPermission;
  /** Origin the stored answer applies to; absent means the service URL's own. */
  mediaOrigin?: string;
  /** Never unloaded automatically, so it keeps notifying. */
  keepLoaded?: boolean;
  /** The sound of its pages is muted. */
  audioMuted?: boolean;
  /** Kept with its session but never loaded. */
  disabled?: boolean;
  /** Certificates the engine rejects that the user trusts for this service. */
  trustedCertificates?: TrustedCertificate[];
  /** Proxy (`scheme://host:port`); absent means the system's. */
  proxy?: string;
  /** User agent its pages announce; absent means the engine's. */
  userAgent?: string;
  /** It may notify during the focus time of a pomodoro. */
  notifyDuringFocus?: boolean;
  /** Style sheet added to the pages of the service's own origin. */
  customCss?: string;
  /** Script run in the pages of the service's own origin. */
  customJs?: string;
  /** What the AI assistant may do in its page; absent means "ask". */
  aiAccess?: AiAccess;
  /** What the assistant should keep in mind in this service. */
  aiInstructions?: string;
  /** Outside agents (MCP clients) may use it, within `aiAccess`. */
  mcpShared?: boolean;
}

/** Whether a password is set, and whether Portelo is locked now. */
export interface LockStatus {
  enabled: boolean;
  locked: boolean;
}

export interface TrustedCertificate {
  host: string;
  /** SHA-256, upper-case hex pairs joined by ":". */
  fingerprint: string;
}

export type CertificateProblem =
  | "unknownAuthority"
  | "otherName"
  | "notYetValid"
  | "expired"
  | "revoked"
  | "insecure"
  | "other";

/** A certificate the engine rejected, shown so the user can decide. */
export interface CertificateInfo extends TrustedCertificate {
  subject?: string;
  issuer?: string;
  /** ISO 8601 end of validity. */
  expires?: string;
  problems: CertificateProblem[];
  /** Another certificate is trusted for this host. */
  changed: boolean;
}

export type MediaPermission = "ask" | "allow" | "deny";

export interface AppConfig {
  version: number;
  workspaces: Workspace[];
  services: Service[];
  selectedWorkspaceId: string | null;
  selectedServiceByWorkspace: Record<string, string>;
  /** Silences the notifications of every service. */
  doNotDisturb?: boolean;
  /** Colour scheme; absent means "system". */
  theme?: Theme;
  /** Hidden services are unloaded after this many minutes; absent means never. */
  unloadAfterMinutes?: number;
  /** Links to another service's site open in that service; absent means true. */
  routeLinks?: boolean;
  /** Language of the interface; absent follows the desktop. */
  language?: Language;
  /** Portelo starts in the tray when the user logs in. */
  launchAtLogin?: boolean;
  /** Absent means true. */
  checkUpdates?: boolean;
  /** Pomodoro focus time in minutes; absent means 25. */
  focusMinutes?: number;
  /** Pomodoro break in minutes; absent means 5. */
  breakMinutes?: number;
  reminders?: Reminder[];
  /** AI providers of the assistant; their keys stay in Rust. */
  ai?: AiSettings;
  /** The local server for outside agents; absent means off on the default port. */
  mcp?: McpSettings;
}

export interface McpSettings {
  enabled: boolean;
  port: number;
}

/** The agent server as it runs now. */
export interface McpStatus {
  /** Port it listens on; null while stopped. */
  port: number | null;
  /** Why it could not start. */
  error: string | null;
  token: string;
}

/** An action of an outside agent waiting for the user. */
export interface McpApproval {
  id: number;
  serviceId: string;
  /** Name the agent gave itself (not verified). */
  client: string;
  tool: string;
  arguments: Record<string, unknown>;
  /** Label of the control it acts on, when known. */
  elementLabel?: string;
}

export interface McpActivity {
  /** Milliseconds since the epoch. */
  at: number;
  client: string;
  serviceId: string | null;
  tool: string;
  outcome: "done" | "failed" | "denied";
}

/** What the assistant may do in a service's page. */
export type AiAccess = "off" | "read" | "ask" | "auto";

export type AiProviderKind = "openAi" | "anthropic" | "gemini" | "ollama" | "compatible";

export interface AiProvider {
  id: string;
  name: string;
  kind: AiProviderKind;
  /** API root without the endpoint, such as https://api.openai.com/v1. */
  baseUrl: string;
  model: string;
}

export interface AiProviderInput {
  name: string;
  kind: AiProviderKind;
  baseUrl: string;
  model: string;
}

export interface AiSettings {
  providers: AiProvider[];
  selectedProvider?: string;
}

export interface ToolCall {
  id: string;
  name: string;
  arguments: Record<string, unknown>;
  /** The model wrote arguments that are not valid JSON. */
  invalidArguments?: boolean;
}

/** An answer as the provider wrote it, replayed to the same provider. */
export interface RawTurn {
  providerId: string;
  content: unknown;
}

export type ChatMessage =
  | { role: "user"; content: string }
  | { role: "assistant"; content: string; toolCalls: ToolCall[]; raw?: RawTurn | null }
  | { role: "tool"; toolCallId: string; name: string; content: string; isError: boolean };

export type StopReason = "end" | "tools" | "length" | "refusal";

export interface AssistantTurn {
  content: string;
  toolCalls: ToolCall[];
  raw: RawTurn | null;
  stop: StopReason;
}

export type ChatEvent = { type: "text"; delta: string };

export type Repeat = "never" | "daily" | "weekdays" | "weekly" | "monthly";

export interface Reminder {
  id: string;
  text: string;
  /** Milliseconds since the Unix epoch; absent is a task without a date. */
  due?: number;
  /** Absent means "never". */
  repeat?: Repeat;
  serviceId?: string;
  /** Postponed until then (milliseconds since the Unix epoch). */
  snoozedUntil?: number;
  done?: boolean;
  /** Its notification was shown and it waits for the user. */
  fired?: boolean;
}

export interface ReminderInput {
  text: string;
  due: number | null;
  repeat: Repeat;
  serviceId: string | null;
}

export type FocusPhase = "focus" | "break";

/** The pomodoro in progress. */
export interface FocusStatus {
  phase: FocusPhase;
  /** When the phase ends, in milliseconds since the Unix epoch. */
  endsAt: number;
  /** Length of the phase in minutes. */
  minutes: number;
}

export type Language = "es" | "en";

export type Theme = "system" | "light" | "dark";

/** General settings, as the settings dialog saves them. */
export interface Settings {
  theme: Theme;
  unloadAfterMinutes: number | null;
  routeLinks: boolean;
  /** null follows the desktop. */
  language: Language | null;
  launchAtLogin: boolean;
  checkUpdates: boolean;
  focusMinutes: number;
  breakMinutes: number;
}

export interface UpdateInfo {
  version: string;
  notes?: string;
}

/** The package manager that updates a copy of Portelo, when Portelo does not. */
export type UpdatePackage = "system" | "flatpak" | "snap";

export interface UpdateStatus {
  currentVersion: string;
  /** This build updates itself (release AppImage, Windows, macOS). */
  supported: boolean;
  /** This build looks for new versions: to install them, or to announce them. */
  checks?: boolean;
  /** Who installs new versions, in builds that only announce them. */
  package?: UpdatePackage;
  available?: UpdateInfo;
}

/** Settings carried by an export (those of one computer are not). */
export interface ExportedSettings {
  theme: Theme;
  unloadAfterMinutes: number | null;
  routeLinks: boolean;
  language: Language | null;
}

export type SensitiveOption =
  | { kind: "certificate"; service: string; host: string; fingerprint: string }
  | { kind: "media"; service: string; origin: string }
  | { kind: "proxy"; service: string; proxy: string }
  | { kind: "customCode"; service: string; css: boolean; js: boolean };

/** What importing an export adds (or added). */
export interface ImportSummary {
  /** New workspaces; the others join an existing one with the same name. */
  workspaces: number;
  services: number;
  /** Services the workspace already had, left out. */
  skipped: number;
  /** Options of the added services that lower a protection; kept only when asked. */
  sensitive: SensitiveOption[];
  settings: ExportedSettings | null;
}

export interface MemoryUsage {
  /** Proportional memory of Portelo and its web engine processes. */
  totalBytes: number;
  processes: number;
}

export type ViewStatus =
  | { state: "loading" }
  | { state: "loaded" }
  | { state: "failed"; code: string; detail: string; url: string; certificate?: CertificateInfo };

export interface AppState {
  config: AppConfig;
  views: Record<string, ViewStatus>;
  icons: Record<string, string>;
  workspaceLogos: Record<string, string>;
  /** Icons chosen by the user, by service id. */
  customIcons: Record<string, string>;
  /** Desktop language, used while the config chooses none. */
  systemLanguage: Language;
  downloads: Download[];
  permissionPrompts: PermissionPrompt[];
  mcpApprovals?: McpApproval[];
  loadWarning: string | null;
  updates?: UpdateStatus;
  /** The pomodoro in progress, if any. */
  focus?: FocusStatus | null;
  lock?: LockStatus;
}

export interface Bounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ServiceInput {
  name: string;
  url: string;
  workspaceId: string;
  catalogId?: string | null;
}

/** Error shape returned by every Rust command. */
export interface CommandError {
  code: string;
  message: string;
}

export interface Download {
  id: number;
  serviceId: string;
  fileName: string;
  state: "inProgress" | "completed" | "failed";
  /** Not a known inert file type: only its folder is offered. */
  risky: boolean;
}

export type ZoomStep = "in" | "out" | "reset";

/** A microphone or camera request waiting for the user. */
export interface PermissionPrompt {
  id: number;
  serviceId: string;
  kind: "microphone" | "camera" | "microphoneAndCamera";
  /** Origin (https://host[:port]) of the page that asks. */
  origin: string;
}

export interface NavigationState {
  canGoBack: boolean;
  canGoForward: boolean;
}
