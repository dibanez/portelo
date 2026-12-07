// Minimal W3C WebDriver client for the end-to-end tests, talking to
// tauri-driver. Only what the tests need; no dependencies.

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

export class Session {
  constructor(base, id) {
    this.base = base;
    this.id = id;
  }

  static async create(base, application, timeoutMs = 30000, args = []) {
    const deadline = Date.now() + timeoutMs;
    let lastError;
    // tauri-driver needs a moment to start listening.
    while (Date.now() < deadline) {
      try {
        const value = await request(base, "POST", "/session", {
          capabilities: { alwaysMatch: { browserName: "wry", "tauri:options": { application, args } } },
        });
        return new Session(base, value.sessionId);
      } catch (error) {
        lastError = error;
        await sleep(300);
      }
    }
    throw lastError;
  }

  cmd(method, path, body) {
    return request(this.base, method, `/session/${this.id}${path}`, body);
  }

  async delete() {
    await this.cmd("DELETE", "").catch(() => {});
  }

  async find(selector, using = "css selector") {
    const value = await this.cmd("POST", "/element", { using, value: selector });
    return new Element(this, value[ELEMENT]);
  }

  async findAll(selector, using = "css selector") {
    const values = await this.cmd("POST", "/elements", { using, value: selector });
    return values.map((v) => new Element(this, v[ELEMENT]));
  }

  /** Waits until `selector` matches, and returns the element. */
  async waitFor(selector, { using = "css selector", timeout = 15000 } = {}) {
    return waitUntil(() => this.find(selector, using), `element ${selector}`, timeout);
  }

  /** Finds a button by its visible text. */
  button(text) {
    return this.waitFor(`//button[contains(normalize-space(.), ${xpathString(text)})]`, { using: "xpath" });
  }

  execute(script, args = []) {
    return this.cmd("POST", "/execute/sync", { script, args });
  }

  async text() {
    return this.execute("return document.body.innerText");
  }

  async waitForText(text, timeout = 15000) {
    return waitUntil(
      async () => ((await this.text()).includes(text) ? true : undefined),
      `text «${text}»`,
      timeout,
    );
  }

  /** Presses `key` while holding Control (Ctrl+key). */
  async ctrl(key) {
    const control = "\uE009";
    await this.cmd("POST", "/actions", {
      actions: [
        {
          type: "key",
          id: "kbd",
          actions: [
            { type: "keyDown", value: control },
            { type: "keyDown", value: key },
            { type: "keyUp", value: key },
            { type: "keyUp", value: control },
          ],
        },
      ],
    });
    await this.cmd("DELETE", "/actions");
  }

  async key(key) {
    await this.cmd("POST", "/actions", {
      actions: [{ type: "key", id: "kbd", actions: [{ type: "keyDown", value: key }, { type: "keyUp", value: key }] }],
    });
    await this.cmd("DELETE", "/actions");
  }
}

export class Element {
  constructor(session, id) {
    this.session = session;
    this.id = id;
  }

  /**
   * Clicks the element after centring it in its scroll container: WebDriver
   * only scrolls elements that are out of view, so one already in view but
   * under a sticky button row would get the click intercepted.
   */
  /** Clicks the element, retrying for a while if something still covers it
   * (a dialog that is closing, for instance). */
  async click() {
    await this.session.execute("arguments[0].scrollIntoView({ block: 'center', inline: 'nearest' })", [
      { [ELEMENT]: this.id },
    ]);
    const deadline = Date.now() + 5000;
    for (;;) {
      try {
        return await this.session.cmd("POST", `/element/${this.id}/click`, {});
      } catch (error) {
        if (!/click intercepted|not interactable/.test(error.message) || Date.now() > deadline) throw error;
        await sleep(200);
      }
    }
  }

  async type(text) {
    await this.session.cmd("POST", `/element/${this.id}/clear`, {});
    return this.session.cmd("POST", `/element/${this.id}/value`, { text });
  }

  text() {
    return this.session.cmd("GET", `/element/${this.id}/text`);
  }

  attribute(name) {
    return this.session.cmd("GET", `/element/${this.id}/attribute/${name}`);
  }
}

async function request(base, method, path, body) {
  const response = await fetch(base + path, {
    method,
    headers: body ? { "content-type": "application/json" } : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  const json = await response.json().catch(() => ({}));
  if (!response.ok || json.value?.error) {
    throw new Error(`${method} ${path}: ${json.value?.error ?? response.status} ${json.value?.message ?? ""}`);
  }
  return json.value;
}

export function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export async function waitUntil(probe, what, timeout = 15000) {
  const deadline = Date.now() + timeout;
  let lastError;
  while (Date.now() < deadline) {
    try {
      const value = await probe();
      if (value !== undefined && value !== false) return value;
    } catch (error) {
      lastError = error;
    }
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${what}${lastError ? `: ${lastError.message}` : ""}`);
}

function xpathString(text) {
  return text.includes("'") ? `"${text}"` : `'${text}'`;
}
