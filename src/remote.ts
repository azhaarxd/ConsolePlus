// The phone remote page, served by Console+ on the local network (remote.rs). It pairs with
// a PIN, keeps its token in this phone's storage, and sends button presses, text, media keys
// and volume over a WebSocket. In `npm run dev` it runs on its own and logs what it would send.
import "./remote.css";

const MOCK = import.meta.env.DEV;
const TOKEN_KEY = "consoleplus.remoteToken";
const HOLD_FOR_HOME_MS = 600;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const pairView = $("pair");
const remoteView = $("remote");
const status = $("status");

let socket: WebSocket | null = null;
let retry = 0;
let retryTimer = 0;
/** Connections that closed before opening, in a row: likely a removed phone. */
let failures = 0;

function token(): string | null {
  try {
    return localStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

function setStatus(text: string, state: "ok" | "wait" | "bad") {
  status.textContent = text;
  status.dataset.state = state;
}

function show(paired: boolean) {
  pairView.hidden = paired;
  remoteView.hidden = !paired;
  if (paired) connect();
  else {
    socket?.close();
    socket = null;
    $<HTMLInputElement>("pin").focus();
  }
}

function send(message: object) {
  if (MOCK) {
    console.info("[remote] send", message);
    setStatus(`Preview: ${JSON.stringify(message)}`, "ok");
    return;
  }
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify(message));
}

function connect() {
  if (MOCK) {
    setStatus("Preview (not connected)", "ok");
    return;
  }
  const saved = token();
  if (!saved) return show(false);
  clearTimeout(retryTimer);
  setStatus("Connecting…", "wait");
  const ws = new WebSocket(`ws://${location.host}/api/ws?token=${encodeURIComponent(saved)}`);
  let opened = false;
  ws.onopen = () => {
    opened = true;
    retry = 0;
    failures = 0;
    setStatus("Connected", "ok");
  };
  ws.onclose = () => {
    if (socket !== ws) return;
    socket = null;
    if (!opened) failures += 1;
    if (failures >= 3) {
      setStatus("Can't connect. Is Console+ on, and this phone still paired?", "bad");
    } else {
      setStatus("Reconnecting…", "wait");
    }
    retry = Math.min(retry + 1, 5);
    retryTimer = window.setTimeout(connect, 600 * 2 ** retry);
  };
  socket = ws;
}

// Pairing.
$<HTMLFormElement>("pair-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const error = $("pair-error");
  const pin = $<HTMLInputElement>("pin").value.trim();
  const name = $<HTMLInputElement>("name").value.trim() || guessName();
  error.textContent = "";
  if (MOCK) {
    localStorage.setItem(TOKEN_KEY, "preview");
    return show(true);
  }
  try {
    const response = await fetch("/api/pair", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ pin, name }),
    });
    if (!response.ok) {
      error.textContent = (await response.text()) || "Pairing didn't work. Try a new PIN.";
      return;
    }
    const { token } = (await response.json()) as { token: string };
    localStorage.setItem(TOKEN_KEY, token);
    failures = 0;
    show(true);
  } catch {
    error.textContent = "Couldn't reach Console+. Is this phone on the same network?";
  }
});

function guessName(): string {
  const agent = navigator.userAgent;
  if (/iPhone/.test(agent)) return "iPhone";
  if (/iPad/.test(agent)) return "iPad";
  const android = agent.match(/Android[^;]*;\s*([^;)]+?)(?:\sBuild|\))/);
  return android?.[1]?.trim() || "Phone";
}

$("unpair").addEventListener("click", () => {
  if (!confirm("Unpair this phone? You'll need a new PIN to use it again.")) return;
  localStorage.removeItem(TOKEN_KEY);
  show(false);
});

// Buttons: pressed while touched, so held directions repeat like a controller's.
const buzz = () => navigator.vibrate?.(8);
for (const element of document.querySelectorAll<HTMLButtonElement>("[data-button]")) {
  const button = element.dataset.button!;
  let down = false;
  const release = () => {
    if (!down) return;
    down = false;
    element.classList.remove("down");
    send({ t: "button", b: button, p: false });
  };
  element.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    element.setPointerCapture(event.pointerId);
    down = true;
    element.classList.add("down");
    buzz();
    send({ t: "button", b: button, p: true });
  });
  element.addEventListener("pointerup", release);
  element.addEventListener("pointercancel", release);
  element.addEventListener("lostpointercapture", release);
  element.addEventListener("contextmenu", (event) => event.preventDefault());
}

// PS: a tap is the PS button, a hold goes Home.
{
  const ps = $<HTMLButtonElement>("ps");
  let timer = 0;
  let held = false;
  ps.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    ps.setPointerCapture(event.pointerId);
    ps.classList.add("down");
    buzz();
    held = false;
    timer = window.setTimeout(() => {
      held = true;
      navigator.vibrate?.(30);
      send({ t: "home" });
    }, HOLD_FOR_HOME_MS);
  });
  const end = () => {
    if (!ps.classList.contains("down")) return;
    ps.classList.remove("down");
    clearTimeout(timer);
    if (!held) {
      send({ t: "button", b: "ps", p: true });
      send({ t: "button", b: "ps", p: false });
    }
  };
  ps.addEventListener("pointerup", end);
  ps.addEventListener("pointercancel", () => { clearTimeout(timer); ps.classList.remove("down"); });
  ps.addEventListener("contextmenu", (event) => event.preventDefault());
}

for (const element of document.querySelectorAll<HTMLButtonElement>("[data-media]")) {
  element.addEventListener("click", () => { buzz(); send({ t: "media", a: element.dataset.media }); });
}
for (const element of document.querySelectorAll<HTMLButtonElement>("[data-volume]")) {
  element.addEventListener("click", () => { buzz(); send({ t: "volume", d: Number(element.dataset.volume) }); });
}
for (const element of document.querySelectorAll<HTMLButtonElement>("[data-key]")) {
  element.addEventListener("click", () => { buzz(); send({ t: "key", k: element.dataset.key }); });
}

$<HTMLFormElement>("type-form").addEventListener("submit", (event) => {
  event.preventDefault();
  const input = $<HTMLInputElement>("text");
  // Line breaks and other control characters aren't sent: use Enter for a new line.
  const text = input.value.replace(/[\u0000-\u001f\u007f]/g, "");
  if (!text) return;
  send({ t: "text", s: text });
  input.value = "";
});

// Panels.
for (const tab of document.querySelectorAll<HTMLButtonElement>("[data-panel]")) {
  tab.addEventListener("click", () => {
    for (const other of document.querySelectorAll<HTMLButtonElement>("[data-panel]")) {
      const current = other === tab;
      other.classList.toggle("current", current);
      $(`panel-${other.dataset.panel}`).hidden = !current;
    }
  });
}

// Reconnect straight away when the phone comes back to this page.
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && !remoteView.hidden && !socket) {
    retry = 0;
    connect();
  }
});

show(Boolean(token()));
