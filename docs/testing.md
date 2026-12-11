# Testing

Portelo is tested at four levels. All of them run in CI (`.github/workflows/ci.yml`). The Rust checks (`fmt`, `clippy` and both kinds of Rust tests) run on Ubuntu, Windows and macOS; the rest only on Ubuntu.

| Level | Where | What it covers | Command |
| --- | --- | --- | --- |
| Rust unit tests | `src-tauri/src/*.rs` (`#[cfg(test)]`) | URL and name validation, navigation and popup policies, config persistence and repair, icon discovery against a local HTTP server, SSRF guards, logo validation, keyboard shortcut mapping, zoom steps, download bookkeeping and the allowlist of file types that may be opened, tray menu entries and their language, the system language from the locale variables, microphone and camera decisions and prompts, notification silencing, choosing idle views to unload and reading memory use from `/proc`, when a view went idle, which service a link belongs to, error codes, serialization shared with the UI, proxy and user agent validation, certificate fingerprints, the autostart entry (quoting the program path), which installations update themselves, and exporting and importing the configuration (no profile ids in the file, new ids on import, every value validated as if typed, workspaces joined by name, services already there skipped, exports never replacing a file) | `cd src-tauri && cargo test` |
| Rust IPC tests | `src-tauri/src/command_tests.rs` | The real commands through Tauri's mock runtime, with the real capabilities: workspace and service flows (including reordering workspaces and moving services between them), validation errors, logos, zoom, unread count, downloads that may or may not be opened, silencing and do not disturb, answering microphone and camera requests (once or remembered), custom service icons, settings (theme, idle time, link routing, language), proxy and user agent, trusting only the certificate on the error card (and never a revoked one), removing trusted certificates, launching at login (into a temporary autostart folder) and reporting that a build without the updater configuration cannot update and keeping a service loaded, previewing and importing an export (twice, the second adding nothing), memory use, muting the sound, disabling services, navigating a service only within its site, persistence, and the ACL denying service webviews and remote pages | `cd src-tauri && cargo test` |
| Frontend unit tests | `tests/unit/` (Vitest + Vue Test Utils, jsdom) | Store logic, API calls, catalog data, messages, the theme switch, the quick switcher search, switching language and every component, against an in-memory fake backend; plus contract checks that commands, permissions, error codes, events and shortcut actions match between Rust and TypeScript, and that every interface text is marked for translation and has an English translation with the same placeholders | `npm test` (`npm run test:coverage` for coverage) |
| End-to-end tests | `tests/e2e/` (node:test + WebDriver) | The built app driven through `tauri-driver`: creating workspaces, adding services, profile isolation between two accounts of the same site, IPC denied to service pages, load failures, persistence across restarts, logos, moving and deleting services, keyboard shortcuts and zoom, a real download into a temporary downloads folder, allowing and denying the microphone and camera, and asking again when the service moves to another origin (WebKit's fake devices, `PORTELO_MOCK_MEDIA`), back and forward, silencing and do not disturb, keeping a service loaded while unloading the other hidden ones, switching to the dark theme, switching the interface to English and back, trusting a self-signed certificate (its fingerprint checked against `openssl`) for one service, still trusted after a restart and not by another service for the same server, a service going through its own proxy with its own user agent (the test page server doubles as a proxy), launching at login (the autostart entry in a temporary `XDG_CONFIG_HOME`, and `--hidden` hiding the window only when the session bus has a tray), exporting the configuration into the downloads folder and importing part of it into a new workspace, the `Ctrl+K` quick switcher, and a real `target=_blank` click inside a service page opening in another service, and dragging workspaces and services (real pointer input through XTest, `tests/e2e/xclick.py`; these tests are skipped without an X11 display) | `npm run test:e2e` |

Static checks: `npm run typecheck` (app and tests), `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`.

## Running the end-to-end tests

They need a display, a debug build and two drivers:

```bash
# Ubuntu 24.04: webkit2gtk-driver; Ubuntu 26.04: webkitgtk-webdriver
sudo apt install webkit2gtk-driver xvfb
cargo install tauri-driver --locked

npm run tauri build -- --debug --no-bundle
xvfb-run --auto-servernum --server-args="-screen 0 1280x1024x24" npm run test:e2e   # or just `npm run test:e2e` on a desktop
```

The tests use a temporary data directory (`PORTELO_DATA_DIR`), a temporary downloads folder (through `XDG_CONFIG_HOME/user-dirs.dirs`) and the local pages in `tests/manual/`, so they never touch your sessions or reach external services. They set `LANGUAGE=es`, so the interface is in Spanish whatever the machine's locale. Set `PORTELO_APP` to test another binary.

## What is still manual

Real third-party services (sign-in flows, notifications) and running on Windows and macOS: see [manual-testing.md](manual-testing.md). The Windows- and macOS-only code (`webview2.rs`, `macos.rs`) is compiled and linted in CI but no test drives it.
