import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppConfig, AppState, Bounds, CommandError, Service, ServiceInput, ViewStatus } from "./types";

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

  addService: (input: ServiceInput) => invoke<Service>("add_service", { input }),
  updateService: (id: string, input: ServiceInput) => invoke<AppConfig>("update_service", { id, input }),
  reorderServices: (workspaceId: string, orderedIds: string[]) =>
    invoke<AppConfig>("reorder_services", { workspaceId, orderedIds }),
  deleteService: (id: string) => invoke<AppConfig>("delete_service", { id }),

  showService: (id: string | null, bounds: Bounds) => invoke<AppConfig>("show_service", { id, bounds }),
  setContentBounds: (bounds: Bounds) => invoke<void>("set_content_bounds", { bounds }),
  setOverlayOpen: (open: boolean) => invoke<void>("set_overlay_open", { open }),
  reloadService: (id: string) => invoke<void>("reload_service", { id }),
  retryService: (id: string, bounds: Bounds) => invoke<void>("retry_service", { id, bounds }),
  unloadService: (id: string) => invoke<void>("unload_service", { id }),
  openServiceInBrowser: (id: string) => invoke<void>("open_service_in_browser", { id }),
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

export function onServiceTitle(handler: (event: TitleEvent) => void): Promise<UnlistenFn> {
  return listen<TitleEvent>("service-title", (e) => handler(e.payload));
}
