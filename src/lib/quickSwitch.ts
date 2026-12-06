import type { Service, Workspace } from "./types";

export interface SwitchEntry {
  service: Service;
  workspace: Workspace | undefined;
}

/** Lower case without accents, so "cafe" finds "Café". */
function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

function host(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/**
 * Services matching `query` in their name, address or workspace name; every
 * word must match. Names starting with the query come first, disabled
 * services last; otherwise workspace and service order is kept.
 */
export function searchServices(services: Service[], workspaces: Workspace[], query: string): SwitchEntry[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  const order = new Map(workspaces.map((w, i) => [w.id, i]));
  const entries = services
    .map((service, index) => ({ service, index, workspace: workspaces.find((w) => w.id === service.workspaceId) }))
    .filter(({ service, workspace }) => {
      const haystack = fold(`${service.name} ${host(service.url)} ${workspace?.name ?? ""}`);
      return words.every((w) => haystack.includes(w));
    });
  const first = words[0] ?? "";
  const rank = (e: (typeof entries)[number]) => [
    e.service.disabled ? 1 : 0,
    first && fold(e.service.name).startsWith(first) ? 0 : 1,
    order.get(e.service.workspaceId) ?? Number.MAX_SAFE_INTEGER,
    e.index,
  ];
  return entries
    .sort((a, b) => {
      const ra = rank(a);
      const rb = rank(b);
      for (let i = 0; i < ra.length; i++) {
        const d = (ra[i] as number) - (rb[i] as number);
        if (d !== 0) return d;
      }
      return 0;
    })
    .map(({ service, workspace }) => ({ service, workspace }));
}
