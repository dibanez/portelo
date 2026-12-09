// Portelo landing page: the interactive window in the hero and the download
// links, which point at the files of the latest release when GitHub answers.
"use strict";

const REPO = "dibanez/portelo";
const lang = document.documentElement.lang === "es" ? "es" : "en";

const TEXT = {
  en: {
    download: { linux: "Download for Linux", windows: "Download for Windows", macos: "Download for macOS" },
    fileTypes: { linux: "AppImage", windows: "installer", macos: "disk image" },
    published: (version, date) => `Latest version: ${version}, published ${date}.`,
    unread: (n) => (n === 1 ? "1 unread" : `${n} unread`),
    workspaces: [
      {
        name: "Personal",
        letter: "P",
        services: [
          { name: "Messages", color: "#2f8f83", host: "web.messages.example", kind: "chat", unread: 2,
            note: "Each service is a real web page with its own session, kept between restarts." },
          { name: "Mail", color: "#c2553a", host: "mail.example.com", kind: "mail", unread: 1,
            note: "Your personal mail account." },
          { name: "Calendar", color: "#3f6bc4", host: "calendar.example.com", kind: "board", unread: 0,
            note: "Services you are not looking at stay loaded in the background, or are unloaded to save memory." },
        ],
      },
      {
        name: "Work",
        letter: "W",
        services: [
          { name: "Team chat", color: "#7a4fb5", host: "team.chat.example", kind: "chat", unread: 3,
            note: "Unread counts come from the page title and add up per workspace, in the tray and in the window title." },
          { name: "Mail", color: "#c2553a", host: "mail.example.com", kind: "mail", unread: 0,
            note: "The same mail site as in Personal, signed in to your work account. The two sessions never mix." },
          { name: "Tickets", color: "#2c7fb8", host: "yourteam.tickets.example", kind: "board", unread: 0,
            note: "Links to another of your services open in that service instead of the browser." },
        ],
      },
      {
        name: "Home lab",
        letter: "H",
        services: [
          { name: "Dashboards", color: "#d0812a", host: "grafana.home.lan", kind: "bars", unread: 0,
            note: "Self-hosted apps are added by their address. A self-signed certificate can be trusted for this service only." },
          { name: "Containers", color: "#1d8c6b", host: "192.168.1.20:9443", kind: "board", unread: 0,
            note: "Each service can use its own proxy and user agent." },
          { name: "Repository", color: "#4a5568", host: "git.home.lan", kind: "mail", unread: 0,
            note: "Drag a service onto another workspace to move it, session included." },
        ],
      },
    ],
  },
  es: {
    download: { linux: "Descargar para Linux", windows: "Descargar para Windows", macos: "Descargar para macOS" },
    fileTypes: { linux: "AppImage", windows: "instalador", macos: "imagen de disco" },
    published: (version, date) => `Última versión: ${version}, publicada el ${date}.`,
    unread: (n) => (n === 1 ? "1 sin leer" : `${n} sin leer`),
    workspaces: [
      {
        name: "Personal",
        letter: "P",
        services: [
          { name: "Mensajes", color: "#2f8f83", host: "web.mensajes.example", kind: "chat", unread: 2,
            note: "Cada servicio es una página web real con su propia sesión, que se conserva al reiniciar." },
          { name: "Correo", color: "#c2553a", host: "mail.example.com", kind: "mail", unread: 1,
            note: "Tu cuenta de correo personal." },
          { name: "Calendario", color: "#3f6bc4", host: "calendar.example.com", kind: "board", unread: 0,
            note: "Los servicios que no estás mirando siguen cargados en segundo plano, o se descargan para ahorrar memoria." },
        ],
      },
      {
        name: "Trabajo",
        letter: "T",
        services: [
          { name: "Chat del equipo", color: "#7a4fb5", host: "equipo.chat.example", kind: "chat", unread: 3,
            note: "Los mensajes sin leer salen del título de la página y se suman por espacio, en la bandeja y en el título de la ventana." },
          { name: "Correo", color: "#c2553a", host: "mail.example.com", kind: "mail", unread: 0,
            note: "El mismo sitio de correo que en Personal, con tu cuenta del trabajo. Las dos sesiones no se mezclan nunca." },
          { name: "Incidencias", color: "#2c7fb8", host: "tuequipo.tickets.example", kind: "board", unread: 0,
            note: "Los enlaces a otro de tus servicios se abren en ese servicio, no en el navegador." },
        ],
      },
      {
        name: "Casa",
        letter: "C",
        services: [
          { name: "Paneles", color: "#d0812a", host: "grafana.casa.lan", kind: "bars", unread: 0,
            note: "Las aplicaciones autoalojadas se añaden por su dirección. Un certificado autofirmado se puede aceptar solo para este servicio." },
          { name: "Contenedores", color: "#1d8c6b", host: "192.168.1.20:9443", kind: "board", unread: 0,
            note: "Cada servicio puede usar su propio proxy y su propio agente de usuario." },
          { name: "Repositorio", color: "#4a5568", host: "git.casa.lan", kind: "mail", unread: 0,
            note: "Arrastra un servicio a otro espacio para moverlo, con su sesión." },
        ],
      },
    ],
  },
}[lang];

