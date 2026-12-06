import { ref } from "vue";
import en from "./locales/en";
import type { Language } from "./types";

/**
 * Translation of the interface. Spanish is the source language: texts are
 * written in Spanish inside `t(text)`, and `locales/en.ts` maps each of them
 * to English. The contract test checks that every text has a translation.
 */
export const language = ref<Language>("es");

const DICTIONARIES: Record<Language, Record<string, string>> = { es: {}, en };

/** `{name}` placeholders are replaced with `params`. */
export function t(text: string, params?: Record<string, string | number>): string {
  const translated = DICTIONARIES[language.value][text] ?? text;
  if (!params) return translated;
  return translated.replace(/\{(\w+)\}/g, (match, key: string) => (key in params ? String(params[key]) : match));
}

/**
 * Marks a text for translation without translating it yet, for texts kept in
 * tables (error messages, catalog categories) and translated where shown.
 */
export function N_<T extends string>(text: T): T {
  return text;
}

/** BCP 47 tag for number and date formatting. */
export function localeTag(): string {
  return language.value === "en" ? "en-GB" : "es-ES";
}

export function setLanguage(next: Language): void {
  language.value = next;
  document.documentElement.lang = next;
}
