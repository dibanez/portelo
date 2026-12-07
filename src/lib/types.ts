export interface Workspace {
  id: string;
  name: string;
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
}

export interface UpdateInfo {
  version: string;
  notes?: string;
}

export interface UpdateStatus {
  currentVersion: string;
  /** This build updates itself (release AppImage, Windows, macOS). */
  supported: boolean;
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
  | { kind: "proxy"; service: string; proxy: string };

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
  loadWarning: string | null;
  updates?: UpdateStatus;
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
