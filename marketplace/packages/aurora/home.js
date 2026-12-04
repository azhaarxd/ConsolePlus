// Aurora's Home: a shelf of games with the selected one large. Left and Right choose a game,
// Cross plays it, Square opens the Game Library, Triangle opens Search, and Up (or Circle)
// gives the controller back to Console+.
(function () {
  "use strict";
  var games = [];
  var selected = 0;
  var focused = false;
  var shelf = document.getElementById("shelf");
  var heroArt = document.getElementById("hero-art");

  function plural(count, word) {
    return count + " " + word + (count === 1 ? "" : "s");
  }

  function describe(game) {
    var hours = Math.floor(game.playtimeMinutes / 60);
    var played = game.playtimeMinutes === 0 ? "Not played yet" :
      hours >= 1 ? plural(hours, "hour") + " played" : plural(game.playtimeMinutes, "minute") + " played";
    return game.source ? played + " · " + game.source : played;
  }

  function showSelected(announce) {
    var game = games[selected];
    var cards = shelf.children;
    for (var i = 0; i < cards.length; i++) cards[i].classList.toggle("selected", i === selected);
    if (!game) return;
    document.getElementById("title").textContent = game.title;
    document.getElementById("meta").textContent = describe(game);
    var art = game.hero || game.grid;
    heroArt.classList.remove("shown");
    if (art) {
      heroArt.onload = function () { heroArt.classList.add("shown"); };
      heroArt.src = art;
    } else {
      heroArt.removeAttribute("src");
    }
    if (cards[selected]) cards[selected].scrollIntoView({ inline: "center", block: "nearest" });
    if (announce) ConsolePlus.setFocusedGame(game.id);
  }

  function render(data) {
    var previous = games[selected] && games[selected].id;
    games = data.games.slice(0, 30);
    document.getElementById("greeting").textContent = data.clock + " · " + data.profileName;
    var keep = games.findIndex(function (game) { return game.id === (previous || data.focusedGameId); });
    selected = keep >= 0 ? keep : 0;
    shelf.textContent = "";
    games.forEach(function (game) {
      var card = document.createElement("li");
      card.className = "card";
      card.textContent = game.title;
      if (game.grid) {
        card.classList.add("has-art");
        card.style.backgroundImage = "url(\"" + game.grid.replace(/"/g, "%22") + "\")";
      }
      shelf.appendChild(card);
    });
    showSelected(false);
  }

  function setHint() {
    document.getElementById("hint").textContent = focused && games.length
      ? "Cross: play · Square: library · Triangle: search · Up: back to the top bar"
      : "";
  }

  ConsolePlus.on("init", function (message) {
    render(message.data);
    ConsolePlus.ready();
  });
  ConsolePlus.on("update", function (message) { render(message.data); });
  ConsolePlus.on("focus", function (message) {
    focused = message.focused;
    document.body.classList.toggle("focused", focused);
    setHint();
  });
  ConsolePlus.on("input", function (message) {
    switch (message.button) {
      case "left":
      case "right": {
        var next = selected + (message.button === "right" ? 1 : -1);
        if (next < 0 || next >= games.length) return;
        selected = next;
        ConsolePlus.playSound("move");
        showSelected(true);
        return;
      }
      case "cross":
        if (games[selected]) {
          ConsolePlus.playSound("select");
          ConsolePlus.launchGame(games[selected].id);
        }
        return;
      case "square":
        ConsolePlus.openOverlay("game-library");
        return;
      case "triangle":
        ConsolePlus.openOverlay("search");
        return;
      case "up":
      case "circle":
        ConsolePlus.leave();
        return;
    }
  });
})();
