import { describe, expect, it } from "vitest";
import { searchServices } from "../../src/lib/quickSwitch";
import type { Service } from "../../src/lib/types";

const workspaces = [
  { id: "w1", name: "Trabajo" },
  { id: "w2", name: "Casa" },
];
const svc = (id: string, workspaceId: string, name: string, url: string, extra: Partial<Service> = {}): Service => ({
  id,
  workspaceId,
  name,
  url,
  ...extra,
});
const services = [
  svc("mail", "w2", "Correo personal", "https://mail.example.com/"),
  svc("slack", "w1", "Slack", "https://app.slack.com/"),
  svc("jira", "w1", "Jira", "https://acme.atlassian.net/"),
  svc("old", "w1", "Slack antiguo", "https://old.slack.com/", { disabled: true }),
  svc("cafe", "w2", "Café", "https://cafe.example.com/"),
];
const ids = (query: string) => searchServices(services, workspaces, query).map((e) => e.service.id);

describe("quick switch search", () => {
  it("lists everything in workspace order without a query", () => {
    expect(ids("")).toEqual(["slack", "jira", "mail", "cafe", "old"]);
  });

  it("matches names, addresses and workspaces, ignoring case and accents", () => {
    expect(ids("atlassian")).toEqual(["jira"]);
    expect(ids("casa")).toEqual(["mail", "cafe"]);
    expect(ids("CAFE")).toEqual(["cafe"]);
    expect(ids("slack trabajo")).toEqual(["slack", "old"]);
    expect(ids("nada")).toEqual([]);
  });

  it("puts names starting with the query first and disabled services last", () => {
    expect(ids("s")[0]).toBe("slack");
    expect(ids("s").at(-1)).toBe("old");
    expect(ids("sla")).toEqual(["slack", "old"]);
    expect(ids("co")[0]).toBe("mail");
  });
});
