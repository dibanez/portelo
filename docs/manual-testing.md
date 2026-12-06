# Manual testing

These checks cover what the automated tests cannot: real webviews, persistent sessions and third-party services. Use a separate data directory so your real sessions are not touched.

## 1. Profile isolation (local test page)

```bash
python3 tests/manual/serve.py 8765        # in another terminal
PORTELO_DATA_DIR=/tmp/portelo-test npm run tauri dev
```

1. Add "Account A" with `http://127.0.0.1:8765/isolation.html?instance=A` and "Account B" with `http://127.0.0.1:8765/isolation.html?instance=B`. Both share the same origin.
2. Each page stores a random value in `localStorage` and in a cookie, and the server prints `REPORT instance=… ls=… cookie=…`. A and B must show different values.
3. Switch between A and B: the page does not reload (no new `REPORT` line) and each one keeps its values.
4. Quit and reopen Portelo: only the selected service loads. When you open the other one, both show the same values as before.
5. Rename B and move it to another workspace: it keeps the same values.
6. The native commands line ("Acceso a comandos nativos") must read `denegado: … not allowed …`.
7. The `window.open` button opens a popup that shows the values of its service (shared profile).
8. Resize the window: the view still fills the content area exactly. Open "Añadir servicio": the dialog stays on top.

## 2. Telegram Web

1. Add Telegram from the catalog: the QR sign-in screen appears.
2. Sign in by scanning the QR code with your phone, or with your phone number.
3. Restart Portelo: the session is still open.
4. Add a second Telegram with another name: the QR code appears again (independent profile) and you can sign in with another account.
5. Enable notifications in Telegram's settings and check that they reach the desktop while Portelo is in the background.
6. Check that the `(n)` unread counter from the page title shows up in the sidebar.

## 3. Slack

1. Add Slack from the catalog: "Sign in to your workspace" appears.
2. Sign in with email and code. With "Sign in with Google", the Google popup must open in a Portelo window and return to Slack when done.
3. If the identity provider blocks embedded browsers (Google may answer "This browser or app may not be secure"), use Slack's email or magic-link sign-in, or *Open in browser*.
4. Add two Slack workspaces from different accounts as two services and check that they do not mix.
5. Huddles need the microphone, which Portelo currently denies.

## 4. Internal dashboard (Grafana or Dokploy)

1. Add Grafana or Dokploy from the catalog with the address of your installation (`http://` is accepted).
2. Sign in, restart Portelo and check that the session is kept.
3. Stop the server and press *Reload*: the "No se pudo cargar el servicio" card appears. Start it again and press *Retry*.
4. With a self-signed certificate, the "El certificado del servidor no es de confianza" card appears.

## 5. Workspace logos

1. Edit a workspace (right-click in the rail → Editar) and choose an image, or drop one onto the logo area. A preview appears.
2. Save: the rail and the sidebar header show the logo. Restart: it is still there.
3. Try a non-image file renamed to `.png`, or an image larger than 512 KB: an error is shown and nothing is stored.
4. Press *Quitar* and save: the initials come back and the file is removed from `workspace-logos/`.

## Not yet verified

These need real accounts or a real desktop session:

- Completing sign-in in Telegram, Slack (including the Google popup) and a self-hosted Grafana or Dokploy.
- Receiving desktop notifications from those services.
- Opening external links and `mailto:` in the system browser.
- A native Wayland session with hardware acceleration (testing so far used X11 with software rendering).
- Every Windows and macOS item listed in the README's platform table.
