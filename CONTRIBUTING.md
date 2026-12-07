# Contributing to Portelo

Thanks for helping. Issues and pull requests are welcome, in English or Spanish.

- **Bugs and ideas:** open an issue with the matching template. Search first: it may already be reported.
- **Security problems:** do not open a public issue; follow [SECURITY.md](SECURITY.md).
- **Larger changes** (a new feature, a new dependency, another platform): open an issue first, so we can agree on the approach before you spend time on it.

## Setting up

Follow *Getting started* in the [README](README.md): system packages, Rust, Node.js, then `npm install` and `npm run tauri dev`. Use `PORTELO_DATA_DIR=/some/folder` to try things without touching your own sessions.

## Making a change

- Keep each pull request to one change, with tests for it. [docs/testing.md](docs/testing.md) describes the four levels of tests and when to use each one; the end-to-end tests need `tauri-driver` and a WebKit WebDriver.
- Before pushing, run:

  ```bash
  npm run typecheck
  npm test
  cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
  ```

- If the change is visible, describe how you checked it, and add a step to [docs/manual-testing.md](docs/manual-testing.md) when it cannot be tested automatically (real accounts, notifications, other desktops).
- Update both READMEs (`README.md` in English, `README.es.md` in Spanish) when the change affects what users see or how Portelo is built.

## Conventions

- **Language:** code, comments, identifiers, logs, test names and commit messages are in English. Commit messages use the imperative mood ("Add…", "Fix…", "Keep…") and say what changes for the user.
- **Interface texts** are written in Spanish inside `t("…")` (or `N_("…")` for texts kept in tables) and translated in `src/lib/locales/en.ts`. A test fails when a text is not marked or has no translation, or when the placeholders differ. Tray and popup texts live in `src-tauri/src/i18n.rs`.
- **New commands** must be added to `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, the `invoke_handler` in `src-tauri/src/lib.rs`, the test harness in `src-tauri/src/command_tests.rs`, `src/lib/api.ts` and the fake backend in `tests/unit/fakeBackend.ts`. Every command checks that it is called from the main webview. The contract test catches most omissions.
- **New error codes** need a message in `src/lib/messages.ts`.
- **Security:** read *Security model* in the README before touching navigation, popups, downloads, permissions, certificates, the icon downloader or anything a service page can reach. Validate in Rust whatever comes from the interface or from a file; never trust the webview.

## License

By contributing you agree that your contribution is released under the project's [MIT License](LICENSE).
