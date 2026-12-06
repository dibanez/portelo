import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
const listen = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: (...args: unknown[]) => listen(...args) }));

const { api, isCommandError, onServiceIcon, onServiceStatus, onServiceTitle } = await import("../../src/lib/api");

beforeEach(() => {
  invoke.mockReset().mockResolvedValue(undefined);
  listen.mockReset().mockResolvedValue(() => {});
});

describe("isCommandError", () => {
  it("recognises the backend error shape", () => {
    expect(isCommandError({ code: "x", message: "y" })).toBe(true);
    expect(isCommandError({ code: "x" })).toBe(false);
    expect(isCommandError("x")).toBe(false);
    expect(isCommandError(null)).toBe(false);
  });
});

describe("api", () => {
  const bounds = { x: 1, y: 2, width: 3, height: 4 };
  const input = { name: "Slack", url: "https://app.slack.com", workspaceId: "w", catalogId: "slack" };

  it.each([
    ["getState", [], "get_state", undefined],
    ["validateServiceUrl", ["a.com"], "validate_service_url", { url: "a.com" }],
    ["createWorkspace", ["Work"], "create_workspace", { name: "Work" }],
    ["renameWorkspace", ["w", "Home"], "rename_workspace", { id: "w", name: "Home" }],
    ["deleteWorkspace", ["w", "v"], "delete_workspace", { id: "w", moveServicesTo: "v" }],
    ["deleteWorkspace", ["w", null], "delete_workspace", { id: "w", moveServicesTo: null }],
    ["selectWorkspace", ["w"], "select_workspace", { id: "w" }],
    ["setWorkspaceLogo", ["w", "AAAA"], "set_workspace_logo", { id: "w", data: "AAAA" }],
    ["removeWorkspaceLogo", ["w"], "remove_workspace_logo", { id: "w" }],
    ["addService", [input], "add_service", { input }],
    ["updateService", ["s", input], "update_service", { id: "s", input }],
    ["reorderServices", ["w", ["a", "b"]], "reorder_services", { workspaceId: "w", orderedIds: ["a", "b"] }],
    ["deleteService", ["s"], "delete_service", { id: "s" }],
    ["showService", ["s", bounds], "show_service", { id: "s", bounds }],
    ["setContentBounds", [bounds], "set_content_bounds", { bounds }],
    ["setOverlayOpen", [true], "set_overlay_open", { open: true }],
    ["reloadService", ["s"], "reload_service", { id: "s" }],
    ["retryService", ["s", bounds], "retry_service", { id: "s", bounds }],
    ["unloadService", ["s"], "unload_service", { id: "s" }],
    ["openServiceInBrowser", ["s"], "open_service_in_browser", { id: "s" }],
    ["fetchServiceIcon", ["s", null], "fetch_service_icon", { id: "s", page: null }],
  ] as const)("%s calls %s", async (method, args, command, payload) => {
    const call = api[method] as (...a: unknown[]) => Promise<unknown>;
    await call(...args);
    expect(invoke).toHaveBeenCalledWith(command, ...(payload === undefined ? [] : [payload]));
  });

  it("forwards event payloads to the handlers", async () => {
    const status = vi.fn();
    const title = vi.fn();
    const icon = vi.fn();
    await onServiceStatus(status);
    await onServiceTitle(title);
    await onServiceIcon(icon);
    const handlers = Object.fromEntries(listen.mock.calls.map(([name, handler]) => [name, handler]));
    handlers["service-status"]({ payload: { serviceId: "s", status: null } });
    handlers["service-title"]({ payload: { serviceId: "s", title: "(2) Inbox" } });
    handlers["service-icon"]({ payload: { serviceId: "s", icon: "data:," } });
    expect(status).toHaveBeenCalledWith({ serviceId: "s", status: null });
    expect(title).toHaveBeenCalledWith({ serviceId: "s", title: "(2) Inbox" });
    expect(icon).toHaveBeenCalledWith({ serviceId: "s", icon: "data:," });
  });
});
