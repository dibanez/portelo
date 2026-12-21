// End-to-end tests: drive the real Portelo binary through tauri-driver and
// WebKitWebDriver, with local test pages only (no external services).
//
// Requirements: a built binary (npm run tauri build -- --debug --no-bundle),
// `tauri-driver` and `WebKitWebDriver` in PATH, and a display (use xvfb-run
// on headless machines). See docs/testing.md.

import { execFileSync, spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { Session, sleep, waitUntil } from "./webdriver.mjs";

const root = resolve(import.meta.dirname, "../..");
const application = process.env.PORTELO_APP ?? join(root, "src-tauri/target/debug/portelo");
const dataDir = mkdtempSync(join(tmpdir(), "portelo-e2e-"));
// Downloads go to a temporary folder, declared through XDG user dirs.
const homeDir = mkdtempSync(join(tmpdir(), "portelo-e2e-home-"));
const downloadsDir = join(homeDir, "Descargas");
const children = [];
const reports = [];
let session;
let driverUrl;
let pageBase;
let tlsBase;
let tlsFingerprint;

function freePort() {
  return new Promise((done, fail) => {
    const server = createServer();
    server.unref();
    server.on("error", fail);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });
}

function start(command, args, env = {}) {
  const child = spawn(command, args, { env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"] });
  children.push(child);
  return child;
}

async function launch(args = []) {
  session = await Session.create(driverUrl, application, 30000, args);
  await session.waitFor('aside[aria-label="Espacios y servicios"]', { timeout: 30000 });
}

async function quit() {
  await session?.delete();
  session = undefined;
  await sleep(500);
}

/** Last value reported by the isolation page for an instance and field. */
/** Reports of an instance so far. */
const reportsOf = (instance) => reports.filter((r) => r.instance === instance);

function reported(instance, field) {
  const line = reports.findLast((r) => r.instance === instance && r[field] !== undefined);
  return line?.[field];
}

function waitForReport(instance, field, predicate = () => true) {
  return waitUntil(() => {
    const value = reported(instance, field);
    return value !== undefined && predicate(value) ? value : undefined;
  }, `report ${field} from instance ${instance}`, 20000);
}

function config() {
  return JSON.parse(readFileSync(join(dataDir, "config.json"), "utf8"));
}

async function submitService(name, url) {
  await (await session.waitFor('[data-action="add-service"]')).click();
  await (await session.button("Otro servicio")).click();
  await (await session.waitFor('[data-field="name"]')).type(name);
  await (await session.waitFor('[data-field="url"]')).type(url);
  // In the dialog: the assistant panel, when open, has a submit button too.
  await (await session.waitFor('[role="dialog"] button[type="submit"]')).click();
}

async function addService(name, url) {
  await submitService(name, url);
  // Wait for the dialog to close, so the next step does not click into it.
  await waitUntil(
    async () => (await session.execute("return !document.querySelector('[data-field=\"url\"]')")) || undefined,
    "the add service dialog to close",
  );
}

before(async () => {
  const pagePort = await freePort();
  pageBase = `http://127.0.0.1:${pagePort}`;
  const collect = (server) =>
    server.stdout.setEncoding("utf8").on("data", (chunk) => {
      for (const line of chunk.split("\n")) {
        if (!line.startsWith("REPORT ")) continue;
        reports.push(Object.fromEntries(line.slice(7).split(" ").map((pair) => pair.split("="))));
      }
    });
  collect(start("python3", ["-u", join(root, "tests/manual/serve.py"), String(pagePort)]));
  await waitUntil(() => fetch(`${pageBase}/isolation.html`).then((r) => r.ok), "test page server");

  // The same pages over HTTPS, with a self-signed certificate.
  const cert = join(homeDir, "cert.pem");
  const key = join(homeDir, "key.pem");
  execFileSync("openssl", [
    "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=localhost",
    "-addext", "subjectAltName=DNS:localhost", "-keyout", key, "-out", cert,
  ], { stdio: "ignore" });
  tlsFingerprint = execFileSync("openssl", ["x509", "-in", cert, "-noout", "-fingerprint", "-sha256"], { encoding: "utf8" })
    .trim()
    .split("=")[1];
  const tlsPort = await freePort();
  tlsBase = `https://localhost:${tlsPort}`;
  collect(start("python3", ["-u", join(root, "tests/manual/serve.py"), String(tlsPort), "--tls", cert, key]));
  await sleep(500);

  const port = await freePort();
  const nativePort = await freePort();
  driverUrl = `http://127.0.0.1:${port}`;
  mkdirSync(downloadsDir, { recursive: true });
  mkdirSync(join(homeDir, "config"), { recursive: true });
  writeFileSync(join(homeDir, "config", "user-dirs.dirs"), `XDG_DOWNLOAD_DIR="${downloadsDir}"\n`);
  start("tauri-driver", ["--port", String(port), "--native-port", String(nativePort)], {
    PORTELO_DATA_DIR: dataDir,
    XDG_CONFIG_HOME: join(homeDir, "config"),
    // The application log goes under XDG_DATA_HOME, not the real one.
    XDG_DATA_HOME: join(homeDir, "data"),
    // The tests read the Spanish interface, whatever the machine's locale.
    LANGUAGE: "es",
    // Fake microphones and cameras for the permission tests.
    PORTELO_MOCK_MEDIA: "1",
    WEBKIT_DISABLE_DMABUF_RENDERER: "1",
  });
  await launch();
});

after(async () => {
  await quit();
  for (const child of children) child.kill();
  // Keep the application log where CI can upload it when a test fails.
  if (process.env.PORTELO_E2E_LOGS) {
    const logs = join(homeDir, "data", "app.portelo.desktop", "logs");
    if (existsSync(logs)) cpSync(logs, process.env.PORTELO_E2E_LOGS, { recursive: true, force: true });
  }
  rmSync(dataDir, { recursive: true, force: true });
  rmSync(homeDir, { recursive: true, force: true });
});

test("starts with a default workspace", async () => {
  await session.waitForText("Personal");
  await session.waitForText("Este espacio está vacío");
});

test("creates a workspace and stores it", async () => {
  await (await session.waitFor('[aria-label="Nuevo espacio de trabajo"]')).click();
  await (await session.waitFor('input[placeholder^="Personal"]')).type("Pruebas E2E");
  await (await session.waitFor('button[type="submit"]')).click();
  await session.waitFor('[aria-label="Pruebas E2E"]');
  assert.ok(config().workspaces.some((w) => w.name === "Pruebas E2E"));
});

test("rejects addresses that are not http or https", async () => {
  await submitService("Malo", "ftp://example.com");
  await session.waitForText("Solo se admiten direcciones que empiecen por http:// o https://");
  await session.key(""); // Escape
  await waitUntil(async () => !(await session.text()).includes("Añadir otro servicio"), "dialog to close");
  assert.ok(!config().services.some((s) => s.name === "Malo"));
});

test("isolates two accounts of the same site and hides Tauri from them", async () => {
  await addService("Cuenta A", `${pageBase}/isolation.html?instance=A`);
  const a = await waitForReport("A", "ls");
  await addService("Cuenta B", `${pageBase}/isolation.html?instance=B`);
  const b = await waitForReport("B", "ls");
  assert.notEqual(a, b, "each account must have its own localStorage");
  assert.notEqual(reported("A", "cookie"), reported("B", "cookie"), "and its own cookies");
  for (const instance of ["A", "B"]) {
    // Report values end at the first space: compare single words.
    assert.equal(await waitForReport(instance, "bridge"), "absent", `service pages must not get Tauri's IPC bridge: ${instance}`);
    assert.equal(reported(instance, "tauri"), "undefined", `service pages must not look like Tauri: ${instance}`);
  }
  const loaded = await waitUntil(async () => {
    const dots = await session.findAll('[title="Cargado en memoria"]');
    return dots.length >= 2 ? dots : undefined;
  }, "both views loaded");
  assert.ok(loaded.length >= 2);
});

test("switches between views without reloading them", async () => {
  const before = reports.length;
  await (await session.button("Cuenta A")).click();
  await sleep(1500);
  await (await session.button("Cuenta B")).click();
  await sleep(1500);
  assert.equal(reports.length, before, "hidden views must not reload");
});

test("shows a load failure for an unreachable service", async () => {
  const closedPort = await freePort();
  await addService("Caído", `http://127.0.0.1:${closedPort}/`);
  await session.waitForText("No se pudo cargar el servicio", 20000);
  await session.waitFor('[title="Error de carga"]');
});

test("keeps sessions after a restart", async () => {
  const valueA = reported("A", "ls");
  await quit();
  const before = reports.length;
  await launch();
  // The selected workspace and service are restored: only that view loads.
  await session.waitForText("Caído");
  await sleep(1500);
  assert.ok(!reports.slice(before).some((r) => r.instance === "A" || r.instance === "B"), "other views stay unloaded");
  await (await session.button("Cuenta A")).click();
  await waitUntil(() => reports.slice(before).some((r) => r.instance === "A" && r.ls), "reload of A");
  assert.equal(reported("A", "ls"), valueA);
});

test("sets a workspace logo", async () => {
  // A valid 1×1 PNG.
  const png = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==",
    "base64",
  );
  const file = join(dataDir, "logo-test.png");
  writeFileSync(file, png);
  await (await session.waitFor('[aria-label="Opciones del espacio Pruebas E2E"]')).click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Editar')]", { using: "xpath" })).click();
  const input = await session.waitFor('input[type="file"]');
  await session.execute("arguments[0].classList.remove('hidden')", [{ "element-6066-11e4-a52e-4f735466cecf": input.id }]);
  await session.cmd("POST", `/element/${input.id}/value`, { text: file });
  await session.waitFor("form img");
  await (await session.waitFor('button[type="submit"]')).click();
  await session.waitFor("aside img");
  const workspace = config().workspaces.find((w) => w.name === "Pruebas E2E");
  const stored = readFileSync(join(dataDir, "workspace-logos", `${workspace.id}.png`));
  assert.deepEqual(stored, png);
});

test("adds a self-hosted service from the catalog", async () => {
  await (await session.waitFor('[data-action="add-service"]')).click();
  await (await session.waitFor('input[type="search"]')).type("grafana");
  await (await session.button("Grafana")).click();
  const url = await session.waitFor('[data-field="url"]');
  assert.equal(await url.attribute("placeholder"), "http://grafana.lan:3000");
  await url.type(`${pageBase}/isolation.html?instance=G`);
  await (await session.waitFor('button[type="submit"]')).click();
  await waitForReport("G", "ls");
  const grafana = config().services.find((s) => s.name === "Grafana");
  assert.equal(grafana?.catalogId, "grafana");
});

test("moves a service to another workspace keeping its session", async () => {
  const valueB = await waitForReport("B", "ls");
  await (await session.button("Cuenta B")).click();
  const row = await session.waitFor('[aria-label="Opciones de Cuenta B"]');
  await row.click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Editar')]", { using: "xpath" })).click();
  const select = await session.waitFor("form select");
  await session.execute(
    "const s = arguments[0]; s.value = [...s.options].find(o => o.text === 'Personal').value; s.dispatchEvent(new Event('change'))",
    [{ "element-6066-11e4-a52e-4f735466cecf": select.id }],
  );
  await session.waitForText("conserva su sesión");
  await (await session.waitFor('button[type="submit"]')).click();
  await waitUntil(async () => !(await session.text()).includes("Editar servicio"), "dialog to close");

  const before = reports.length;
  await (await session.button("Cuenta B")).click();
  await sleep(1000);
  // The view may have stayed loaded (no new report) or reloaded with the same profile.
  const fresh = reports.slice(before).filter((r) => r.instance === "B" && r.ls);
  for (const report of fresh) assert.equal(report.ls, valueB);
  assert.equal(config().services.find((s) => s.name === "Cuenta B")?.workspaceId, config().selectedWorkspaceId);
});

test("unloads a view and deletes a service with its profile", async () => {
  await (await session.button("Cuenta B")).click();
  await session.waitFor('[title="Cargado en memoria"]');
  await (await session.waitFor('[aria-label^="Descargar vista"]')).click();
  await session.waitForText("La vista está descargada");

  const id = config().services.find((s) => s.name === "Cuenta B").id;
  await (await session.waitFor('[aria-label="Opciones de Cuenta B"]')).click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Eliminar')]", { using: "xpath" })).click();
  await (await session.waitFor("button.primary")).click();
  await waitUntil(() => !config().services.some((s) => s.id === id), "service removed from config");
  await waitUntil(() => !existsSync(join(dataDir, "profiles", id)), "profile removed");
});

const NUMPAD_ADD = "\uE025";

test("switches workspaces and zooms with the keyboard", async () => {
  const current = (name) => session.waitFor(`[aria-label="${name}"][aria-current="true"]`);
  await session.ctrl("2");
  await current("Pruebas E2E");
  await session.ctrl("1");
  await current("Personal");
  await session.ctrl("2");
  await current("Pruebas E2E");

  await (await session.button("Cuenta A")).click();
  // Keys sent while the service is still taking the focus can be lost: wait
  // until it is open, and for each step.
  await session.waitFor("//button[@aria-current='page'][contains(., 'Cuenta A')]", { using: "xpath" });
  // Numpad "+": the main-row key depends on the keyboard layout.
  await session.ctrl(NUMPAD_ADD);
  await session.waitFor('[aria-label="Zoom 110 %, restablecer"]');
  await session.ctrl(NUMPAD_ADD);
  const reset = await session.waitFor('[aria-label="Zoom 125 %, restablecer"]');
  const zoomOf = () => config().services.find((s) => s.name === "Cuenta A")?.zoom;
  await waitUntil(() => zoomOf() === 1.25, "zoom stored");
  await reset.click();
  await waitUntil(() => zoomOf() === undefined, "zoom reset");
});

test("saves downloads to the downloads folder", async () => {
  await addService("Descarga", `${pageBase}/download.html?file=e2e-report.txt`);
  await session.waitForText("e2e-report.txt", 20000);
  await session.waitForText("Descargado en Descargas", 20000);
  const saved = join(downloadsDir, "e2e-report.txt");
  await waitUntil(() => existsSync(saved), "file in the downloads folder");
  assert.equal(readFileSync(saved, "utf8"), "Portelo download test: e2e-report.txt\n");
  await (await session.waitFor('[aria-label="Quitar e2e-report.txt de la lista"]')).click();
  await waitUntil(async () => !(await session.text()).includes("e2e-report.txt"), "download dismissed");
});

test("offers only the folder of files that are not known to be inert", async () => {
  await addService("Programa", `${pageBase}/download.html?file=e2e-tool.sh`);
  await session.waitForText("Descargado · ábrelo desde su carpeta", 20000);
  assert.ok(existsSync(join(downloadsDir, "e2e-tool.sh")));
  const row = await session.waitFor("//li[@data-download][contains(., 'e2e-tool.sh')]", { using: "xpath" });
  assert.ok(!(await row.text()).includes("Abrir"));
});

test("asks before giving a service the microphone and camera, and remembers", async () => {
  await addService("Llamada", `${pageBase}/media.html?instance=M`);
  await session.waitForText("quiere usar el micrófono y la cámara", 20000);
  await (await session.button("Permitir")).click();
  const result = await waitForReport("M", "media");
  assert.match(result, /^ok-2$/, `getUserMedia must succeed: ${result}`);
  await waitUntil(
    () => config().services.find((s) => s.name === "Llamada")?.mediaPermission === "allow",
    "permission stored",
  );

  // Reloading asks no more: the stored answer is used.
  const before = reports.length;
  await (await session.waitFor('[aria-label="Recargar"]')).click();
  await waitUntil(() => reports.slice(before).some((r) => r.instance === "M" && r.media), "second request");
  assert.equal(reported("M", "media"), "ok-2");
  assert.ok(!(await session.text()).includes("quiere usar"), "no prompt the second time");
});

test("denies the microphone and camera when the user says no", async () => {
  await addService("Sin cámara", `${pageBase}/media.html?instance=N`);
  await session.waitForText("quiere usar el micrófono y la cámara", 20000);
  await (await session.button("Denegar")).click();
  assert.equal(await waitForReport("N", "media"), "NotAllowedError");
  assert.equal(config().services.find((s) => s.name === "Sin cámara")?.mediaPermission, "deny");
});

test("goes back and forward in a service", async () => {
  await addService("Historial", `${pageBase}/history.html?instance=H&step=1`);
  await waitForReport("H", "step", (step) => step === "2");
  const back = await session.waitFor('[aria-label="Atrás"]:not([disabled])', { timeout: 15000 });
  const before = reports.length;
  await back.click();
  await waitUntil(() => reports.slice(before).some((r) => r.instance === "H" && r.step === "1"), "back to step 1");
  const forward = await session.waitFor('[aria-label="Adelante"]:not([disabled])');
  const again = reports.length;
  await forward.click();
  await waitUntil(() => reports.slice(again).some((r) => r.instance === "H" && r.step === "2"), "forward to step 2");
});

test("mutes a service and turns do not disturb on", async () => {
  await (await session.waitFor('[aria-label="Opciones de Historial"]')).click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Silenciar notificaciones')]", { using: "xpath" })).click();
  await session.waitFor('[aria-label="Notificaciones silenciadas"]');
  assert.equal(config().services.find((s) => s.name === "Historial")?.muted, true);
  await (await session.waitFor('[aria-label="No molestar"]')).click();
  await session.waitFor('[aria-label="No molestar"][aria-pressed="true"]');
  assert.equal(config().doNotDisturb, true);
});

test("asks again when a service moves on to another site", async () => {
  const other = pageBase.replace("127.0.0.1", "localhost");
  const next = encodeURIComponent(`${other}/media.html?instance=S2`);
  await addService("Salto", `${pageBase}/media.html?instance=S1&then=${next}`);
  await session.waitForText(`(${pageBase}) quiere usar`, 20000);
  await (await session.button("Permitir")).click();
  assert.equal(await waitForReport("S1", "media"), "ok-2");
  // The remembered answer was for 127.0.0.1 only: localhost is asked.
  await session.waitForText(`(${other}) quiere usar`, 20000);
  await (await session.button("Denegar")).click();
  assert.equal(await waitForReport("S2", "media"), "NotAllowedError");
  const salto = config().services.find((s) => s.name === "Salto");
  assert.equal(salto?.mediaOrigin, other);
});

test("keeps chosen services loaded, unloads the other hidden ones and turns dark", async () => {
  await (await session.waitFor('[aria-label="Opciones de Historial"]')).click();
  await (await session.waitFor("//button[@role='menuitemcheckbox'][contains(., 'Mantener siempre cargado')]", { using: "xpath" })).click();
  await waitUntil(() => config().services.find((s) => s.name === "Historial")?.keepLoaded === true, "keepLoaded stored");
  const loaded = (name) =>
    session.findAll(`//li[.//span[@class='truncate' and normalize-space(.)='${name}']]//*[@title='Cargado en memoria']`, "xpath");

  await (await session.waitFor('[aria-label="Ajustes"]')).click();
  await session.waitForText("Portelo usa unos");
  await (await session.button("Descargar ahora")).click();
  await session.waitForText("Se descarg");
  // The active service and the one kept loaded survive.
  assert.equal((await loaded("Historial")).length, 1);
  assert.equal((await loaded("Salto")).length, 1);
  assert.equal((await loaded("Cuenta A")).length, 0);

  await (await session.waitFor("//label[contains(., 'Oscuro')]", { using: "xpath" })).click();
  await (await session.waitFor("//select[@data-field='unload']/option[contains(., '30 minutos')]", { using: "xpath" })).click();
  await (await session.button("Guardar")).click();
  await waitUntil(() => config().theme === "dark" && config().unloadAfterMinutes === 30, "settings stored");
  assert.equal(await session.execute("return document.documentElement.classList.contains('dark')"), true);
});

/** Screen position of the centre of the first element matching `selector`. */
async function screenCenter(selector) {
  const win = await session.cmd("GET", "/window/rect");
  const [x, y] = await session.execute(
    "const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2];",
    [selector],
  );
  return [Math.round(win.x + x), Math.round(win.y + y)];
}

/** Whether the session bus has a StatusNotifier host, as Portelo checks. */
function desktopShowsTray() {
  try {
    const reply = execFileSync("gdbus", [
      "call", "--session", "--dest", "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus",
      "--method", "org.freedesktop.DBus.NameHasOwner", "org.kde.StatusNotifierWatcher",
    ], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
    return reply.includes("true");
  } catch {
    return false;
  }
}

/** Real pointer input through XTest: a click, or a drag when given an end point. */
function xinput(...points) {
  execFileSync("python3", [join(root, "tests/e2e/xclick.py"), ...points.map(String)]);
}

const needsX11 = () => !process.env.DISPLAY || process.env.WAYLAND_DISPLAY;

test("opens a link to another service's site in that service", async (t) => {
  // The click has to happen inside the service page, out of WebDriver's reach.
  if (needsX11()) return t.skip("needs an X11 display");
  const other = pageBase.replace("127.0.0.1", "localhost");
  await addService("Destino", `${other}/history.html?instance=destination&step=9`);
  const to = encodeURIComponent(`${other}/history.html?instance=routed&step=7`);
  await addService("Enlaces", `${pageBase}/links.html?to=${to}`);
  await session.waitForText("Links test", 20000);
  const [x, y] = await screenCenter("main > :last-child");
  xinput(x, y);
  assert.equal(await waitForReport("links", "clicked"), "1");
  assert.equal(await waitForReport("routed", "step"), "7");
  await session.waitForText("History test");
});

test("lets services notify without asking, also after a restart", async () => {
  // Gmail and Slack show a banner asking to enable notifications whenever
  // their page finds the permission undecided.
  const initialSince = (before, label) =>
    waitUntil(
      () => reports.slice(before).find((r) => r.instance === "N" && r.initial)?.initial,
      `the notification permission ${label}`,
    );
  let before = reports.length;
  await addService("Avisos", `${pageBase}/notifications.html?instance=N`);
  assert.equal(await initialSince(before, "on the first load"), "granted");

  before = reports.length;
  await (await session.waitFor('[aria-label="Recargar"]')).click();
  assert.equal(await initialSince(before, "after a reload"), "granted");

  // A new web process after a restart.
  await quit();
  before = reports.length;
  await launch();
  assert.equal(await initialSince(before, "after a restart"), "granted");
});

test("adds custom code, clears a service's data, duplicates it and locks Portelo", async () => {
  const loadSince = (before) =>
    waitUntil(() => reports.slice(before).find((r) => r.instance === "C" && r.load), "the custom code page to load");
  let before = reports.length;
  await addService("Propio", `${pageBase}/custom.html?instance=C`);
  let page = await loadSince(before);
  assert.equal(page.stored, "new");
  assert.equal(page.script, "none");

  // The custom code is added and the page loads again with it.
  before = reports.length;
  await (await session.waitFor('[aria-label="Opciones de Propio"]')).click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Editar')]", { using: "xpath" })).click();
  await (await session.waitFor('[data-field="custom-code"]')).click();
  await (await session.waitFor('[data-field="custom-css"]')).type("#result { color: rgb(1, 2, 3) }");
  await (await session.waitFor('[data-field="custom-js"]')).type("window.porteloCustom = 'ran';");
  await (await session.button("Guardar cambios")).click();
  page = await loadSince(before);
  assert.equal(page.stored, "kept");
  assert.equal(page.color, "rgb(1,2,3)");
  assert.equal(page.script, "ran");

  // Clearing its data forgets what the page stored, and keeps the custom code.
  before = reports.length;
  await (await session.waitFor('[aria-label="Opciones de Propio"]')).click();
  await (await session.waitFor('[data-action="clear-service-data"]')).click();
  await (await session.button("Borrar datos")).click();
  page = await loadSince(before);
  assert.equal(page.stored, "new");
  assert.equal(page.script, "ran");

  // The copy has the same options and a session of its own.
  before = reports.length;
  await (await session.waitFor('[aria-label="Opciones de Propio"]')).click();
  await (await session.waitFor('[data-action="duplicate-service"]')).click();
  page = await loadSince(before);
  assert.equal(page.stored, "new");
  assert.equal(page.script, "ran");
  const copy = config().services.find((s) => s.name === "Propio 2");
  assert.equal(copy.customCss, "#result { color: rgb(1, 2, 3) }");

  // Locking hides the services until the password is typed, also after a restart.
  await (await session.waitFor('[aria-label="Ajustes"]')).click();
  await (await session.waitFor('[data-action="lock-password"]')).click();
  await (await session.waitFor('[data-field="lock-password"]')).type("e2e-pass");
  await (await session.waitFor('[data-field="lock-repeat"]')).type("e2e-pass");
  await (await session.waitFor('[data-action="save-lock-password"]')).click();
  await session.waitForText("Contraseña guardada.");
  await session.key("\uE00C");
  await (await session.waitFor('[data-action="lock"]')).click();
  await session.waitFor("[data-lock-screen]");
  await quit();
  before = reports.length;
  await launch();
  await session.waitFor("[data-lock-screen]");
  await sleep(1500);
  assert.equal(reports.slice(before).find((r) => r.instance === "C"), undefined, "no service loads while locked");
  await (await session.waitFor('[data-field="unlock-password"]')).type("wrong");
  await session.key("\uE007");
  await session.waitForText("La contraseña no es correcta.", 10000);
  await (await session.waitFor('[data-field="unlock-password"]')).type("e2e-pass");
  await session.key("\uE007");
  await loadSince(before);
  assert.equal(await session.execute("return !!document.querySelector('[data-lock-screen]')"), false);

  // Leave no password for the other tests.
  await (await session.waitFor('[aria-label="Ajustes"]')).click();
  await (await session.waitFor('[data-action="lock-password"]')).click();
  await (await session.waitFor('[data-field="lock-current"]')).type("e2e-pass");
  await (await session.waitFor('[data-action="remove-lock-password"]')).click();
  await session.waitForText("Contraseña quitada.");
  await session.key("\uE00C");
});

test("switches to any service with Ctrl+K", async () => {
  await session.ctrl("k");
  await (await session.waitFor('input[aria-label="Buscar servicio"]')).type("histor");
  await session.key("\uE007");
  const id = config().services.find((s) => s.name === "Historial").id;
  await waitUntil(() => config().selectedServiceByWorkspace[config().selectedWorkspaceId] === id, "Historial selected");
});

test("reorders workspaces and moves a service by dragging", async (t) => {
  // WebDriver actions do not start HTML5 drags in WebKitGTK.
  if (needsX11()) return t.skip("needs an X11 display");
  const names = () => config().workspaces.map((w) => w.name);
  const last = names().at(-1);
  const first = names()[0];
  const [fromX, fromY] = await screenCenter(`aside [aria-label="${last}"]`);
  const [toX, toY] = await screenCenter(`aside [aria-label="${first}"]`);
  xinput(fromX, fromY, toX, toY);
  await waitUntil(() => names()[0] === last, "workspace moved to the top");
  // The config is saved before the sidebar shows the new order: measure
  // nothing until it does.
  await waitUntil(
    async () => (await session.execute("return document.querySelector('aside [data-sidebar-list] [aria-label]')?.getAttribute('aria-label')")) === last,
    "the sidebar to show the new workspace order",
  );

  const service = config().services.find((s) => s.name === "Historial");
  const target = config().workspaces.find((w) => w.id !== service.workspaceId);
  // The sidebar list scrolls: bring the row and the workspace into view
  // together, and check both are inside it before dragging.
  const source = '[aria-label="Opciones de Historial"]';
  const drop = `aside [aria-label="${target.name}"]`;
  const layout = await session.execute(
    `const list = document.querySelector("[data-sidebar-list]");
     const rect = (s) => document.querySelector(s).getBoundingClientRect();
     const tops = [...arguments].map((s) => rect(s).top);
     list.scrollTop += Math.min(...tops) - list.getBoundingClientRect().top - 8;
     const box = list.getBoundingClientRect();
     return [...arguments].map((s) => { const r = rect(s); return [r.top, r.bottom, box.top, box.bottom]; });`,
    [source, drop],
  );
  for (const [top, bottom, listTop, listBottom] of layout) {
    assert.ok(top >= listTop && bottom <= listBottom, `drag ends not both visible: ${JSON.stringify(layout)}`);
  }
  const [sx, sy] = await screenCenter(source);
  const [wx, wy] = await screenCenter(drop);
  // Drag the row by its name, left of the options button.
  xinput(sx - 120, sy, wx, wy);
  await waitUntil(() => config().services.find((s) => s.id === service.id).workspaceId === target.id, "service moved");
});

test("reminds of something due and lets it be done", async () => {
  await (await session.waitFor('[data-action="reminders"]')).click();
  await (await session.waitFor('[data-field="reminder-text"]')).type("Llamar a Ana");
  // A minute ago, so it is due at once.
  await session.execute(`
    const input = document.querySelector('[data-field="reminder-due"]');
    const d = new Date(Date.now() - 60000);
    const p = (n) => String(n).padStart(2, "0");
    input.value = d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) + "T" + p(d.getHours()) + ":" + p(d.getMinutes());
    input.dispatchEvent(new Event("input"));
  `);
  await (await session.button("Añadir recordatorio")).click();
  const stored = () => config().reminders?.find((r) => r.text === "Llamar a Ana");
  await waitUntil(() => stored(), "reminder stored");
  await (await session.waitFor('[aria-label="Cerrar"]')).click();
  // The backend's clock shows it within seconds, and the bar offers to finish it.
  await session.waitFor("[data-reminder-bar]", { timeout: 20000 });
  await waitUntil(() => stored()?.fired, "reminder fired");
  await (await session.button("Hecho")).click();
  await waitUntil(() => stored()?.done, "reminder done");
});

test("runs and stops a pomodoro", async () => {
  await (await session.waitFor('[data-action="focus"]')).click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Empezar a concentrarme')]", { using: "xpath" })).click();
  await waitUntil(
    async () => /^\d+:\d\d$/.test((await (await session.waitFor('[data-action="focus"]')).text()).trim()) || undefined,
    "countdown shown",
  );
  await (await session.waitFor('[data-action="focus"]')).click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Parar')]", { using: "xpath" })).click();
  await waitUntil(async () => (await (await session.waitFor('[data-action="focus"]')).text()).trim() === "" || undefined, "pomodoro stopped");
});

test("chats with an AI provider that reads the page and acts on it", async () => {
  const reportSince = (before, field, what) =>
    waitUntil(() => reports.slice(before).find((r) => r.instance === "AI" && r[field]), what, 20000);
  let before = reports.length;
  await addService("Chat", `${pageBase}/assistant.html?instance=AI`);
  await reportSince(before, "load", "the chat page to load");

  // Without providers, the assistant opens on the provider form.
  await (await session.waitFor('[data-action="assistant"]')).click();
  await (await session.waitFor("//select[@data-field='ai-kind']/option[@value='compatible']", { using: "xpath" })).click();
  await (await session.waitFor('[data-field="ai-name"]')).type("Fake");
  await (await session.waitFor('[data-field="ai-url"]')).type(`${pageBase}/v1`);
  await (await session.button("Ver modelos")).click();
  await waitUntil(
    async () => (await session.execute("return document.querySelector('[data-field=\"ai-model\"]').value")) === "fake-model" || undefined,
    "the provider's models",
  );
  await (await session.button("Guardar")).click();
  await waitUntil(() => config().ai?.providers?.[0]?.model === "fake-model" || undefined, "the provider to be stored");
  assert.equal(config().ai.providers[0].baseUrl, `${pageBase}/v1`);
  assert.equal(existsSync(join(dataDir, "ai-keys.json")), false, "no key, no key file");

  // By default each action waits for the user; then it writes and sends.
  before = reports.length;
  await (await session.waitFor('[data-field="assistant-input"]')).type("Say hello in #general");
  await (await session.waitFor('[aria-label="Enviar"]')).click();
  await session.waitForText("Escribir en «Message #general»: «Hello from the AI»");
  assert.equal(reports.slice(before).find((r) => r.instance === "AI" && r.posted), undefined, "nothing sent before approving");
  await (await session.button("Permitir")).click();
  await session.waitForText("Pulsar Enter en «Message #general»");
  await (await session.button("Permitir")).click();
  assert.equal((await reportSince(before, "posted", "the message to be sent")).posted, "Hello_from_the_AI");
  await session.waitForText("Message sent.");
  assert.equal((await reportSince(before, "tools", "the first request")).tools, "read_page,list_elements,click,type_text,press_key,scroll");

  // With read-only access it gets only the reading tools, and Rust refuses the rest.
  await (await session.waitFor("//select[@data-field='ai-access']/option[@value='read']", { using: "xpath" })).click();
  await waitUntil(() => config().services.find((s) => s.name === "Chat")?.aiAccess === "read" || undefined, "the access to be stored");
  before = reports.length;
  await (await session.waitFor('[data-field="assistant-input"]')).type("Again");
  await (await session.waitFor('[aria-label="Enviar"]')).click();
  assert.equal((await reportSince(before, "tools", "the second request")).tools, "read_page,list_elements");
  await session.waitForText("the assistant may not do that in this service");
  await waitUntil(async () => (await session.text()).split("Message sent.").length === 3 || undefined, "the second answer");
  assert.equal(reports.slice(before).find((r) => r.instance === "AI" && r.posted), undefined, "nothing sent with read access");

  // Instructions for the service go with every request; a quick action
  // starts a conversation, and the answer is drawn from its Markdown.
  await (await session.waitFor('[data-action="assistant-instructions"]')).click();
  await (await session.waitFor('[data-field="ai-instructions"]')).type("Answer formally.");
  await (await session.button("Guardar")).click();
  await waitUntil(() => config().services.find((s) => s.name === "Chat")?.aiInstructions === "Answer formally." || undefined, "the instructions to be stored");
  await (await session.waitFor('[aria-label="Empezar otra conversación"]')).click();
  before = reports.length;
  await (await session.waitFor('[data-quick-action="summarize"]')).click();
  const answered = await reportSince(before, "instructions", "the quick action");
  assert.equal(answered.instructions, "Answer_formally.");
  assert.equal(answered.selection, "none");
  await session.waitFor("//div[contains(@class, 'markdown')]//strong[.='Selection:']", { using: "xpath" });
  await session.waitFor("//div[contains(@class, 'markdown')]//table//code[.='release']", { using: "xpath" });
  await session.waitFor("//div[contains(@class, 'markdown')]//a[@href='https://example.com/release']", { using: "xpath" });

  // Text selected in the page is offered as context and sent with the message.
  before = reports.length;
  await addService("Notes", `${pageBase}/assistant.html?instance=AI-notes&select=1`);
  await waitUntil(() => reports.slice(before).find((r) => r.instance === "AI-notes" && r.load), "the notes page to load", 20000);
  await (await session.waitFor('[data-field="assistant-input"]')).click();
  await session.waitFor('[data-field="assistant-selection"]', { timeout: 10000 });
  await (await session.waitFor('[data-quick-action="explain"]')).click();
  assert.equal(
    (await reportSince(before, "selection", "the selection to be sent")).selection,
    "Last_message:_the_release_is_on_Friday.",
  );
  await waitUntil(async () => (await session.findAll('[data-field="assistant-selection"]')).length === 0 || undefined, "the selection to be used up");
  await (await session.waitFor('[aria-label="Cerrar el asistente"]')).click();
});

test("lets an outside agent use a shared service through MCP", async () => {
  let before = reports.length;
  await addService("Team", `${pageBase}/assistant.html?instance=MCP`);
  await waitUntil(() => reports.slice(before).find((r) => r.instance === "MCP" && r.load), "the team page to load", 20000);
  const team = config().services.find((s) => s.name === "Team").id;

  await (await session.waitFor('[data-action="assistant"]')).click();
  await (await session.waitFor('[data-action="external-agents"]')).click();
  const port = await freePort();
  await (await session.waitFor('[data-field="mcp-port"]')).type(String(port));
  await (await session.waitFor('[data-field="mcp-enabled"]')).click();
  await waitUntil(() => (config().mcp?.enabled && config().mcp.port === port) || undefined, "the agent server to be on");
  const token = readFileSync(join(dataDir, "mcp-token"), "utf8").trim();
  const command = async () => (await (await session.waitFor('[data-field="mcp-command"]')).text()).trim();
  assert.ok(!(await command()).includes(token), "the token stays hidden");
  await (await session.waitFor('[data-action="mcp-show-token"]')).click();
  assert.equal(await command(), `claude mcp add --transport http portelo http://127.0.0.1:${port}/mcp --header "Authorization: Bearer ${token}"`);
  await (await session.waitFor(`[data-mcp-service="${team}"] [data-field="mcp-shared"]`)).click();
  await waitUntil(() => config().services.find((s) => s.id === team).mcpShared || undefined, "the service to be shared");

  const url = `http://127.0.0.1:${port}/mcp`;
  let sessionId;
  let nextId = 1;
  const post = (body, headers = {}) =>
    fetch(url, {
      method: "POST",
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
        accept: "application/json, text/event-stream",
        ...(sessionId ? { "mcp-session-id": sessionId } : {}),
        ...headers,
      },
      body: JSON.stringify(body),
    });
  const call = async (name, args = {}) => {
    const reply = await (await post({ jsonrpc: "2.0", id: nextId++, method: "tools/call", params: { name, arguments: args } })).json();
    return { failed: reply.result.isError, text: reply.result.content[0].text };
  };

  const page = await post({ jsonrpc: "2.0", id: 0, method: "ping" }, { origin: "https://evil.example" });
  assert.equal(page.status, 403, "web pages are turned away");
  const initialized = await post({
    jsonrpc: "2.0",
    id: nextId++,
    method: "initialize",
    params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "e2e-agent", version: "1" } },
  });
  sessionId = initialized.headers.get("mcp-session-id");
  assert.equal((await initialized.json()).result.serverInfo.name, "portelo");
  assert.equal((await post({ jsonrpc: "2.0", method: "notifications/initialized" })).status, 202);

  const listed = JSON.parse((await call("list_services")).text).services;
  assert.deepEqual(listed.map((s) => [s.name, s.open, s.access]), [["Team", true, "ask"]]);
  const read = await call("read_page", { service_id: team });
  assert.equal(read.failed, false);
  assert.match(read.text, /the release is on Friday/);
  const controls = JSON.parse((await call("list_elements", { service_id: team, query: "Message" })).text).elements;
  const composer = controls.find((e) => e.label.includes("Message #general")).id;

  // Each action waits for the user in Portelo's window.
  before = reports.length;
  const typing = call("type_text", { service_id: team, element_id: composer, text: "Hello from an agent" });
  await session.waitForText("El agente externo «e2e-agent» quiere hacer esto en Team:");
  await session.waitForText("Escribir en «Message #general»: «Hello from an agent»");
  await (await session.waitFor('[data-action="mcp-allow"]')).click();
  assert.equal((await typing).failed, false);
  const pressing = call("press_key", { service_id: team, element_id: composer, key: "Enter" });
  await session.waitForText("Pulsar Enter en «Message #general»");
  await (await session.waitFor('[data-action="mcp-allow"]')).click();
  assert.equal((await pressing).failed, false);
  const posted = await waitUntil(() => reports.slice(before).find((r) => r.instance === "MCP" && r.posted), "the message to be sent", 20000);
  assert.equal(posted.posted, "Hello_from_an_agent");

  const clicking = call("click", { service_id: team, element_id: composer });
  await (await session.waitFor('[data-action="mcp-deny"]')).click();
  assert.deepEqual(await clicking, { failed: true, text: "The user did not allow this action." });
  await session.waitForText("Actividad reciente");

  // Services that are not shared stay out of reach.
  const chat = config().services.find((s) => s.name === "Chat").id;
  assert.equal((await call("read_page", { service_id: chat })).failed, true);

  // Turned off, nothing listens any more.
  await (await session.waitFor('[data-field="mcp-enabled"]')).click();
  await waitUntil(() => config().mcp?.enabled === false || undefined, "the agent server to be off");
  await assert.rejects(post({ jsonrpc: "2.0", id: nextId++, method: "ping" }));
  await (await session.waitFor('[aria-label="Cerrar el asistente"]')).click();
});

