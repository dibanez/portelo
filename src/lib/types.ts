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
}

export interface AppConfig {
  version: number;
  workspaces: Workspace[];
  services: Service[];
  selectedWorkspaceId: string | null;
  selectedServiceByWorkspace: Record<string, string>;
}

export type ViewStatus =
  | { state: "loading" }
  | { state: "loaded" }
  | { state: "failed"; code: string; detail: string; url: string };

export interface AppState {
  config: AppConfig;
  views: Record<string, ViewStatus>;
  icons: Record<string, string>;
  workspaceLogos: Record<string, string>;
  loadWarning: string | null;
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
