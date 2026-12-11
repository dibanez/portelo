import { N_, t } from "./i18n";
import {
  siAsana,
  siClaude,
  siConfluence,
  siDiscord,
  siElement,
  siGitea,
  siGithub,
  siGitlab,
  siGmail,
  siGooglecalendar,
  siGooglechat,
  siGoogledrive,
  siGooglegemini,
  siGrafana,
  siHomeassistant,
  siInstagram,
  siJira,
  siLinear,
  siMastodon,
  siMattermost,
  siMessenger,
  siNextcloud,
  siNotion,
  siPortainer,
  siProtonmail,
  siRocketdotchat,
  siTelegram,
  siTrello,
  siUptimekuma,
  siWhatsapp,
  siX,
  type SimpleIcon,
} from "simple-icons";

/**
 * Built-in list of common web services, so most services can be added
 * without typing a URL. It is plain local data: nothing is downloaded.
 *
 * Three kinds of entry:
 * - fixed `url`: the service has one public address.
 * - `site`: the address depends on the customer's site name
 *   (e.g. https://{site}.atlassian.net); the user only types that name.
 * - `selfHosted`: each install has its own address; the user types it.
 *
 * Logos come from Simple Icons (CC0, bundled, tree-shaken). Brands missing
 * there use the icon their own site declares, downloaded by Rust.
 */
export interface CatalogEntry {
  id: string;
  name: string;
  category: CatalogCategory;
  /** Brand-like colour for the avatar. */
  color: string;
  url?: string;
  site?: { template: string; label: string; placeholder: string };
  selfHosted?: { placeholder: string };
  /** Extra words that should match the search box. */
  keywords?: string;
  /** Bundled logo. */
  icon?: SimpleIcon;
  /** Page to take the icon from when there is no bundled logo and the app
   * URL hides it behind a login. Defaults to the service URL. */
  iconPage?: string;
}

export type CatalogCategory =
  | "Mensajería"
  | "Correo y calendario"
  | "Productividad"
  | "Desarrollo"
  | "Inteligencia artificial"
  | "Redes sociales"
  | "Autoalojados";

export const CATEGORIES: CatalogCategory[] = [
  N_("Mensajería"),
  N_("Correo y calendario"),
  N_("Productividad"),
  N_("Desarrollo"),
  N_("Inteligencia artificial"),
  N_("Redes sociales"),
  N_("Autoalojados"),
];

