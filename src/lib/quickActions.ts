import { N_, t } from "./i18n";
import type { AiAccess } from "./types";

/** What an action needs: reading the page, acting in it, or selected text. */
export type QuickNeed = "read" | "act" | "selection";

export interface QuickAction {
  id: string;
  label: string;
  /** What is sent, in the interface's language. */
  prompt: () => string;
  needs: QuickNeed;
}

export const QUICK_ACTIONS: QuickAction[] = [
  { id: "summarize", label: N_("Resumir"), prompt: () => t("Resume lo que hay en la página."), needs: "read" },
  {
    id: "pending",
    label: N_("Qué hay pendiente"),
    prompt: () => t("¿Qué tengo pendiente o sin leer aquí? Hazme una lista breve."),
    needs: "read",
  },
  {
    id: "reply",
    label: N_("Preparar respuesta"),
    prompt: () => t("Prepara una respuesta al mensaje o correo que tengo abierto y escríbela en el cuadro de respuesta, sin enviarla."),
    needs: "act",
  },
  { id: "explain", label: N_("Explicar"), prompt: () => t("Explica el texto seleccionado."), needs: "selection" },
  {
    id: "translate",
    label: N_("Traducir"),
    prompt: () => t("Traduce el texto seleccionado: al español si está en otro idioma, o al inglés si ya está en español."),
    needs: "selection",
  },
  {
    id: "improve",
    label: N_("Mejorar la redacción"),
    prompt: () => t("Mejora la redacción del texto seleccionado y dame solo la versión corregida."),
    needs: "selection",
  },
];

/** The actions that make sense now, those about the selection first. */
export function availableActions(access: AiAccess, hasSelection: boolean): QuickAction[] {
  const usable = QUICK_ACTIONS.filter((action) => {
    if (action.needs === "selection") return hasSelection;
    if (action.needs === "act") return access === "ask" || access === "auto";
    return access !== "off";
  });
  return hasSelection ? usable.filter((a) => a.needs === "selection").concat(usable.filter((a) => a.needs !== "selection")) : usable;
}
