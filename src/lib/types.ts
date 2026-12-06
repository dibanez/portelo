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
  downloads: Download[];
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

export interface Download {
  id: number;
  serviceId: string;
  fileName: string;
  state: "inProgress" | "completed" | "failed";
  /** The file runs code when opened: only its folder is offered. */
  risky: boolean;
}

export type ZoomStep = "in" | "out" | "reset";