test("switches the interface to English and back", async () => {
  await (await session.waitFor('[aria-label="Ajustes"]')).click();
  await (await session.waitFor("//select[@data-field='language']/option[contains(., 'English')]", { using: "xpath" })).click();
  await (await session.button("Guardar")).click();
  await waitUntil(() => config().language === "en", "language stored");
  await session.waitForText("Add service");
  assert.equal(await session.execute("return document.documentElement.lang"), "en");

  await (await session.waitFor('[aria-label="Settings"]')).click();
  await (await session.waitFor("//select[@data-field='language']/option[contains(., 'System default')]", { using: "xpath" })).click();
  await (await session.button("Save")).click();
  await waitUntil(() => config().language === undefined, "language cleared");
  await session.waitForText("Añadir servicio");
});

test("trusts a self-signed certificate for one service, also after a restart", async () => {
  await addService("Panel TLS", `${tlsBase}/echo?instance=tls`);
  const shown = await session.waitFor("[data-fingerprint]", { timeout: 20000 });
  assert.equal(await shown.text(), tlsFingerprint);
  assert.equal(reportsOf("tls").length, 0);
  await (await session.waitFor('[data-action="trust-certificate"]')).click();
  // On a slow machine the click can land before the card settles; if the page
  // has not loaded and the card is still there, trust it again.
  await waitForReport("tls", "host").catch(async () => {
    const stored = config().services.find((s) => s.name === "Panel TLS")?.trustedCertificates;
    const card = await session.find('[data-action="trust-certificate"]').catch(() => null);
    if (!card) throw new Error(`no page after trusting; trusted: ${JSON.stringify(stored)}`);
    await card.click();
    await waitForReport("tls", "host");
  });
  const service = config().services.find((s) => s.name === "Panel TLS");
  assert.deepEqual(service.trustedCertificates, [{ host: "localhost", fingerprint: tlsFingerprint }]);

  // After a restart the trusted certificate is accepted without asking.
  const before = reportsOf("tls").length;
  await quit();
  await launch();
  await session.execute(
    "[...document.querySelectorAll('aside li button')].find((b) => b.textContent.includes('Panel TLS')).click()",
  );
  await waitUntil(() => reportsOf("tls").length > before, "page loaded again over TLS");
  assert.equal((await session.findAll("[data-fingerprint]")).length, 0);

  // Trust belongs to that service: another one for the same server asks again.
  await addService("Panel TLS 2", `${tlsBase}/echo?instance=tls-other`);
  assert.equal(await (await session.waitFor("[data-fingerprint]", { timeout: 20000 })).text(), tlsFingerprint);
  assert.equal(reportsOf("tls-other").length, 0);
});

