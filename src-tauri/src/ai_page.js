// Page tools of the Portelo assistant. Rust evaluates `(this)(tool, args)`
// in the service page; the result is a JSON string: the tool's answer, or
// `{ "error": "..." }`.
(function (tool, args) {
  "use strict";
  const ATTR = "data-portelo-ai";
  // Marks the one control an approval was given for.
  const APPROVAL_ATTR = "data-portelo-approval";
  const MAX_TEXT = 20000;
  const MAX_SELECTION = 4000;
  const MAX_ELEMENTS = 150;
  const SELECTOR = [
    "a[href]",
    "button",
    "input:not([type=hidden])",
    "textarea",
    "select",
    "summary",
    "[contenteditable='']",
    "[contenteditable=true]",
    "[contenteditable=plaintext-only]",
    "[role=button]",
    "[role=link]",
    "[role=tab]",
    "[role=menuitem]",
    "[role=option]",
    "[role=checkbox]",
    "[role=switch]",
    "[role=radio]",
    "[role=textbox]",
    "[role=combobox]",
    "[role=treeitem]",
  ].join(",");

  function clean(text, max) {
    const value = String(text || "").replace(/\s+/g, " ").trim();
    return value.length > max ? value.slice(0, max) + "…" : value;
  }

  function visible(el) {
    const rect = el.getBoundingClientRect();
    if (rect.width < 1 || rect.height < 1) return false;
    const style = getComputedStyle(el);
    return style.visibility !== "hidden" && style.display !== "none" && Number(style.opacity) > 0;
  }

  function onScreen(el) {
    const rect = el.getBoundingClientRect();
    return rect.bottom > 0 && rect.right > 0 && rect.top < innerHeight && rect.left < innerWidth;
  }

  function roleOf(el) {
    const role = el.getAttribute("role");
    if (role) return role;
    const tag = el.tagName.toLowerCase();
    if (tag === "a") return "link";
    if (tag === "textarea") return "textbox";
    if (tag === "select") return "select";
    if (tag === "summary") return "button";
    if (tag === "input") {
      const type = (el.getAttribute("type") || "text").toLowerCase();
      if (["button", "submit", "reset", "image"].includes(type)) return "button";
      if (type === "checkbox" || type === "radio") return type;
      return "textbox";
    }
    if (el.isContentEditable) return "editor";
    return tag;
  }

  function labelOf(el) {
    const labelledBy = el.getAttribute("aria-labelledby");
    const byId = labelledBy
      ? labelledBy
          .split(/\s+/)
          .map((id) => document.getElementById(id)?.innerText || "")
          .join(" ")
      : "";
    const fieldLabel = el.labels && el.labels.length ? el.labels[0].innerText : "";
    return clean(
      el.getAttribute("aria-label") ||
        byId ||
        fieldLabel ||
        el.getAttribute("title") ||
        el.getAttribute("placeholder") ||
        el.innerText ||
        el.getAttribute("alt") ||
        el.getAttribute("name") ||
        "",
      120,
    );
  }

  function describe(el, id) {
    const item = { id, role: roleOf(el), label: labelOf(el) };
    if (el.tagName === "A" && el.href) item.href = clean(el.href, 200);
    if ("value" in el && typeof el.value === "string" && el.type !== "password" && el.value) {
      item.value = clean(el.value, 200);
    }
    if (el.type === "password") item.password = true;
    if (el.isContentEditable && el.innerText.trim()) item.value = clean(el.innerText, 200);
    if ("checked" in el && (el.type === "checkbox" || el.type === "radio")) item.checked = el.checked;
    const checked = el.getAttribute("aria-checked") || el.getAttribute("aria-selected");
    if (checked) item.checked = checked === "true";
    if (el.disabled || el.getAttribute("aria-disabled") === "true") item.disabled = true;
    return item;
  }

  function element(id) {
    const el = document.querySelector("[" + ATTR + '="' + Number(id) + '"]');
    if (!el || !el.isConnected) {
      throw new Error("element " + id + " is gone; call list_elements again");
    }
    // An approved action runs only on the very control the user saw, still
    // labelled as they saw it: ids are given again on every list, by any
    // caller, and two controls may share a label.
    if (typeof args.approval_token === "string") {
      if (el.getAttribute(APPROVAL_ATTR) !== args.approval_token || labelOf(el) !== args.expect_label) {
        throw new Error("element " + id + " has changed; call list_elements again");
      }
      el.removeAttribute(APPROVAL_ATTR);
    }
    return el;
  }

  // Text selected in the page, or inside the focused text field (whose
  // selection the document selection does not include).
  function selectedText() {
    const field = document.activeElement;
    if (
      (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement) &&
      typeof field.selectionStart === "number" &&
      field.selectionStart !== field.selectionEnd
    ) {
      return clean(field.value.slice(field.selectionStart, field.selectionEnd), MAX_SELECTION);
    }
    return clean(String(getSelection() || ""), MAX_SELECTION);
  }

  function selection() {
    return { selection: selectedText() };
  }

  // Internal: the control an action would use, to show it for approval.
  function describeElement() {
    const el = element(args.element_id);
    document.querySelectorAll("[" + APPROVAL_ATTR + "]").forEach((old) => old.removeAttribute(APPROVAL_ATTR));
    const token = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
    el.setAttribute(APPROVAL_ATTR, token);
    return { role: roleOf(el), label: labelOf(el), token };
  }

  function readPage() {
    const start = Math.max(0, Number(args.start) || 0);
    const full = (document.body ? document.body.innerText : "").replace(/\n{3,}/g, "\n\n").trim();
    const text = full.slice(start, start + MAX_TEXT);
    const selection = selectedText();
    const result = { title: document.title, url: location.href, text, length: full.length };
    if (start + MAX_TEXT < full.length) result.next_start = start + MAX_TEXT;
    if (selection) result.selection = selection;
    return result;
  }

  function listElements() {
    document.querySelectorAll("[" + ATTR + "]").forEach((el) => el.removeAttribute(ATTR));
    const query = clean(args.query, 200).toLowerCase();
    const everywhere = args.everywhere === true;
    const items = [];
    let id = 0;
    let more = 0;
    for (const el of document.querySelectorAll(SELECTOR)) {
      if (!visible(el) || (!everywhere && !onScreen(el))) continue;
      const item = describe(el, id + 1);
      const haystack = (item.label + " " + (item.value || "") + " " + (item.href || "")).toLowerCase();
      if (query && !haystack.includes(query)) continue;
      if (items.length >= MAX_ELEMENTS) {
        more += 1;
        continue;
      }
      id += 1;
      el.setAttribute(ATTR, String(id));
      items.push(item);
    }
    const result = { elements: items };
    if (more) result.not_listed = more;
    return result;
  }

  function click() {
    const el = element(args.element_id);
    el.scrollIntoView({ block: "center", inline: "nearest" });
    const rect = el.getBoundingClientRect();
    const point = { bubbles: true, cancelable: true, composed: true, view: window, clientX: rect.left + rect.width / 2, clientY: rect.top + rect.height / 2, button: 0 };
    el.dispatchEvent(new PointerEvent("pointerdown", point));
    el.dispatchEvent(new MouseEvent("mousedown", point));
    if (typeof el.focus === "function") el.focus();
    el.dispatchEvent(new PointerEvent("pointerup", point));
    el.dispatchEvent(new MouseEvent("mouseup", point));
    el.click();
    return { done: true, clicked: labelOf(el) };
  }

  function typeText() {
    const el = element(args.element_id);
    const text = String(args.text ?? "");
    el.scrollIntoView({ block: "center", inline: "nearest" });
    el.focus();
    if (el.isContentEditable) {
      const range = document.createRange();
      range.selectNodeContents(el);
      if (!args.replace) range.collapse(false);
      const selection = getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      if (!document.execCommand("insertText", false, text)) {
        throw new Error("the editor did not accept the text");
      }
    } else if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
      const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      const setter = Object.getOwnPropertyDescriptor(proto, "value").set;
      setter.call(el, args.replace ? text : el.value + text);
      el.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertText", data: text }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    } else {
      throw new Error("element " + args.element_id + " is not a text field");
    }
    return { done: true };
  }

  const KEY_CODES = { Enter: 13, Escape: 27, Tab: 9, Backspace: 8, ArrowUp: 38, ArrowDown: 40, ArrowLeft: 37, ArrowRight: 39, " ": 32 };

  function pressKey() {
    const key = String(args.key || "");
    if (!(key in KEY_CODES)) throw new Error("unsupported key " + key);
    const target = args.element_id != null ? element(args.element_id) : document.activeElement || document.body;
    if (args.element_id != null && typeof target.focus === "function") target.focus();
    const init = {
      key,
      code: key === " " ? "Space" : key,
      keyCode: KEY_CODES[key],
      which: KEY_CODES[key],
      bubbles: true,
      cancelable: true,
      composed: true,
      shiftKey: args.shift === true,
      ctrlKey: args.ctrl === true,
    };
    const accepted = target.dispatchEvent(new KeyboardEvent("keydown", init));
    if (key === "Enter") target.dispatchEvent(new KeyboardEvent("keypress", init));
    target.dispatchEvent(new KeyboardEvent("keyup", init));
    if (accepted && key === "Enter" && target.form && target.tagName === "INPUT") {
      target.form.requestSubmit();
    }
    return { done: true };
  }

  function scrollable(el) {
    for (let node = el; node && node !== document.body; node = node.parentElement) {
      const style = getComputedStyle(node);
      if (/(auto|scroll|overlay)/.test(style.overflowY) && node.scrollHeight > node.clientHeight + 1) return node;
    }
    return null;
  }

  /** The biggest scrolling area on screen, which holds the main content. */
  function mainScroller() {
    let best = null;
    let bestArea = 0;
    for (const node of document.querySelectorAll("body *")) {
      if (node.scrollHeight <= node.clientHeight + 1) continue;
      const style = getComputedStyle(node);
      if (!/(auto|scroll|overlay)/.test(style.overflowY) || !visible(node)) continue;
      const area = node.clientWidth * node.clientHeight;
      if (area > bestArea) {
        best = node;
        bestArea = area;
      }
    }
    return best;
  }

  function scroll() {
    const target =
      (args.element_id != null && scrollable(element(args.element_id))) ||
      mainScroller() ||
      document.scrollingElement ||
      document.documentElement;
    const page = target.clientHeight * 0.8;
    const direction = String(args.direction || "down");
    if (direction === "top") target.scrollTop = 0;
    else if (direction === "bottom") target.scrollTop = target.scrollHeight;
    else target.scrollTop += direction === "up" ? -page : page;
    return {
      done: true,
      at_top: target.scrollTop <= 0,
      at_bottom: target.scrollTop + target.clientHeight >= target.scrollHeight - 1,
    };
  }

  const TOOLS = {
    read_page: readPage,
    selection,
    list_elements: listElements,
    click,
    type_text: typeText,
    press_key: pressKey,
    scroll,
    describe_element: describeElement,
  };

  try {
    if (!(tool in TOOLS)) throw new Error("unknown tool " + tool);
    return JSON.stringify(TOOLS[tool]());
  } catch (error) {
    return JSON.stringify({ error: String((error && error.message) || error) });
  }
})
