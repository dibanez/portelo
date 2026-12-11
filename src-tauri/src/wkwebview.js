// Added by Portelo to every frame of a service page on macOS (wkwebview.rs),
// for what WKWebView does not do itself: web notifications, which go to the
// "portelo" message handler, and muting the page's sound.
(function () {
  "use strict";
  if (window.__porteloPage) return;
  Object.defineProperty(window, "__porteloPage", { value: true });

  function post(message) {
    try {
      window.webkit.messageHandlers.portelo.postMessage(JSON.stringify(message));
    } catch (error) {
      // No handler: nothing to tell.
    }
  }

  // ---- Notifications -------------------------------------------------------

  // Notifications this document showed that can still be clicked or
  // closed, by id. Ids are unique per document (a reload or a frame starts
  // its own), so they never reach another document's notifications.
  var shown = new Map();
  var documentId = Math.random().toString(36).slice(2, 10);
  var nextId = 1;

  // A new notification with a tag replaces the earlier one with that tag,
  // which can no longer be clicked or closed.
  function replaceTagged(tag) {
    if (!tag) return;
    shown.forEach(function (notification, id) {
      if (notification.tag === tag) shown.delete(id);
    });
  }

  class PorteloNotification extends EventTarget {
    constructor(title, options) {
      super();
      if (arguments.length === 0) {
        throw new TypeError("Failed to construct 'Notification': 1 argument required.");
      }
      options = options || {};
      this.title = String(title);
      this.body = options.body === undefined ? "" : String(options.body);
      this.tag = options.tag === undefined ? "" : String(options.tag);
      this.icon = options.icon === undefined ? "" : String(options.icon);
      this.data = options.data === undefined ? null : options.data;
      this.silent = Boolean(options.silent);
      this.onclick = null;
      this.onshow = null;
      this.onclose = null;
      this.onerror = null;
      var id = documentId + "-" + nextId++;
      Object.defineProperty(this, "__porteloId", { value: id });
      replaceTagged(this.tag);
      shown.set(id, this);
      post({ kind: "show", id: id, title: this.title, body: this.body, tag: this.tag, silent: this.silent });
      var notification = this;
      setTimeout(function () {
        notification.__porteloFire("show");
      }, 0);
    }

    static get permission() {
      return "granted";
    }

    static requestPermission(callback) {
      if (typeof callback === "function") callback("granted");
      return Promise.resolve("granted");
    }

    static get maxActions() {
      return 0;
    }

    close() {
      if (!shown.has(this.__porteloId)) return;
      shown.delete(this.__porteloId);
      post({ kind: "close", id: this.__porteloId, tag: this.tag });
      this.__porteloFire("close");
    }

    __porteloFire(type) {
      var event = new Event(type, { cancelable: type === "click" });
      var handler = this["on" + type];
      if (typeof handler === "function") handler.call(this, event);
      this.dispatchEvent(event);
    }
  }

  Object.defineProperty(window, "Notification", {
    value: PorteloNotification,
    writable: true,
    configurable: true,
  });

  function clicked(id) {
    var notification = shown.get(id);
    if (!notification) return false;
    shown.delete(id);
    window.focus();
    notification.__porteloFire("click");
    return true;
  }

  // wkwebview.rs calls this in the main frame, which passes the click on to
  // the frame whose notification it was.
  Object.defineProperty(window, "__porteloNotificationClicked", {
    value: function (id) {
      if (clicked(id)) return;
      for (var i = 0; i < window.frames.length; i++) {
        try {
          window.frames[i].postMessage({ porteloNotificationClicked: String(id) }, "*");
        } catch (error) {
          // A frame that went away.
        }
      }
    },
  });

  // Each permission check gets its own status, as in a browser.
  function permissionStatus() {
    var status = new EventTarget();
    Object.defineProperty(status, "state", { value: "granted", enumerable: true });
    Object.defineProperty(status, "status", { value: "granted", enumerable: true });
    Object.defineProperty(status, "name", { value: "notifications", enumerable: true });
    status.onchange = null;
    return status;
  }

  // Pages that ask before notifying get the same answer as Notification.
  if (navigator.permissions && navigator.permissions.query) {
    var query = navigator.permissions.query.bind(navigator.permissions);
    navigator.permissions.query = function (descriptor) {
      if (descriptor && descriptor.name === "notifications") {
        return Promise.resolve(permissionStatus());
      }
      return query(descriptor);
    };
  }

  // ---- Sound -----------------------------------------------------------------

  var muted = false;
  // Media elements Portelo muted, to unmute them (and only them) again.
  var silenced = [];
  // Every media element that played, also those outside the document
  // (`new Audio()`) or inside shadow roots, which a query does not find.
  var played = [];
  var seen = new WeakSet();
  // The gain node in front of each audio context's destination.
  var gains = [];

  function silence(element) {
    if (!element.muted) {
      element.muted = true;
      silenced.push(new WeakRef(element));
    }
  }

  function saw(element) {
    if (!(element instanceof HTMLMediaElement) || seen.has(element)) return;
    seen.add(element);
    played.push(new WeakRef(element));
  }

  var play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () {
    saw(this);
    if (muted) silence(this);
    return play.apply(this, arguments);
  };

  // Media that starts by itself (`autoplay`) never calls play().
  window.addEventListener(
    "play",
    function (event) {
      var element = event.composedPath ? event.composedPath()[0] : event.target;
      saw(element);
      if (muted && element instanceof HTMLMediaElement) silence(element);
    },
    true
  );

  // Web Audio: the destination pages connect to is a gain node, set to zero
  // while muted. Offline contexts render to memory, not to the speakers.
  var Base = window.BaseAudioContext || window.AudioContext;
  var described = Base && Object.getOwnPropertyDescriptor(Base.prototype, "destination");
  if (described && described.get) {
    var destinationOf = described.get;
    var gainOf = new WeakMap();
    Object.defineProperty(Base.prototype, "destination", {
      configurable: true,
      enumerable: described.enumerable,
      get: function () {
        var destination = destinationOf.call(this);
        if (window.OfflineAudioContext && this instanceof window.OfflineAudioContext) {
          return destination;
        }
        var gain = gainOf.get(this);
        if (!gain) {
          gain = this.createGain();
          gain.gain.value = muted ? 0 : 1;
          gain.connect(destination);
          // Pages read these from the destination.
          ["maxChannelCount"].forEach(function (name) {
            Object.defineProperty(gain, name, {
              get: function () {
                return destination[name];
              },
            });
          });
          gainOf.set(this, gain);
          gains.push(new WeakRef(gain));
        }
        return gain;
      },
    });
  }

  Object.defineProperty(window, "__porteloSetMuted", {
    value: function (value) {
      muted = Boolean(value);
      if (muted) {
        document.querySelectorAll("audio, video").forEach(silence);
        played = played.filter(function (reference) {
          var element = reference.deref();
          if (element) silence(element);
          return Boolean(element);
        });
      } else {
        silenced.forEach(function (reference) {
          var element = reference.deref();
          if (element) element.muted = false;
        });
        silenced = [];
      }
      gains.forEach(function (reference) {
        var gain = reference.deref();
        if (gain) gain.gain.value = muted ? 0 : 1;
      });
      for (var i = 0; i < window.frames.length; i++) {
        try {
          window.frames[i].postMessage({ porteloMuted: muted }, "*");
        } catch (error) {
          // A frame that went away.
        }
      }
    },
  });

  // Frames follow their parent.
  window.addEventListener("message", function (event) {
    if (window === window.top || event.source !== window.parent || !event.data) return;
    if (typeof event.data.porteloMuted === "boolean") {
      window.__porteloSetMuted(event.data.porteloMuted);
    }
    if (typeof event.data.porteloNotificationClicked === "string") {
      window.__porteloNotificationClicked(event.data.porteloNotificationClicked);
    }
  });
})();