export const CATALOG: CatalogEntry[] = [
  // Messaging
  // Version K: version A does not scroll its chats in Portelo on Linux.
  { id: "telegram", icon: siTelegram, name: "Telegram", category: "Mensajería", color: "#2aabee", url: "https://web.telegram.org/k/" },
  { id: "whatsapp", icon: siWhatsapp, name: "WhatsApp", category: "Mensajería", color: "#25d366", url: "https://web.whatsapp.com/" },
  { id: "slack", iconPage: "https://slack.com/", name: "Slack", category: "Mensajería", color: "#e8a3d6", url: "https://app.slack.com/client" },
  { id: "discord", icon: siDiscord, name: "Discord", category: "Mensajería", color: "#8c93f5", url: "https://discord.com/app" },
  { id: "teams", name: "Microsoft Teams", category: "Mensajería", color: "#9ea2ec", url: "https://teams.microsoft.com/", keywords: "office 365" },
  { id: "google-chat", icon: siGooglechat, name: "Google Chat", category: "Mensajería", color: "#5bb974", url: "https://chat.google.com/" },
  { id: "messenger", icon: siMessenger, name: "Messenger", category: "Mensajería", color: "#6aa8ff", url: "https://www.messenger.com/", keywords: "facebook" },
  { id: "element", icon: siElement, name: "Element", category: "Mensajería", color: "#3cd3a6", url: "https://app.element.io/", keywords: "matrix" },
  // Mail and calendar
  { id: "gmail", icon: siGmail, name: "Gmail", category: "Correo y calendario", color: "#f28b82", url: "https://mail.google.com/", keywords: "google correo" },
  { id: "google-calendar", icon: siGooglecalendar, name: "Google Calendar", category: "Correo y calendario", color: "#8ab4f8", url: "https://calendar.google.com/", keywords: "calendario" },
  { id: "outlook", name: "Outlook", category: "Correo y calendario", color: "#62a8ea", url: "https://outlook.live.com/mail/", keywords: "hotmail correo personal" },
  { id: "outlook-365", name: "Outlook (Microsoft 365)", category: "Correo y calendario", color: "#62a8ea", url: "https://outlook.office.com/mail/", keywords: "office trabajo correo" },
  { id: "proton-mail", icon: siProtonmail, name: "Proton Mail", category: "Correo y calendario", color: "#a58cf5", url: "https://mail.proton.me/", keywords: "correo" },
  // Productivity
  { id: "google-drive", icon: siGoogledrive, name: "Google Drive", category: "Productividad", color: "#fbbc04", url: "https://drive.google.com/", keywords: "docs" },
  { id: "notion", icon: siNotion, name: "Notion", category: "Productividad", color: "#d9d4cb", url: "https://www.notion.so/" },
  { id: "trello", icon: siTrello, name: "Trello", category: "Productividad", color: "#4fa3f7", url: "https://trello.com/" },
  { id: "asana", icon: siAsana, name: "Asana", category: "Productividad", color: "#f6847a", url: "https://app.asana.com/" },
  { id: "jira", icon: siJira, name: "Jira", category: "Productividad", color: "#579dff", keywords: "atlassian", site: { template: "https://{site}.atlassian.net/jira/", label: N_("Sitio de Atlassian"), placeholder: N_("miempresa") } },
  { id: "confluence", icon: siConfluence, name: "Confluence", category: "Productividad", color: "#579dff", keywords: "atlassian wiki", site: { template: "https://{site}.atlassian.net/wiki/", label: N_("Sitio de Atlassian"), placeholder: N_("miempresa") } },
  // Development
  { id: "github", icon: siGithub, name: "GitHub", category: "Desarrollo", color: "#c9d1d9", url: "https://github.com/" },
  { id: "gitlab", icon: siGitlab, name: "GitLab", category: "Desarrollo", color: "#fc9a6b", url: "https://gitlab.com/" },
  { id: "linear", icon: siLinear, name: "Linear", category: "Desarrollo", color: "#9da3f0", url: "https://linear.app/" },
  // AI
  { id: "chatgpt", name: "ChatGPT", category: "Inteligencia artificial", color: "#74c7a8", url: "https://chatgpt.com/", keywords: "openai" },
  { id: "claude", icon: siClaude, name: "Claude", category: "Inteligencia artificial", color: "#e8a077", url: "https://claude.ai/", keywords: "anthropic" },
  { id: "gemini", icon: siGooglegemini, name: "Gemini", category: "Inteligencia artificial", color: "#8ab4f8", url: "https://gemini.google.com/", keywords: "google" },
  // Social
  { id: "linkedin", name: "LinkedIn", category: "Redes sociales", color: "#5aa7e0", url: "https://www.linkedin.com/messaging/" },
  { id: "x", icon: siX, name: "X", category: "Redes sociales", color: "#cfd9de", url: "https://x.com/", keywords: "twitter" },
  { id: "instagram", icon: siInstagram, name: "Instagram", category: "Redes sociales", color: "#f58fb5", url: "https://www.instagram.com/direct/inbox/" },
  { id: "mastodon", icon: siMastodon, name: "Mastodon", category: "Redes sociales", color: "#8c8cff", selfHosted: { placeholder: "https://mastodon.social" }, keywords: "fediverso" },
  // Self-hosted
  { id: "grafana", icon: siGrafana, name: "Grafana", category: "Autoalojados", color: "#f9a03f", selfHosted: { placeholder: "http://grafana.lan:3000" } },
  { id: "dokploy", name: "Dokploy", category: "Autoalojados", color: "#b4b9c4", selfHosted: { placeholder: N_("https://dokploy.miempresa.com") } },
  { id: "portainer", icon: siPortainer, name: "Portainer", category: "Autoalojados", color: "#3bc4ea", selfHosted: { placeholder: "https://portainer.lan:9443" }, keywords: "docker" },
  { id: "mattermost", icon: siMattermost, name: "Mattermost", category: "Autoalojados", color: "#6f9bf2", selfHosted: { placeholder: N_("https://chat.miempresa.com") }, keywords: "chat" },
  { id: "rocket-chat", icon: siRocketdotchat, name: "Rocket.Chat", category: "Autoalojados", color: "#f5455c", selfHosted: { placeholder: N_("https://chat.miempresa.com") }, keywords: "chat" },
  { id: "nextcloud", icon: siNextcloud, name: "Nextcloud", category: "Autoalojados", color: "#4ab3f4", selfHosted: { placeholder: N_("https://cloud.miempresa.com") } },
  { id: "gitea", icon: siGitea, name: "Gitea", category: "Autoalojados", color: "#7cc56f", selfHosted: { placeholder: N_("https://git.miempresa.com") }, keywords: "forgejo git" },
  { id: "home-assistant", icon: siHomeassistant, name: "Home Assistant", category: "Autoalojados", color: "#41bdf5", selfHosted: { placeholder: "http://homeassistant.local:8123" } },
  { id: "uptime-kuma", icon: siUptimekuma, name: "Uptime Kuma", category: "Autoalojados", color: "#5cdd8b", selfHosted: { placeholder: "http://kuma.lan:3001" }, keywords: "monitor" },
];

export function catalogEntry(id: string | null | undefined): CatalogEntry | undefined {
  return id ? CATALOG.find((entry) => entry.id === id) : undefined;
}

/** Case- and accent-insensitive search over name, category and keywords. */
export function searchCatalog(query: string): CatalogEntry[] {
  const normalize = (text: string) =>
    text
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .toLowerCase();
  const terms = normalize(query).split(/\s+/).filter(Boolean);
  if (terms.length === 0) return CATALOG;
  return CATALOG.filter((entry) => {
    const haystack = normalize(`${entry.name} ${entry.category} ${t(entry.category)} ${entry.keywords ?? ""} ${entry.url ?? ""}`);
    return terms.every((term) => haystack.includes(term));
  });
}

/** Builds the URL of a `site` entry from the site name the user typed. */
export function siteUrl(entry: CatalogEntry, site: string): string {
  const clean = site
    .trim()
    .toLowerCase()
    .replace(/^https?:\/\//, "")
    .replace(/\.atlassian\.net.*$/, "")
    .replace(/[^a-z0-9-]/g, "");
  return entry.site ? entry.site.template.replace("{site}", clean) : "";
}