test("sends a service through its proxy with its own user agent", async () => {
  // This host only exists through the proxy (the test page server).
  await addService("Por proxy", "http://portelo-proxy.test/echo?instance=proxy");
  await session.waitForText("No se pudo cargar el servicio", 20000);
  // The list is long by now: the menu of its last row opens above it.
  await (await session.waitFor('[aria-label="Opciones de Por proxy"]')).click();
  await (await session.waitFor("//button[@role='menuitem'][contains(., 'Editar')]", { using: "xpath" })).click();
  await (await session.waitFor('[data-field="network"]')).click();
  await (await session.waitFor('[data-field="proxy"]')).type(pageBase);
  await (await session.waitFor('[data-field="user-agent"]')).type("PorteloTest/1.0 (e2e)");
  await (await session.button("Guardar cambios")).click();
  const ua = await waitForReport("proxy", "proxied", (v) => v === "1").then(() => reported("proxy", "ua"));
  assert.equal(decodeURIComponent(ua), "PorteloTest/1.0 (e2e)");
  assert.equal(reported("proxy", "host"), "portelo-proxy.test");
  const service = config().services.find((s) => s.name === "Por proxy");
  assert.equal(service.proxy, pageBase);
  assert.equal(service.userAgent, "PorteloTest/1.0 (e2e)");
});

