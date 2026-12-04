// Console+ bridge, API 1. Copy this file into your theme or plugin and load it with
// <script src="consoleplus-bridge.js"></script> before your own script.
// Docs: docs/THEMES.md and docs/PLUGINS.md in the Console+ repository. Types: consoleplus-bridge.d.ts.
(function () {
  "use strict";
  var API = 1;
  var listeners = { init: [], update: [], clock: [], input: [], focus: [] };
  var host = window.parent;

  function send(call, args) {
    var message = { consoleplus: API, call: call };
    for (var key in args || {}) message[key] = args[key];
    host.postMessage(message, "*");
  }

  window.addEventListener("message", function (event) {
    if (event.source !== host) return;
    var message = event.data;
    if (!message || typeof message.type !== "string" || message.type.indexOf("consoleplus:") !== 0) return;
    var handlers = listeners[message.type.slice("consoleplus:".length)];
    if (!handlers) return;
    for (var i = 0; i < handlers.length; i++) {
      try {
        handlers[i](message);
      } catch (error) {
        console.error(error);
      }
    }
  });

  window.ConsolePlus = {
    api: API,
    /** Listen for "init", "update", "clock", "input" or "focus". Returns a function that stops listening. */
    on: function (name, handler) {
      if (!listeners[name]) throw new Error("Console+ has no \"" + name + "\" event.");
      listeners[name].push(handler);
      return function () {
        listeners[name] = listeners[name].filter(function (known) { return known !== handler; });
      };
    },
    /** Say you're ready, within 3 seconds of loading, or Console+ shows its built-in screen. */
    ready: function () { send("ready"); },
    launchGame: function (id) { send("launchGame", { id: id }); },
    launchApp: function (id) { send("launchApp", { id: id }); },
    /** "control-center", "search", "settings", "game-library" or "trophies". */
    openOverlay: function (overlay) { send("openOverlay", { overlay: overlay }); },
    /** "move", "select" or "back". */
    playSound: function (sound) { send("playSound", { sound: sound }); },
    /** Sets the game Console+ treats as selected (its music and background colours). */
    setFocusedGame: function (id) { send("setFocusedGame", { id: id }); },
    /** Gives the controller back to Console+ (focus moves to the top bar). */
    leave: function () { send("leave"); },
  };
})();
