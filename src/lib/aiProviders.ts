import { N_ } from "./i18n";
import type { AiProviderKind } from "./types";

export interface ProviderKindInfo {
  kind: AiProviderKind;
  /** Name shown in the form, translated where shown. */
  label: string;
  /** Name a new provider of this kind gets. */
  name: string;
  baseUrl: string;
  /** Whether it needs an API key (local servers do not). */
  needsKey: boolean;
  /** Model filled in for a new provider; empty lets the user pick one. */
  model: string;
}

/** Kinds of providers, with what a new one starts with. */
export const PROVIDER_KINDS: ProviderKindInfo[] = [
  { kind: "anthropic", label: N_("Anthropic (Claude)"), name: "Claude", baseUrl: "https://api.anthropic.com", needsKey: true, model: "claude-opus-5-5" },
  { kind: "openAi", label: N_("OpenAI"), name: "OpenAI", baseUrl: "https://api.openai.com/v1", needsKey: true, model: "" },
  {
    kind: "gemini",
    label: N_("Google Gemini"),
    name: "Gemini",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
    needsKey: true,
    model: "",
  },
  { kind: "ollama", label: N_("Ollama (local)"), name: "Ollama", baseUrl: "http://localhost:11434/v1", needsKey: false, model: "" },
  {
    kind: "compatible",
    label: N_("Compatible con OpenAI (LM Studio, OpenRouter…)"),
    name: "Local",
    baseUrl: "http://localhost:1234/v1",
    needsKey: false,
    model: "",
  },
];

export function kindInfo(kind: AiProviderKind): ProviderKindInfo {
  return PROVIDER_KINDS.find((k) => k.kind === kind) ?? PROVIDER_KINDS[0]!;
}
