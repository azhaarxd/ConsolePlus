// A clock widget. Select it (Cross) to switch between 12 and 24 hours. Widgets are sandboxed
// with no storage, so the choice lasts until Console+ restarts.
(function () {
  "use strict";
  var twentyFour = false;

  function tick() {
    var now = new Date();
    document.getElementById("time").textContent = now.toLocaleTimeString([], {
      hour: "numeric",
      minute: "2-digit",
      hour12: !twentyFour,
    });
    document.getElementById("date").textContent = now.toLocaleDateString([], {
      weekday: "long",
      day: "numeric",
      month: "long",
    });
  }

  ConsolePlus.on("init", function (message) {
    document.body.classList.toggle("tall", message.slot === "control-center");
    tick();
    setInterval(tick, 1000);
    ConsolePlus.ready();
  });
  ConsolePlus.on("input", function (message) {
    if (message.button !== "cross") return;
    twentyFour = !twentyFour;
    ConsolePlus.playSound("select");
    tick();
  });
})();
