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

## 6. Tray, shortcuts inside services, find in page, downloads

The end-to-end tests drive the Portelo interface only; keys pressed inside a service webview and the tray menu need a real session.

1. **Tray.** The Portelo icon appears in the tray (on GNOME with the AppIndicator extension). Its menu lists the workspaces with the selected one checked, *Mostrar Portelo* and *Salir*. Choosing a workspace shows the window on that workspace.
2. Close the window: Portelo keeps running in the tray. *Mostrar Portelo*, or launching Portelo again from the terminal or the launcher, brings the same window back (no second copy). *Salir* quits.
3. Open the isolation page in two services and set `document.title = "(3) Prueba"` in one of them from the browser console, or use Telegram with unread chats: the sidebar, the rail, the tray (tooltip, and the number next to the icon on Linux) and the window title show the count.
4. **Shortcuts with the focus inside a service.** Click inside a service page and press `Ctrl+2`, `Ctrl+Tab`, `Ctrl+R`, `Ctrl++` and `Ctrl+0`: Portelo handles them, and the page does not receive them. Plain typing, `Ctrl+C` and `Ctrl+V` still reach the page.
5. **Find in page.** With the focus inside a service, `Ctrl+F` opens the find bar in the toolbar with the cursor in it. Typing highlights matches and shows their number; `Enter` and `Shift+Enter` move between them; `Esc` closes the bar and the focus returns to the page.
6. **Downloads.** Open `http://127.0.0.1:8765/download.html?file=prueba.pdf` as a service: the file lands in your downloads folder (as `prueba (1).pdf` if one already exists) and the downloads bar offers *Abrir* and *Mostrar en la carpeta*. With `?file=prueba.sh`, only *Mostrar en la carpeta* is offered.

## Not yet verified

These need real accounts or a real desktop session:

- Completing sign-in in Telegram, Slack (including the Google popup) and a self-hosted Grafana or Dokploy.
- Receiving desktop notifications from those services.
- Opening external links and `mailto:` in the system browser.
- The tray icon on KDE and XFCE, and on GNOME without the AppIndicator extension (closing the window must then quit Portelo).
- A native Wayland session with hardware acceleration (testing so far used X11 with software rendering).
- Every Windows and macOS item listed in the README's platform table.
