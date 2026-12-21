import { describe, expect, it } from "vitest";
import { activityLabel, claudeCodeCommand, describeApproval, mcpUrl, validPort } from "../../src/lib/mcp";

describe("outside agents", () => {
  it("builds the address and the Claude Code command", () => {
    expect(mcpUrl(47821)).toBe("http://127.0.0.1:47821/mcp");
    expect(claudeCodeCommand(5000, "abc")).toBe(
      'claude mcp add --transport http portelo http://127.0.0.1:5000/mcp --header "Authorization: Bearer abc"',
    );
  });

  it("accepts only unprivileged ports", () => {
    expect(validPort(1024)).toBe(true);
    expect(validPort(65535)).toBe(true);
    expect(validPort(80)).toBe(false);
    expect(validPort(70000)).toBe(false);
    expect(validPort(5000.5)).toBe(false);
  });

  it("describes a waiting action with the control the agent listed", () => {
    const approval = { id: 1, serviceId: "s", client: "claude-code", tool: "click", arguments: { element_id: 4 } };
    expect(describeApproval({ ...approval, elementLabel: "Enviar" })).toBe("Hacer clic en «Enviar»");
    expect(describeApproval(approval)).toBe("Hacer clic en un control");
    expect(
      describeApproval({ ...approval, tool: "type_text", arguments: { element_id: 2, text: "Hola" }, elementLabel: "Mensaje" }),
    ).toBe("Escribir en «Mensaje»: «Hola»");
  });

  it("names the tools in the activity list", () => {
    const entry = { at: 0, client: "x", serviceId: null, tool: "list_services", outcome: "done" as const };
    expect(activityLabel(entry)).toBe("Ver los servicios compartidos");
    expect(activityLabel({ ...entry, tool: "other" })).toBe("other");
  });
});
