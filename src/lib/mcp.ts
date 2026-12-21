import { describeCall } from "./assistant";
import { N_, t } from "./i18n";
import type { McpActivity, McpApproval } from "./types";

/** The port the agent server uses unless the user picks another. */
export const DEFAULT_MCP_PORT = 47821;
export const MIN_MCP_PORT = 1024;

export function mcpUrl(port: number): string {
  return `http://127.0.0.1:${port}/mcp`;
}

/** The command that connects Claude Code to Portelo. */
export function claudeCodeCommand(port: number, token: string): string {
  return `claude mcp add --transport http portelo ${mcpUrl(port)} --header "Authorization: Bearer ${token}"`;
}

export function validPort(port: number): boolean {
  return Number.isInteger(port) && port >= MIN_MCP_PORT && port <= 65535;
}

/** What an agent's waiting action does, in the user's words. */
export function describeApproval(approval: McpApproval): string {
  const id = Number(approval.arguments.element_id);
  const elements = approval.elementLabel && Number.isFinite(id) ? { [id]: approval.elementLabel } : {};
  return describeCall({ id: String(approval.id), name: approval.tool, arguments: approval.arguments }, elements);
}

const TOOL_LABELS: Record<string, string> = {
  list_services: N_("Ver los servicios compartidos"),
  read_page: N_("Leer la página"),
  list_elements: N_("Ver los controles de la página"),
  click: N_("Hacer clic"),
  type_text: N_("Escribir"),
  press_key: N_("Pulsar una tecla"),
  scroll: N_("Desplazar la página"),
};

export const OUTCOME_LABELS: Record<McpActivity["outcome"], string> = {
  done: N_("hecho"),
  failed: N_("falló"),
  denied: N_("no permitido"),
};

export function activityLabel(activity: McpActivity): string {
  const label = TOOL_LABELS[activity.tool];
  return label ? t(label) : activity.tool;
}