test("exports the configuration and imports it into a new workspace", async () => {
  await (await session.waitFor('[aria-label="Ajustes"]')).click();
  await (await session.waitFor('[data-action="export-config"]')).click();
  const path = await waitUntil(async () => (await session.text()).match(/Guardada en (\S+\.json)/)?.[1], "export saved");
  assert.ok(path.startsWith(downloadsDir), path);
  const raw = readFileSync(path, "utf8");
  const exported = JSON.parse(raw);
  assert.equal(exported.format, "portelo-config");
  const original = config().services.find((s) => s.name === "Cuenta A");
  assert.ok(!raw.includes(original.id), "an export carries no profile ids");

  const source = exported.workspaces.find((w) => w.services.some((s) => s.name === "Cuenta A"));
  const copy = { ...exported, workspaces: [{ name: "Importado", services: source.services.filter((s) => s.name === "Cuenta A") }] };
  await session.execute(
    `const input = document.querySelector('[data-field="import-file"]');
     const data = new DataTransfer();
     data.items.add(new File([arguments[0]], "portelo.json", { type: "application/json" }));
     input.files = data.files;
     input.dispatchEvent(new Event("change"));`,
    [JSON.stringify(copy)],
  );
  await session.waitForText("Servicios que se añaden: 1");
  await session.waitForText("Espacios nuevos: 1");
  await (await session.waitFor('[data-action="confirm-import"]')).click();
  await session.waitForText("Servicios importados: 1");
  const imported = await waitUntil(() => {
    const workspace = config().workspaces.find((w) => w.name === "Importado");
    return workspace && config().services.find((s) => s.workspaceId === workspace.id);
  }, "imported service stored");
  assert.equal(imported.url, original.url);
  assert.notEqual(imported.id, original.id);
  await session.key("\uE00C"); // Escape
  await session.waitFor('[aria-label="Importado"]');
});

test("opens at login, and shows the window when there is no tray to wait in", async () => {
  const entry = join(homeDir, "config", "autostart", "portelo.desktop");
  await (await session.waitFor('[aria-label="Ajustes"]')).click();
  await (await session.waitFor('[data-field="autostart"]')).click();
  await (await session.button("Guardar")).click();
  await waitUntil(() => existsSync(entry), "autostart entry written");
  const exec = readFileSync(entry, "utf8").split("\n").find((line) => line.startsWith("Exec="));
  assert.ok(exec.endsWith(" --hidden"), exec);
  assert.ok(exec.includes("portelo"), exec);
  assert.equal(config().launchAtLogin, true);

  // A launch at login waits in the tray when the desktop shows one, and
  // shows the window otherwise.
  await quit();
  await launch(["--hidden"]);
  const state = await session.execute("return document.visibilityState");
  assert.equal(state, desktopShowsTray() ? "hidden" : "visible");
  if (state === "hidden") {
    await quit();
    await launch();
  }

  await (await session.waitFor('[aria-label="Ajustes"]')).click();
  await (await session.waitFor('[data-field="autostart"]')).click();
  await (await session.button("Guardar")).click();
  await waitUntil(() => !existsSync(entry), "autostart entry removed");
});

