<p align="center">
  <img src="assets/portelo-icon.svg" width="96" height="96" alt="Portelo logo">
</p>

<h1 align="center">Portelo</h1>

<p align="center"><strong>Your web services, in a single window.</strong></p>

<p align="center">
  English · <a href="README.es.md">Español</a>
</p>

<p align="center">
  <a href="https://dibanez.github.io/portelo/">Website and downloads</a>
</p>

Portelo is an open source desktop app that brings web services such as Slack, Telegram, Grafana or your internal dashboards together in one window. Services are grouped into workspaces, and you can sign in to several accounts of the same service at once: each one gets its own isolated, persistent browser profile.

It is built with **Rust + Tauri 2** (window and webviews) and **Vue 3 + TypeScript + Vite + Tailwind CSS** (interface). Linux (Ubuntu) is the main platform; Windows has been tried on a real machine and macOS not yet (see [Platform support](#platform-support)).

> **Status:** early MVP (0.1). The interface is available in English and Spanish.

## Features

- **Workspaces.** Create, rename, delete and switch between workspaces; right-click its name in the sidebar to edit it. When deleting a workspace that has services, you choose whether to move them to another workspace (sessions are kept) or delete them together with their profiles. Each workspace can have its own **logo** (PNG, SVG, JPEG, WebP, GIF or ICO, up to 512 KB). Drag workspaces to reorder them (or use *Move up* / *Move down* in their menu), drag services to reorder them, and drop a service on another workspace, or on a service of another workspace, to move it there with its session.
- **Service catalog.** Add services from a searchable list (Telegram, WhatsApp, Slack, Teams, Gmail, Notion, GitHub, ChatGPT…) without typing URLs. Jira and Confluence only ask for your Atlassian site name, and self-hosted apps (Grafana, Dokploy, Portainer, Nextcloud…) ask for the address of your installation. Anything else can be added by URL. The catalog is a local list (`src/lib/catalog.ts`); nothing is downloaded.
- **Multiple accounts.** Every service has a stable ID and its own persistent profile (cookies, localStorage, IndexedDB, cache). The same URL can be added several times, and renaming, moving or restarting never changes the profile.
- **Real icons.** Most catalog services show a bundled logo from [Simple Icons](https://simpleicons.org) (CC0). The rest, and services added by URL, use the icon their own website declares, downloaded and validated by the Rust backend. On Linux, if a site does not allow the download, the favicon WebKit loads is captured instead. You can also choose your own icon for any service in *Edit service* (same formats and limit as workspace logos); it replaces the others.
- **Lazy loading.** On startup only the selected service is loaded; others are created the first time you open them and kept in the background. *Unload view* destroys a webview to free memory while keeping its session on disk. In *Settings* (the gear at the bottom of the sidebar) hidden services can be unloaded automatically after 15, 30, 60 or 120 minutes without being shown; an unloaded service gives no notifications, so *Keep always loaded* in a service's menu exempts it (services with a download or a microphone request in progress are never unloaded). *Settings* also shows the memory used by Portelo and its web engine processes, with a button to unload every hidden view at once. WebKitGTK does not tell which process belongs to which service, so memory is shown as a total.
- **Toolbar.** Back and forward, reload, find in page, open in the system browser and unload. The mouse's back and forward buttons also work inside a service. Failed loads show an error card with *Retry* and *Open in browser*. The zoom level of each service is shown there when it is not 100 %.
- **A single sidebar** with the workspaces and, under each one, its services. A workspace folds to hide its services and then shows their unread count; the workspace of the service on screen is always open. The whole sidebar folds to a column of icons with their status and unread counts. Both choices are remembered.
- **Unread counter** taken from page titles such as `(3) WhatsApp` or `Inbox (3) - …`, shown per service, per workspace, in the tray and in the window title.
- **System tray.** The tray icon lists the workspaces (with their `Ctrl+1…9` shortcuts), *Show Portelo* and *Quit*, and shows the total unread count. When the desktop shows tray icons, closing the window keeps Portelo running in the background; launching Portelo again also brings the window back. On GNOME the tray needs the *AppIndicator* extension (enabled by default on Ubuntu); without it, closing the window quits as usual.
- **Keyboard shortcuts**, also while a service has the focus:

  | Shortcut | Action |
  | --- | --- |
  | `Ctrl+1` … `Ctrl+9` | Go to workspace 1…9 |
  | `Ctrl+Tab` / `Ctrl+Shift+Tab` (or `Ctrl+PgDn` / `Ctrl+PgUp`) | Next / previous service |
  | `Ctrl+R` or `F5` | Reload the service |
  | `Ctrl+F` | Find in page (`Enter` / `Shift+Enter` move between matches, `Esc` closes) |
  | `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / out / reset; the level is saved per service |
  | `Alt+←` / `Alt+→` | Back / forward |
  | `Ctrl+K` | Quick switcher: type part of a service's name, address or workspace and press `Enter` |
  | `Ctrl+J` | Show or hide the AI assistant |

- **Notifications.** Services show their own desktop notifications; clicking one opens its service. Each service can be silenced from its menu (a crossed bell marks it), and *Do not disturb* (the bell at the bottom of the sidebar, or the tray menu) silences them all. The menu can also mute a service's sound (a crossed speaker marks it).
- **Notification hours per workspace.** Editing a workspace lets you choose the days and hours its services may notify; outside them their notifications are not shown and a crossed bell next to the workspace name says so. If the end is earlier than the start, the hours run until that time the next day.
- **Pomodoro.** The timer at the bottom of the sidebar starts focus time (25 minutes by default) followed by a break (5), and shows the countdown. During focus time only the services marked *Notify during focus* in their menu notify. The lengths are set in Settings.
- **Reminders.** Things like "Call Ana" or "Send the report to Luis", with or without a date and time, that can repeat (daily, Monday to Friday, weekly or monthly) and be linked to a service to open it from the alert. When one is due, Portelo shows a notification (even with *Do not disturb* on) and a bar above the service to open it, snooze it or mark it done.
- **Disable a service** from its menu to keep it, with its session, without loading it: it shows nothing and gives no notifications until you enable it again.
- **Microphone and camera** for calls. The first time a service asks, Portelo asks you in a bar above the page, naming the service and the site; the answer can be remembered for that service and that site, and changed later in *Edit service* (ask every time, always allow, always deny). Screen sharing is not available yet.
- **Self-signed certificates.** When a service's server has a certificate WebKit rejects (self-signed, from a private authority, expired, for another name), the error card shows why, who it was issued to and by, its expiry and its SHA-256 fingerprint. After checking the fingerprint you can trust that exact certificate for that host in that service only; other services, and any other certificate for the same host, are still rejected. If a trusted certificate changes, Portelo warns before you accept the new one. Trusted certificates are listed, and can be removed, in *Edit service*; a removed one stops being accepted when Portelo restarts.
- **Proxy and user agent per service.** In *Edit service* → *Advanced network*, a service can go through its own HTTP, HTTPS or SOCKS proxy (addresses on this computer never do) and announce another user agent, for sites that turn away unknown browsers.
- **Duplicate a service** from its menu to add a second account of the same site: the copy (*Slack 2*) keeps the address, the options and the icon, and starts signed out with a session of its own.
- **Clear a service's data** from its menu (*Clear data…*) to sign out and delete its cookies, cache and stored data, and open its start page again, keeping the service and its settings.
- **Custom CSS and JavaScript per service.** In *Edit service* → *Custom CSS and JavaScript*, a style sheet and a script (up to 64 KB each) are added to the pages of the service's own site, never to other sites it opens or to embedded frames; saving reloads the page. The script can read and change everything you do in the service, so only paste code you understand.
- **Password lock.** *Settings* → *Lock password* makes Portelo ask for a password when it opens and when you lock it with the padlock at the bottom of the sidebar; until then no service is shown or loaded. The password is stored as an Argon2 hash in the `lock` file and cannot be recovered. It guards against someone glancing at your screen, not against someone using your computer account: profiles are not encrypted, notifications still arrive, and deleting the `lock` file removes the password.
- **AI assistant.** The sparkle in the toolbar (or `Ctrl+J`) opens a chat panel next to the service, like the assistant extensions of browsers. Connect the AI you prefer: Anthropic (Claude), OpenAI, Google Gemini, a local model with Ollama, or any server with the OpenAI API (LM Studio, llama.cpp, vLLM, OpenRouter…); you can add several and switch between them. Answers show their formatting (lists, tables, code with a copy button, links that open in the browser or in the matching service), and the panel can be widened by dragging its edge. Quick actions summarise the page, list what is pending, draft a reply or explain, translate or improve the text you selected, which goes along with your next message. Each service can also have its own instructions ("answer formally"), kept in mind in every conversation. It can read the page of the service on screen (its text, what you selected, its links, buttons and fields) and act on it: click, type, press keys and scroll. What it may do is chosen per service: no access to the page, only read it, act when you approve each action (the default), or act without asking. Page content goes to the provider you chose only when you ask something with access on; it is treated as data, and the model is told not to follow instructions written in pages, but a page can still try to trick it, so keep *act without asking* for services you trust. API keys are stored in the `ai-keys.json` file, readable by your user only, and never reach the interface; conversations are kept in memory and forgotten when Portelo closes.
- **Outside agents (MCP).** Agents such as Claude Code can use your open services through the [Model Context Protocol](https://modelcontextprotocol.io): read a page, list its controls, click, type, press keys and scroll, with the session you already have. Turn it on with the plug in the assistant panel, tick the services to share, and connect the agent with the command shown there (`claude mcp add --transport http portelo http://127.0.0.1:47821/mcp --header "Authorization: Bearer …"`); any MCP client with the HTTP transport works. Each shared service keeps its assistant access: with *act when I approve*, every action of the agent waits for *Allow* in a bar of Portelo's window, and the panel lists what agents did lately. It is off by default and only answers on this computer.
- **Links between services.** A link that would open in the browser but points to the site of another of your services (a Jira issue linked from Slack, say) opens in that service, preferring one in the same workspace. It can be turned off in *Settings*.
- **Downloads.** Files are saved to your downloads folder (never overwriting an existing file) and announced in a bar above the content, with *Open* and *Show in folder*. *Open* is only offered for documents, images, audio, video and archives; any other file (programs, scripts, macro-enabled documents, HTML…) is only shown in its folder.
- **Export and import.** *Settings* → *Configuration backup* saves your workspaces, services (with their options, chosen icons and trusted certificates) and the general settings to a JSON file in your downloads folder, to take them to another computer. Sessions are never included, so you sign in again after importing. Importing shows what will be added first and never deletes anything: a workspace joins an existing one with the same name, and services you already have are left out, so importing the same file twice adds nothing. The settings in the file are only applied if you tick it, and those tied to one computer (launch at login, update checks) are never exported. Every value is checked as if you had typed it. Options that lower a protection (a trusted certificate, the microphone and camera allowed without asking, a proxy, custom CSS or JavaScript) are listed one by one in the preview and left out unless you choose to keep them, so a file from someone else cannot quietly make a service trust their certificate or send its traffic through their proxy.
- **Launch at login.** *Settings* can open Portelo when you log in. It then waits in the tray if the desktop shows one, and opens its window otherwise. On Linux this is an entry in `~/.config/autostart`; inside a Flatpak it is requested from the Background portal.
- **Updates.** Published AppImages (and the Windows and macOS builds) look for a new version once a day and offer to install it and restart. Updates are signed, and the signature must name the version being installed, so an older release cannot be passed off as a new one. Packages (`.deb`, Flatpak, Snap) are updated by their package manager: they look for a new version too, and the bar says how to get it and opens the release page. Automatic checks can be turned off in *Settings*, which also shows the version and has *Check now*.
- **English and Spanish.** The interface, the tray menu and popup window titles follow the system language (Spanish when it is Spanish, English otherwise), or the one chosen in *Settings*.
- **Dark mode.** *Settings* offers a light, dark or system theme. It also sets the window's title bar and the colour scheme pages see, so services with their own dark mode follow it.

Not in scope yet: sync between devices, a public integrations catalog and unified notifications.

## Getting started

### Requirements (Ubuntu)

Tested on Ubuntu 26.04; 22.04 or later should work the same way.

```bash
# System dependencies for Tauri 2 (WebKitGTK 4.1)
sudo apt update
sudo apt install -y build-essential curl wget file pkg-config \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev \
  libssl-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev

# Rust 1.88 or later
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup update stable

# Node.js 20 or later (for example with nvm)
nvm install 22
```

### Build and run

```bash
npm install

# Start Vite and the app with hot reload
npm run tauri dev

# .deb and AppImage packages in src-tauri/target/release/bundle/
npm run tauri build

# Binary only, without packaging (handy for testing)
npm run tauri build -- --debug --no-bundle
```

### Tests

```bash
npm run typecheck                                     # vue-tsc (app and tests)
npm test                                              # frontend unit tests (Vitest)
cd src-tauri && cargo test                            # Rust unit and IPC tests
cd src-tauri && cargo clippy --all-targets -- -D warnings
npm run test:e2e                                      # end-to-end, needs tauri-driver
```

[docs/testing.md](docs/testing.md) describes each test level and how to run the end-to-end tests; [docs/manual-testing.md](docs/manual-testing.md) covers what still needs real accounts.

## Data storage

| Path (Linux) | Contents |
| --- | --- |
| `~/.local/share/app.portelo.desktop/config.json` | Versioned configuration (`"version": 1`): workspaces, services, order and selection |
| `~/.local/share/app.portelo.desktop/profiles/<id>/` | Browser profile of each service |
| `~/.local/share/app.portelo.desktop/icons/` | Downloaded icons of services without a bundled logo |
| `~/.local/share/app.portelo.desktop/workspace-logos/` | Logos chosen for workspaces |
| `~/.local/share/app.portelo.desktop/custom-icons/` | Icons chosen for services |
| `~/.local/share/app.portelo.desktop/ui/` | Web storage of the interface itself |
| `~/.local/share/app.portelo.desktop/lock` | Argon2 hash of the lock password, if one is set |
| `~/.local/share/app.portelo.desktop/ai-keys.json` | API keys of the AI providers (mode `0600` on Linux and macOS) |
| `~/.local/share/app.portelo.desktop/mcp-token` | Token outside agents must send (mode `0600` on Linux and macOS) |
| `~/.local/share/app.portelo.desktop/logs/` | Application log |

- The configuration is written atomically (temporary file + `rename`).
- A damaged `config.json`, or one from a newer version, is moved aside as `config.json.backup-<timestamp>`; the app starts with an empty configuration and tells you.
- Deleting a service deletes its profile folder. If that fails (files in use), it is retried on the next start (`pendingProfileDeletions`).
- `PORTELO_DATA_DIR=/some/path` overrides the data directory, which is useful for testing without touching your real sessions.

## Architecture

```
src/                     Vue interface (sidebar of workspaces and services, toolbar, dialogs)
  lib/api.ts             Typed calls to the Rust commands, and events
  lib/store.ts           Reactive state and actions
  lib/messages.ts        User-facing error texts, mapped from stable error codes
  lib/catalog.ts         Local catalog of known services
src-tauri/src/
  lib.rs                 Multi-webview main window and command registration
  commands.rs            Commands the interface can invoke
  config.rs              Versioned JSON configuration, repair, profiles
  validation.rs          URL and name normalization and validation
  views.rs               Lifecycle of the service webviews
  navigation.rs          Navigation and new-window policies
  icons.rs               Icon discovery, validation and cache; workspace logos
  downloads.rs           Downloads of the services and which ones may be opened
  shortcuts.rs           Keyboard shortcuts caught inside service webviews
  tray.rs                Tray icon, its menu and the unread count
  zoom.rs                Per-service zoom levels
  media.rs               Microphone and camera requests and their prompts
  linux_layout.rs        Placement of child webviews on GTK (see below)
src-tauri/capabilities/  Tauri permissions (local interface only)
tests/unit/              Frontend unit tests (Vitest)
tests/e2e/               End-to-end tests (WebDriver)
tests/manual/            Local test page and server (isolation test, E2E)
docs/                    Additional documentation
```

### Child webviews and profiles

The main window is created with `WindowBuilder` and hosts several webviews (`Window::add_child`, Tauri 2 `unstable` feature):

- `main`: Portelo's local interface, covering the whole window.
- `service-<uuid>`: one per loaded service, placed over the content area measured by the interface (`ResizeObserver` → `set_content_bounds`).

Each service uses `WebviewBuilder::data_directory(profiles/<uuid>)`. On Linux, wry creates one WebKitGTK `WebsiteDataManager` per directory, with cookies persisted in `profiles/<uuid>/cookies`. Because the path depends on the UUID rather than on the name, workspace or order, sessions survive renaming, moving and restarting.

**Linux layout.** Tauri 2.12 packs every child webview into the window's vertical `GtkBox`, where `Webview::set_bounds` has no effect. `linux_layout.rs` wraps the main webview in a `GtkOverlay` and reparents each service webview into it, positioning it through the `get-child-position` signal. Windows and macOS use `set_bounds` directly.

**Dialogs above webviews.** Service webviews are native views and are always drawn above the interface's HTML. When a dialog, or a menu that overlaps the content, opens, the interface calls `set_overlay_open(true)` and the backend hides the active view until it closes.

### Security model

- Commands are declared in the `AppManifest` (`build.rs`), so they are subject to the ACL. The only capability (`capabilities/main.json`) applies to the `main` webview alone and has no `remote` entry: remote pages match no capability and cannot invoke commands. Every command also checks that the caller is the `main` webview, as a second barrier.
- Every URL received from the interface is validated in Rust: `http`/`https` only, with a host, without embedded credentials, at most 2048 characters and not on a port that browsers block. A missing scheme becomes `https://` (`http://` for `localhost` and `127.x`).
- *Open in browser* opens the URL stored in the configuration, never one sent by the interface. The `opener` plugin is only used from Rust.
- The interface runs under a strict CSP with no remote resources. Fonts (Inter and Manrope, SIL OFL) are bundled, and icons and logos reach the interface as `data:` URLs.
- **Icon downloads** are restricted for public services: no request can reach your network (loopback, private, link-local, CGNAT, multicast, IPv6 forms embedding an internal IPv4 such as NAT64 or 6to4, `.local`/`.lan` names…). IPs are filtered at DNS resolution (covering redirects and DNS rebinding), literal IPs are checked on every hop, and the system proxy is bypassed. A service only counts as internal if its name is local or all its IPs are internal, *and* the server that delivered the page had an internal address on the actual connection. Icons are limited to 512 KB and their format is checked from the bytes.
- **Workspace logos** are validated the same way: size limit, and format detected from the content, never from the file name. So are the icons chosen for services.
- **Navigation inside a service** allows `http`, `https`, `about` and `blob`. Top-level `data:` navigation is blocked, since it can draw a fake form with no origin to show. `mailto:` and `tel:` open in the system app; any other scheme is blocked.
- **New windows** (`target=_blank`, `window.open`):
  - Sign-in popups (`about:blank`, commonly used for OAuth, and known identity providers such as `accounts.google.com`, `login.microsoftonline.com`, `appleid.apple.com` or `github.com`) open in a Portelo window related to its opener: they share the profile and keep `window.opener`. These windows have no IPC access, only navigate to `http(s)`, and are closed when the service is unloaded or deleted. Their title always shows the current domain, so a page cannot pose as a Portelo or identity-provider dialog. Popups are not restricted to a fixed domain list because corporate SSO (Okta, Keycloak, ADFS…) uses custom domains and chained redirects.
  - Any other `http(s)` link opens in the system browser, or in another service when it points to that service's site (scheme, host and port; a leading `www.` is ignored). Other schemes are denied. Tauri's opener plugin is configured not to inject its link script into pages, so service pages get no Portelo script for links. Pages cannot open windows without a click, so a page cannot send another service somewhere on its own.
- **Certificates:** a certificate is only trusted for the service, the host and the SHA-256 fingerprint the user accepted from Portelo's error card, outside the page; a revoked certificate is never accepted. The trust is applied to the web context of that service's profile, so no other service is affected. Proxy credentials are not accepted, since they would be stored in plain text.
- **AI assistant:** providers are called from Rust, never from the interface, and their keys stay in Rust. Answers are drawn as Markdown without HTML, and their links open only if they are `http(s)`, through Rust, like any link a service opens. The page tools run only in the service the chat belongs to, and Rust checks that service's access on every call: a service with *no access* gets no tools, one with *read* only gets the reading ones, and anything else is refused even if the model asks for it. With *ask*, each action is shown to the user in Portelo's own panel, outside the page, before it runs, naming the control as the page has it at that moment; the approved action then runs only on that very control, still with that label, so a page that changes meanwhile cannot redirect it to another one, even one with the same name. The approval shows everything the action uses: the whole text to type, whether it replaces what the field holds, and the modifier keys. Nothing is done while Portelo is locked.
- **Outside agents:** the MCP server is off until turned on, listens on `127.0.0.1` only and wants a random 256-bit token (compared in constant time) on every request. Requests with an `Origin` header (web pages) or for any host other than `127.0.0.1`, `localhost` or `[::1]` on its port (DNS rebinding) are refused before the token is checked. Agents see only the services the user ticks, never disabled ones or those with no page access, and the same Rust checks as the assistant apply; with *ask*, the approval is shown in Portelo's window, bound to that control like the assistant's, and is denied after two minutes without an answer. Shared services are not exported, and a duplicated service starts unshared.
- **Downloads** are accepted only as plain files directly inside the downloads folder. The interface refers to them by an ID, never by path, and *Open* only accepts an allowlist of inert file types (`src-tauri/src/downloads.rs`).
- **Web permissions:** notifications are granted (WebKitGTK shows them as desktop notifications) unless the service is silenced or *Do not disturb* is on. Microphone and camera follow the service's stored answer, which only applies to the origin (scheme, host and port) it was given for, so another site opened inside the service is asked again; otherwise they ask the user in Portelo's own interface, outside the page, so a page cannot imitate or hide the prompt; requests still waiting are denied when the service is unloaded. Device names are only exposed to services allowed to use them. Geolocation, screen sharing and any other request are denied, which is the WebKitGTK default.

### Load failure detection

On Linux, the WebKitGTK `load-failed` and `load-failed-with-tls-errors` signals are connected (cancellations are ignored), and Portelo replaces WebKit's error page with its own, including technical details, *Retry* and *Open in browser*. To catch instant failures (such as connection refused on `localhost`), each webview is created on `about:blank`, signals are connected, and only then does it navigate to the service URL. Invalid or self-signed certificates are treated as errors, unless the user trusted that certificate for the service: then it is allowed for its host in the service's web context and the page is loaded again.

## Packages and releases

Pushing a tag such as `v0.2.0` runs `.github/workflows/release.yml`, which builds a `.deb` and an AppImage, then a Flatpak (`flatpak/`) and a Snap (`snap/`) from that `.deb`, plus the Windows installer and the macOS `.dmg` (see [Platform support](#platform-support)), and attaches them all to a **draft** release of the tag. Check it and publish it by hand: only a published release is the latest one, which is what installed AppImages and the Windows and macOS builds update to.

Before tagging, set the same version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, and add a `<release>` for it to `flatpak/app.portelo.Portelo.metainfo.xml`; the workflow stops if any of them disagrees with the tag. The Snap takes its version from the tag.

Automatic updates need a signing key, created once:

```bash
npm run tauri signer generate -- -w ~/.tauri/portelo.key
```

Keep the private key and its password safe: without them no update can be published to the AppImages already installed. In the GitHub repository, create a `release` environment (*Settings* → *Environments*; requiring a reviewer there makes every release wait for approval before it is signed), add the private key (the file's contents) and its password to it as the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets, and the public key (`~/.tauri/portelo.key.pub`) as the `UPDATER_PUBKEY` variable. Without that variable, releases are built without the updater. The workflow then adds the update endpoint (`latest.json` of the latest release) and signs the AppImage, the Windows installer and the macOS app; local builds never include the updater.

The Flatpak and the Snap can also be built locally from a `.deb`:

```bash
# Flatpak (needs flatpak-builder and the GNOME 49 runtime and SDK)
cp src-tauri/target/release/bundle/deb/*.deb flatpak/portelo.deb
git clone --depth 1 https://github.com/flathub/shared-modules flatpak/shared-modules
flatpak-builder --user --install --force-clean build-dir flatpak/app.portelo.Portelo.yml

# Snap
cp src-tauri/target/release/bundle/deb/*.deb snap/local/portelo.deb
snapcraft
```

With the `SNAPCRAFT_STORE_CREDENTIALS` secret in the same environment, the workflow also uploads the snap to the Snap Store's edge channel. Publishing on Flathub needs a separate submission whose manifest downloads the `.deb` from the release instead of using a local file.

## Platform support

Linux is the main platform. The Windows 10/11 (WebView2) installer of v0.1.0 has been tried on a real machine; macOS 14 or later (WKWebView) has not run on one yet. Both build and run their Rust tests in CI and the release workflow packages them; the features below that Linux already had were added to them after v0.1.0 and have only been cross-compiled from Linux so far (see [docs/manual-testing.md](docs/manual-testing.md), section 19). Every feature works on the three platforms except where the table says otherwise; what differs from Linux:

| Topic | Windows (WebView2) | macOS (WKWebView) |
| --- | --- | --- |
| Profile isolation | `data_directory` creates one WebView2 environment per profile (one browser process each, more memory). | A persistent data store named by the service's UUID (`data_store_identifier`), which **requires macOS 14**; the app does not open on older versions. |
| Profile deletion | The folder is removed once its environment has closed; otherwise it is retried on the next start. | The data store is removed with the service. |
| Load failures | Detected (`NavigationCompleted`): the error card shows, with *Retry*. | Detected by a navigation delegate placed in front of wry's, with the same card. |
| Certificates | Errors are detected (`ServerCertificateErrorDetected`) and the error card offers to trust that certificate for the service, as on Linux. | Same as Windows: the delegate answers the server's trust challenge itself, and the system still refuses a revoked certificate the user trusted. |
| Microphone and camera | A remembered answer for the site applies; otherwise WebView2 asks with its own prompt, which names the site. | Same as Windows, with the system prompt; the app declares why it uses the camera and microphone (`Info.plist`, entitlements). |
| Notifications | Shown by WebView2; silencing a service or *Do not disturb* drops them. Clicking one does not bring Portelo forward, nor does clicking a reminder's alert, which still shows in the reminders bar. | WKWebView has none: a script in every frame turns `new Notification()` into a system notification (asking for permission the first time). Clicking one opens its service and tells the page. They need the installed app: a development build (`npm run tauri dev`) has no bundle and shows none, reminders and pomodoro included. |
| Back/forward availability | Updated on every navigation (`HistoryChanged`). | Read after each load and title change. |
| Shortcuts inside a service | Caught before the page (`AcceleratorKeyPressed`), as on Linux. | A *Go* menu in the menu bar carries them (⌘[ and ⌘] for back and forward, ⌘1–9 for workspaces…), so they work wherever the focus is. |
| Muting a service's sound | Native (`IsMuted`). | WKWebView has no public API for it: the page script mutes `<audio>` and `<video>` elements and Web Audio in every frame. Sound from a plugin or from media the page never plays through those slips through. |
| Find in page | Native (`ICoreWebView2_28::Find`), with the match count. | `findString`; the count comes from a script, as WKWebView does not give one, and only covers the main page: matches only inside frames or shadow DOM are found but counted as one. |
| Memory usage | The private memory of Portelo and every process under it, WebView2's included. | Not shown: WKWebView's processes do not belong to Portelo and only a private API finds them. |
| Saving the favicon a page loads | From WebView2 (`FaviconChanged`). | Fetched from inside the page after it loads, only from its own origin. |
| Custom CSS and JavaScript | Added with `AddScriptToExecuteOnDocumentCreated`, which cannot be removed: a change restarts the view. | User scripts in the main frame, replaced in the loaded view, which reloads. |
| Clearing a service's data | `ClearBrowsingDataAll` on the service's profile. | `removeDataOfTypes` on the service's data store. |
| Proxy and user agent | A change restarts the view: WebView2 fixes the proxy when its browser process starts. | Applied to the loaded view (`proxyConfigurations`, `customUserAgent`) and the page is reloaded. SOCKS4 is not available: a service set to use one does not load. |
| Launch at login | A `Run` registry value for the current user, removed by the uninstaller. | A LaunchAgent in `~/Library/LaunchAgents`. |
| Tauri's scripts in service pages | Stay: WebView2 cannot remove them, so sites can tell they run in a Tauri app (Telegram Web A, the version the catalog used before, then does without its service worker; Portelo only restores its cursor). | Removed before the service loads, as on Linux. |
| View placement, drag to reorder | Native `set_bounds`; the main webview disables Tauri's drag-and-drop handler so HTML5 drag works. | Native `set_bounds`. |

Windows gets an NSIS installer for the current user (no administrator rights; English and Spanish) and macOS a universal `.dmg` (Apple silicon and Intel). Both update themselves like the AppImage. The macOS build is only signed and notarized when the `release` environment has the Apple secrets (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`); without them, macOS asks the user to allow it in *System Settings* → *Privacy & Security* the first time. The Windows installer is not code-signed, so SmartScreen warns before running it.

## Contributing

Issues and pull requests are welcome, in English or Spanish. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to set up, test and write a change (code and commits in English; interface texts in Spanish inside `t("…")`, with their English translation). Report security problems privately, as [SECURITY.md](SECURITY.md) describes, never in a public issue.

## License

Portelo is released under the [MIT License](LICENSE).

Service logos come from [Simple Icons](https://simpleicons.org) (CC0). All trademarks and logos belong to their respective owners; their use does not imply endorsement. The bundled Inter and Manrope fonts are licensed under the SIL Open Font License 1.1.