// ---------------------------------------------------------------------------
// Interactive window

const demo = {
  workspaces: TEXT.workspaces,
  workspace: 0,
  // Selected service per workspace, as the app remembers it.
  selected: TEXT.workspaces.map(() => 0),
};

function el(tag, attrs = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key === "style") node.style.cssText = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value);
  }
  for (const child of children) if (child) node.append(child);
  return node;
}

function initials(name) {
  const words = name.split(/\s+/).filter(Boolean);
  const letters = words.length > 1 ? words[0][0] + words[1][0] : name.slice(0, 2);
  return letters.charAt(0).toUpperCase() + letters.slice(1).toLowerCase();
}

function countBadge(n) {
  return n > 0 ? el("span", { class: "count", "aria-hidden": "true", text: String(n) }) : null;
}

function workspaceUnread(ws) {
  return ws.services.reduce((sum, s) => sum + s.unread, 0);
}

function line(width, extra = "") {
  return el("span", { class: `sk sk-line ${extra}`, style: `width:${width}%` });
}

function fakePage(kind, color) {
  switch (kind) {
    case "chat":
      return el("div", { class: "sk-stack" }, [
        el("div", { class: "sk-bubble" }, [line(80), line(55)]),
        el("div", { class: "sk-bubble mine" }, [line(70)]),
        el("div", { class: "sk-bubble" }, [line(90), line(75), line(30)]),
        el("div", { class: "sk-bubble mine" }, [line(60), line(85)]),
      ]);
    case "mail":
      return el(
        "div",
        {},
        [0, 1, 2, 3, 4, 5].map((i) =>
          el("div", { class: `sk-mail${i === 0 ? " unread" : ""}` }, [
            el("span", { class: "sk sk-dot", style: i === 0 ? `background:${color};opacity:.35` : "" }),
            el("div", {}, [line(35 + ((i * 17) % 40)), line(70 - ((i * 11) % 30))]),
            el("span", { class: "sk sk-line", style: "width:2.5rem" }),
          ]),
        ),
      );
    case "bars":
      return el("div", {}, [
        el("div", { class: "sk-row" }, [line(30), line(15)]),
        el(
          "div",
          { class: "sk-bars" },
          [45, 62, 38, 80, 70, 92, 55, 66, 48, 74, 88, 60].map((h, i) =>
            el("span", { style: `height:${h}%;background:${color};opacity:${i % 3 === 2 ? 0.9 : 0.35}` }),
          ),
        ),
      ]);
    default:
      return el(
        "div",
        { class: "sk-board" },
        [3, 2, 2].map((cards, col) =>
          el("div", { class: "sk-stack" }, [
            line(50),
            ...Array.from({ length: cards }, (_, i) =>
              el("div", { class: "sk-card" }, [
                line(85 - ((col + i) * 13) % 40),
                line(50),
                i === 0 && col === 1 ? el("span", { class: "sk sk-line", style: `width:30%;background:${color};opacity:.45` }) : null,
              ]),
            ),
          ]),
        ),
      );
  }
}

function renderDemo(focus) {
  const root = document.getElementById("demo");
  if (!root) return;
  const ws = demo.workspaces[demo.workspace];
  const service = ws.services[demo.selected[demo.workspace]];
  const total = demo.workspaces.reduce((sum, w) => sum + workspaceUnread(w), 0);

  root.querySelector(".titlebar").textContent = total > 0 ? `(${total}) Portelo` : "Portelo";

  const rail = root.querySelector(".rail");
  rail.replaceChildren(
    ...demo.workspaces.map((w, i) => {
      const unread = workspaceUnread(w);
      const label = unread > 0 ? `${w.name}, ${TEXT.unread(unread)}` : w.name;
      return el(
        "button",
        {
          class: "tile",
          type: "button",
          "aria-pressed": String(i === demo.workspace),
          "aria-label": label,
          title: w.name,
          onclick: () => {
            demo.workspace = i;
            openService(demo.selected[i], "tile");
          },
        },
        [document.createTextNode(w.letter), countBadge(unread)],
      );
    }),
  );

  const sidebar = root.querySelector(".sidebar");
  sidebar.replaceChildren(
    el("div", { class: "sidebar-title", text: ws.name }),
    ...ws.services.map((s, i) =>
      el(
        "button",
        {
          class: "service",
          type: "button",
          "aria-pressed": String(i === demo.selected[demo.workspace]),
          "aria-label": s.unread > 0 ? `${s.name}, ${TEXT.unread(s.unread)}` : s.name,
          title: s.name,
          onclick: () => openService(i, "service"),
        },
        [
          el("span", { class: "avatar", style: `background:${s.color}`, "aria-hidden": "true", text: initials(s.name) }),
          el("span", { class: "name", text: s.name }),
          countBadge(s.unread),
        ],
      ),
    ),
  );

  root.querySelector(".address").textContent = `https://${service.host}/`;
  const page = root.querySelector(".page");
  page.replaceChildren(fakePage(service.kind, service.color), el("p", { class: "page-label", text: service.note }));
  page.classList.remove("enter");
  void page.offsetWidth;
  page.classList.add("enter");

  if (focus === "tile") rail.children[demo.workspace]?.focus();
  if (focus === "service") sidebar.querySelectorAll(".service")[demo.selected[demo.workspace]]?.focus();
}

let readTimer = 0;

function openService(index, focus) {
  demo.selected[demo.workspace] = index;
  renderDemo(focus);
  // Opening a service reads it: its count clears a moment later.
  clearTimeout(readTimer);
  const service = demo.workspaces[demo.workspace].services[index];
  if (service.unread > 0) {
    readTimer = setTimeout(() => {
      service.unread = 0;
      renderDemo(document.activeElement?.closest?.("#demo .rail") ? "tile" : document.activeElement?.closest?.("#demo .sidebar") ? "service" : undefined);
    }, 1200);
  }
}

renderDemo();

// ---------------------------------------------------------------------------
// Downloads

function detectPlatform() {
  const hint = (navigator.userAgentData?.platform || navigator.platform || navigator.userAgent || "").toLowerCase();
  const ua = navigator.userAgent.toLowerCase();
  if (/android|iphone|ipad|ipod/.test(ua)) return null;
  if (hint.includes("win")) return "windows";
  if (hint.includes("mac")) return "macos";
  if (hint.includes("linux") || hint.includes("x11")) return "linux";
  return null;
}

const ASSETS = {
  appimage: /\.AppImage$/,
  deb: /_amd64\.deb$/,
  flatpak: /\.flatpak$/,
  snap: /\.snap$/,
  windows: /-setup\.exe$/,
  dmg: /\.dmg$/,
};

const PRIMARY = { linux: "appimage", windows: "windows", macos: "dmg" };

function formatSize(bytes) {
  return `${Math.round(bytes / 1048576)} MB`;
}

const platform = detectPlatform();
const hero = document.getElementById("hero-download");

if (platform) {
  document.getElementById(`platform-${platform}`)?.classList.add("current");
  if (hero) hero.querySelector("span").textContent = TEXT.download[platform];
}

fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: "application/vnd.github+json" } })
  .then((response) => (response.ok ? response.json() : Promise.reject(new Error(`GitHub answered ${response.status}`))))
  .then((release) => {
    const found = {};
    for (const asset of release.assets || []) {
      for (const [key, pattern] of Object.entries(ASSETS)) {
        if (pattern.test(asset.name)) found[key] = asset;
      }
    }
    for (const [key, asset] of Object.entries(found)) {
      const link = document.querySelector(`[data-asset="${key}"]`);
      if (!link) continue;
      link.href = asset.browser_download_url;
      link.append(" ", el("small", { text: formatSize(asset.size) }));
    }
    if (platform && hero && found[PRIMARY[platform]]) hero.href = found[PRIMARY[platform]].browser_download_url;

    const version = release.tag_name.replace(/^v/, "");
    const date = new Intl.DateTimeFormat(lang, { day: "numeric", month: "long", year: "numeric" }).format(
      new Date(release.published_at),
    );
    for (const note of document.querySelectorAll("[data-release]")) note.textContent = TEXT.published(version, date);
  })
  .catch(() => {
    // The links already point at the releases page, which lists every file.
  });
