<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { focusManager, focusable } from "../../focus.svelte";
  import { playSelect } from "../../sound";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";
  import { deck } from "../../state/deck.svelte";
  import { storeService, type StoreCategory, type StoreGame, type StoreGameDetails } from "../../storeService";

  const categories: { id: StoreCategory; label: string }[] = [
    { id: "trending", label: "Trending" },
    { id: "deals", label: "Top Deals" },
    { id: "new", label: "New Releases" },
    { id: "free", label: "Free to Play" },
  ];

  let category = $state<StoreCategory>("trending");
  let query = $state("");
  let games = $state<StoreGame[]>([]);
  let heroA = $state("");
  let heroB = $state("");
  let activeHeroSlot = $state<0 | 1>(0);
  let wishlist = $state<string[]>([]);
  let focusedGameId = $state("");
  let selectedGame = $state<StoreGame | null>(null);
  let details = $state<StoreGameDetails | null>(null);
  let loading = $state(true);
  let detailLoading = $state(false);
  let wishlistBusy = $state(false);
  let errorMessage = $state("");
  let detailError = $state("");
  let searchInputEl = $state<HTMLInputElement | null>(null);
  let debounceTimer: ReturnType<typeof setTimeout> | undefined;
  let requestSequence = 0;
  let detailSequence = 0;

  const focusedGame = $derived(
    games.find((game) => game.id === focusedGameId) ?? games[0] ?? null
  );
  const saved = $derived(Boolean(details?.steamAppId && wishlist.includes(details.steamAppId)));

  $effect(() => {
    const game = focusedGame;
    if (!game?.heroUrl) return;
    let current = true;
    const sources = [...new Set([game.heroUrl, game.headerUrl].filter((url): url is string => Boolean(url)))];
    const load = async () => {
      for (let index = 0; index < sources.length; index += 1) {
        const source = sources[index];
        const image = new Image();
        image.src = source;
        try {
          await image.decode();
          if (!current) return;
          const previous = untrack(() => activeHeroSlot);
          if (previous === 0) {
            heroB = source;
            activeHeroSlot = 1;
          } else {
            heroA = source;
            activeHeroSlot = 0;
          }
          return;
        } catch {
          if (index === sources.length - 1) return;
        }
      }
    };
    void load();
    return () => { current = false; };
  });

  async function loadGames(search = query) {
    const sequence = ++requestSequence;
    loading = true;
    errorMessage = "";
    try {
      const result = await storeService.browse(category, search);
      if (sequence !== requestSequence) return;
      games = result;
      focusedGameId = result[0]?.id ?? "";
      const artworkUrls = result.flatMap((game) => [game.coverUrl, game.heroUrl])
        .filter((url): url is string => Boolean(url));
      void storeService.resolveImages(artworkUrls).then((cached) => {
        if (sequence !== requestSequence || Object.keys(cached).length === 0) return;
        games = games.map((game) => ({
          ...game,
          coverUrl: game.coverUrl ? cached[game.coverUrl] ?? game.coverUrl : undefined,
          heroUrl: game.heroUrl ? cached[game.heroUrl] ?? game.heroUrl : undefined,
        }));
      }).catch((error) => {
        console.warn("Could not resolve cached store artwork:", error);
      });
    } catch (error) {
      if (sequence !== requestSequence) return;
      games = [];
      errorMessage = error instanceof Error ? error.message : "The game catalog could not be loaded.";
    } finally {
      if (sequence === requestSequence) loading = false;
    }
  }

  function scheduleSearch(value: string) {
    query = value;
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      void loadGames(value.trim());
    }, 350);
  }

  function selectCategory(next: StoreCategory) {
    if (category === next && !query) return;
    category = next;
    query = "";
    if (searchInputEl) searchInputEl.value = "";
    clearTimeout(debounceTimer);
    void loadGames("");
  }

  function imageFallback(event: Event, fallback?: string) {
    const image = event.currentTarget as HTMLImageElement;
    if (fallback && image.src !== fallback) image.src = fallback;
    else image.style.visibility = "hidden";
  }

  function cacheImage(event: Event) {
    const image = event.currentTarget as HTMLImageElement;
    const source = image.currentSrc;
    if (!source.includes(".steamstatic.com/") || image.dataset.cachePending === "true") return;
    image.dataset.cachePending = "true";
    void storeService.cacheImage(source).then((cachedUrl) => {
      if (!image.isConnected) return;
      if (image.currentSrc === source || image.src === source) image.src = cachedUrl;
    }).catch(() => {
      image.dataset.cachePending = "false";
    });
  }

  async function openDetails(game: StoreGame) {
    playSelect();
    selectedGame = game;
    details = null;
    detailError = "";
    detailLoading = true;
    const sequence = ++detailSequence;
    try {
      const result = await storeService.details(game);
      if (sequence === detailSequence) details = result;
    } catch (error) {
      if (sequence === detailSequence) {
        detailError = error instanceof Error ? error.message : "Game details could not be loaded.";
      }
    } finally {
      if (sequence === detailSequence) detailLoading = false;
    }
  }

  function closeDetails() {
    detailSequence++;
    selectedGame = null;
    details = null;
    detailLoading = false;
    detailError = "";
  }

  async function toggleWishlist() {
    if (!details?.steamAppId || wishlistBusy) return;
    wishlistBusy = true;
    detailError = "";
    try {
      wishlist = await storeService.toggleWishlist(details.steamAppId);
      playSelect();
    } catch (error) {
      detailError = error instanceof Error ? error.message : "The wishlist could not be saved.";
    } finally {
      wishlistBusy = false;
    }
  }

  async function openStore(url?: string) {
    if (!url) return;
    try {
      await storeService.openStore(url);
    } catch (error) {
      detailError = error instanceof Error ? error.message : "The store link could not be opened.";
    }
  }

  function searchKeys(event: KeyboardEvent) {
    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      event.stopPropagation();
      searchInputEl?.blur();
      focusManager.move(event.key === "ArrowDown" ? "down" : "up");
    }
  }

  onMount(() => {
    focusManager.defineZoneLinks("ps-store", "discover-toolbar", { down: "discover-games" });
    focusManager.defineZoneLinks("ps-store", "discover-games", { up: "discover-toolbar" });
    const back = (event: Event) => {
      if (selectedGame) {
        event.preventDefault();
        closeDetails();
      } else if (document.activeElement === searchInputEl) {
        event.preventDefault();
        searchInputEl?.blur();
      }
    };
    window.addEventListener("consoleplus:back", back);
    void loadGames("");
    void storeService.wishlist().then((items) => { wishlist = items; }).catch(() => {
      wishlist = [];
    });
    return () => {
      clearTimeout(debounceTimer);
      requestSequence++;
      detailSequence++;
      window.removeEventListener("consoleplus:back", back);
    };
  });
</script>

<div class="discover" role="dialog" aria-modal="true" aria-label="Game Store Discover" tabindex="-1">
  {#if heroA}
    <img class="hero-background" class:is-active={activeHeroSlot === 0} src={heroA} alt="" onload={cacheImage} />
  {/if}
  {#if heroB}
    <img class="hero-background" class:is-active={activeHeroSlot === 1} src={heroB} alt="" onload={cacheImage} />
  {/if}
  <div class="hero-scrim"></div>
  <header class="topbar">
    <div class="brand"><span class="brand-mark">◈</span><div><h1>Discover</h1><p>PC games, offers and more</p></div></div>
    <div class="search-wrap">
      <span aria-hidden="true">⌕</span>
      <input
        bind:this={searchInputEl}
        value={query}
        placeholder="Search games"
        aria-label="Search games"
        oninput={(event) => scheduleSearch(event.currentTarget.value)}
        onkeydown={searchKeys}
        use:focusable={{
          id: "discover-search",
          scope: "ps-store",
          zone: "discover-toolbar",
          row: 0,
          col: 0,
          onSelect: () => searchInputEl?.focus(),
        }}
      />
    </div>
    <time>{deck.clockText}</time>
  </header>

  {#if !selectedGame}
    <div class="browse-content" data-focus-scroll>
      <nav class="filters" aria-label="Game categories">
        {#each categories as item, index (item.id)}
          <button
            class="filter-pill ps-focus"
            class:active={category === item.id && !query}
            style="--focus-radius: 999px"
            use:focusable={{
              id: `discover-filter-${item.id}`,
              scope: "ps-store",
              zone: "discover-toolbar",
              row: 1,
              col: index,
              onFocus: () => searchInputEl?.blur(),
              onSelect: () => selectCategory(item.id),
            }}
          >{item.label}</button>
        {/each}
      </nav>

      <div class="section-heading">
        <div>
          <p>{query ? "Search results" : "CONSOLE+ STORE"}</p>
          <h2>{query ? `Results for “${query}”` : categories.find((item) => item.id === category)?.label}</h2>
        </div>
        {#if !loading && games.length}<span>{games.length} games</span>{/if}
      </div>

      {#if loading && games.length === 0}
        <div class="game-grid skeleton-grid" aria-label="Loading games">
          {#each Array.from({ length: 10 }) as _, index}
            <div class="game-skeleton" style={`--delay: ${index * 45}ms`}>
              <span></span><i></i><b></b>
            </div>
          {/each}
        </div>
      {:else if errorMessage}
        <div class="state-card">
          <strong>Store unavailable</strong>
          <span>{errorMessage}</span>
          <button class="filter-pill ps-focus" use:focusable={{
            id: "discover-retry", scope: "ps-store", zone: "discover-games", row: 0, col: 0,
            upZone: "discover-toolbar", onSelect: () => void loadGames(),
          }}>Try again</button>
        </div>
      {:else if games.length === 0}
        <div class="state-card empty-state">
          <strong>{query ? "No games found" : "Nothing to show here yet"}</strong>
          <span>{query ? "Try another title or spelling." : "Check back soon, or browse another category."}</span>
        </div>
      {:else}
        <div class="game-grid">
          {#each games as game, index (game.id)}
            <button
              class="game-card ps-focus"
              style="--focus-radius: 12px"
              aria-label={`${game.title}${game.priceLabel ? `, ${game.priceLabel}` : ""}`}
              use:focusable={{
                id: `discover-game-${game.id}`,
                scope: "ps-store",
                zone: "discover-games",
                row: Math.floor(index / 5),
                col: index % 5,
                upZone: "discover-toolbar",
                onFocus: () => { focusedGameId = game.id; searchInputEl?.blur(); },
                onSelect: () => void openDetails(game),
              }}
            >
              <span class="cover">
                {#if game.coverUrl}
                  <img src={game.coverUrl} alt="" loading={index < 10 ? "eager" : "lazy"} onload={cacheImage} onerror={(event) => imageFallback(event, game.headerUrl)} />
                {:else}
                  <span class="cover-placeholder">CONSOLE+</span>
                {/if}
                {#if game.discountPercent && game.discountPercent > 0}
                  <span class="discount">-{Math.round(game.discountPercent)}%</span>
                {/if}
              </span>
              <span class="card-title">{game.title}</span>
              <span class="card-price">
                <strong>{game.priceLabel ?? "View details"}</strong>
                {#if game.normalPriceLabel}<del>{game.normalPriceLabel}</del>{/if}
              </span>
            </button>
          {/each}
        </div>
      {/if}
      {#if loading && games.length > 0}<div class="refresh-indicator">Updating catalog…</div>{/if}
    </div>
  {:else}
    <div class="detail-page" data-focus-scroll>
      {#if details?.heroUrl}
        <img class="detail-background" src={details.heroUrl} alt="" onload={cacheImage} onerror={(event) => imageFallback(event, details?.headerUrl)} />
      {/if}
      <div class="detail-scrim"></div>
      <button class="back-button ps-focus" style="--focus-radius: 999px" use:focusable={{
        id: "discover-detail-back", scope: "ps-store", zone: "discover-detail-actions", row: 0, col: 0,
        onSelect: closeDetails,
      }}>‹ Discover</button>
      {#if detailLoading}
        <div class="detail-loading" aria-label="Loading game details">
          <span></span><i></i><b></b><small></small>
        </div>
      {:else if details}
        <div class="detail-layout">
          <div class="detail-primary">
            {#if details.logoUrl}
              <img class="game-logo" src={details.logoUrl} alt="" onload={cacheImage} onerror={(event) => imageFallback(event)} />
            {:else}
              <h2 class="detail-title">{details.title}</h2>
            {/if}
            <p class="detail-meta">
              {details.releaseDate}
              {#if details.developers.length} · {details.developers.join(", ")}{/if}
              {#if details.publishers.length} · {details.publishers.join(", ")}{/if}
            </p>
            {#if details.genres.length}<p class="genre-list">{details.genres.join("  ·  ")}</p>{/if}
            <p class="description">{details.description}</p>

            <div class="detail-actions" data-focus-scroll>
              {#if details.steamAppId}
                <button class="primary-button ps-focus" style="--focus-radius: 999px" use:focusable={{
                  id: "discover-buy-steam", scope: "ps-store", zone: "discover-detail-actions", row: 1, col: 0,
                  downZone: details.offers.length ? "discover-offers" : details.screenshots.length ? "discover-media" : "discover-requirements",
                  onSelect: () => void openStore(details?.storeUrl),
                }}>Buy on Steam · {details.steamPrice ?? "View price"}</button>
                <button class="secondary-button ps-focus" style="--focus-radius: 999px" use:focusable={{
                  id: "discover-wishlist", scope: "ps-store", zone: "discover-detail-actions", row: 1, col: 1,
                  downZone: details.offers.length ? "discover-offers" : details.screenshots.length ? "discover-media" : "discover-requirements",
                  disabled: wishlistBusy,
                  onSelect: () => void toggleWishlist(),
                }}>{saved ? "✓ In Wishlist" : "＋ Wishlist"}</button>
              {/if}
            </div>

            {#if detailError}<p class="inline-error" role="status">{detailError}</p>{/if}

            <section class="price-section">
              <div class="detail-section-title"><h3>Price comparison</h3><span>CheapShark prices in USD</span></div>
              {#if details.offers.length}
                <div class="offer-list">
                  {#each details.offers as offer, index (offer.store + offer.price)}
                    <button class="offer-row ps-focus" style="--focus-radius: 10px" use:focusable={{
                      id: `discover-offer-${index}`, scope: "ps-store", zone: "discover-offers",
                      row: index, col: 0, upZone: "discover-detail-actions",
                      downZone: details.screenshots.length ? "discover-media" : "discover-requirements",
                      onSelect: () => void openStore(offer.url),
                    }}>
                      <span class="offer-store">{#if offer.icon}<img src={offer.icon} alt="" />{/if}{offer.store}</span>
                      <span class="offer-price"><strong>{offer.price}</strong>{#if offer.retailPrice}<del>{offer.retailPrice}</del>{/if}</span>
                      {#if offer.savings && offer.savings > 0}<span class="offer-savings">-{Math.round(offer.savings)}%</span>{/if}
                      <span class="offer-cta">Buy on {offer.store} ↗</span>
                    </button>
                  {/each}
                </div>
              {:else}
                <div class="price-note">
                  <span>Steam price</span><strong>{details.steamPrice ?? "Not available"}</strong><small>Regional price · INR</small>
                </div>
                <p class="muted-note">{details.historicalLow ? `CheapShark historical low: ${details.historicalLow}` : "Cross-store prices are not available for this title right now."}</p>
              {/if}
              {#if details.historicalLow && details.offers.length}<p class="muted-note">CheapShark historical low: {details.historicalLow}</p>{/if}
            </section>

            {#if details.screenshots.length}
              <section class="screenshots-section">
                <h3>Screenshots</h3>
                <div class="screenshots" data-focus-scroll>
                  {#each details.screenshots as screenshot, index (screenshot)}
                    <button class="screenshot ps-focus" style="--focus-radius: 8px" use:focusable={{
                      id: `discover-screenshot-${index}`, scope: "ps-store", zone: "discover-media",
                      row: 0, col: index, upZone: details.offers.length ? "discover-offers" : "discover-detail-actions",
                      downZone: "discover-requirements",
                    }}>
                      <img src={screenshot} alt={`${details.title} screenshot ${index + 1}`} loading="lazy" onload={cacheImage} />
                    </button>
                  {/each}
                </div>
              </section>
            {/if}

            {#if details.minimumRequirements || details.recommendedRequirements}
              <section class="requirements">
                <h3>PC system requirements</h3>
                <div class="requirements-grid">
                  {#if details.minimumRequirements}
                    <button class="requirement-card ps-focus" style="--focus-radius: 10px" use:focusable={{
                      id: "discover-requirements-min", scope: "ps-store", zone: "discover-requirements", row: 0, col: 0,
                      upZone: details.screenshots.length ? "discover-media" : details.offers.length ? "discover-offers" : "discover-detail-actions",
                    }}><strong>Minimum</strong><p>{details.minimumRequirements}</p></button>
                  {/if}
                  {#if details.recommendedRequirements}
                    <button class="requirement-card ps-focus" style="--focus-radius: 10px" use:focusable={{
                      id: "discover-requirements-rec", scope: "ps-store", zone: "discover-requirements", row: 0, col: 1,
                      upZone: details.screenshots.length ? "discover-media" : details.offers.length ? "discover-offers" : "discover-detail-actions",
                    }}><strong>Recommended</strong><p>{details.recommendedRequirements}</p></button>
                  {/if}
                </div>
              </section>
            {/if}
          </div>
        </div>
      {:else}
        <div class="detail-error">
          <h2>Details unavailable</h2>
          <p>{detailError || "This game’s information could not be loaded."}</p>
          <button class="primary-button ps-focus" style="--focus-radius: 999px" use:focusable={{
            id: "discover-detail-retry", scope: "ps-store", zone: "discover-detail-actions", row: 1, col: 0,
            onSelect: () => selectedGame && void openDetails(selectedGame),
          }}>Try again</button>
        </div>
      {/if}
    </div>
  {/if}
  <div class="bottom-hint">Esc / <ButtonGlyph button="circle" size={18} /> Back <span>·</span> Enter / <ButtonGlyph button="cross" size={18} /> Select</div>
</div>

<style>
  .discover { position: absolute; inset: 0; z-index: 64; overflow: hidden; color: #f5f6fb; background: #070a13; }
  .hero-background, .hero-scrim { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .hero-background { object-fit: cover; opacity: 0; filter: saturate(.82); transition: opacity 650ms cubic-bezier(.2,.8,.2,1); }
  .hero-background.is-active { opacity: .46; }
  .hero-scrim { background: linear-gradient(180deg, #080a13df 0%, #080a136b 37%, #080a13d9 71%, #080a13 100%), linear-gradient(90deg, #080a13d9 0%, #080a1366 52%, #080a1380 100%); }
  .topbar { position: relative; z-index: 1; height: 112px; display: flex; align-items: center; gap: 48px; padding: 0 var(--safe-x); }
  .brand { display: flex; align-items: center; gap: 16px; min-width: 290px; }
  .brand-mark { width: 50px; height: 50px; display: grid; place-items: center; border-radius: 15px; color: var(--fg); font-size: calc(30px * var(--text-scale, 1)); background: linear-gradient(145deg, #1689f8, #06428e); box-shadow: 0 8px 26px #0070d155; }
  .brand h1 { font-size: calc(32px * var(--text-scale, 1)); font-weight: 500; letter-spacing: -.025em; }
  .brand p { margin-top: 3px; font-size: calc(13px * var(--text-scale, 1)); color: #b7bfce; }
  .topbar time { margin-left: auto; font-size: calc(23px * var(--text-scale, 1)); color: #d7dbe4; }
  .search-wrap { width: min(520px, 42vw); height: 48px; display: flex; align-items: center; gap: 12px; padding: 0 16px; border: 1px solid rgb(var(--fg-rgb) / 0.1412); border-radius: var(--radius-pill); background: #080b14a6; transition: border-color 180ms ease, background 180ms ease; }
  .search-wrap:focus-within { border-color: #8fc9ff; background: #0c1421; }
  .search-wrap > span { font-size: calc(27px * var(--text-scale, 1)); color: #c5d0df; line-height: 1; }
  .search-wrap input { width: 100%; border: 0; outline: 0; background: transparent; color: var(--fg); font: inherit; font-size: calc(15px * var(--text-scale, 1)); }
  .search-wrap input::placeholder { color: #9da8b9; }
  .browse-content { position: absolute; inset: 112px 0 0; overflow-y: auto; padding: 16px var(--safe-x) 74px; }
  .filters { display: flex; flex-wrap: wrap; gap: 11px; }
  .filter-pill { padding: 11px 20px; border: 1px solid rgb(var(--fg-rgb) / 0.1490); border-radius: var(--radius-pill); background: #101725b8; color: #d3d9e3; font-size: calc(14px * var(--text-scale, 1)); cursor: pointer; transition: background 180ms ease, border-color 180ms ease, color 180ms ease; }
  .filter-pill.active { border-color: #8ecaff; background: #1466b8c9; color: var(--fg); }
  .section-heading { display: flex; align-items: end; justify-content: space-between; margin: 30px 0 17px; }
  .section-heading p { color: #8fbbea; font-size: calc(11px * var(--text-scale, 1)); font-weight: 600; letter-spacing: .16em; }
  .section-heading h2 { margin-top: 6px; font-size: calc(31px * var(--text-scale, 1)); font-weight: 400; letter-spacing: -.02em; }
  .section-heading > span { padding-bottom: 5px; color: #c2c9d5; font-size: calc(13px * var(--text-scale, 1)); }
  .game-grid { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 23px 18px; padding-bottom: 28px; }
  .game-card { min-width: 0; display: flex; flex-direction: column; gap: 7px; color: #f3f5fa; text-align: left; cursor: pointer; transition: transform 230ms cubic-bezier(.2,.8,.2,1), opacity 180ms ease; }
  .game-card:hover, :global(.game-card[data-focused="true"]) { transform: translateY(-4px) scale(1.015); }
  .cover { position: relative; aspect-ratio: 0.72; overflow: hidden; border: 1px solid rgb(var(--fg-rgb) / 0.1255); border-radius: 9px; background: linear-gradient(145deg, #1d3148, #111522); box-shadow: 0 12px 30px #0005; }
  .cover img { width: 100%; height: 100%; display: block; object-fit: cover; transition: transform 400ms ease; }
  .game-card:hover .cover img, :global(.game-card[data-focused="true"]) .cover img { transform: scale(1.04); }
  .cover-placeholder { width: 100%; height: 100%; display: grid; place-items: center; color: #8ca9c8; font-size: calc(13px * var(--text-scale, 1)); letter-spacing: .18em; }
  .discount { position: absolute; top: 9px; left: 9px; padding: 6px 8px; border-radius: 5px; background: #0b946d; color: #f0fff9; font-size: calc(12px * var(--text-scale, 1)); font-weight: 700; box-shadow: 0 3px 12px #0006; }
  .card-title { display: block; overflow: hidden; font-size: calc(14px * var(--text-scale, 1)); font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
  .card-price { min-height: 17px; display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .card-price strong { font-size: calc(12px * var(--text-scale, 1)); font-weight: 600; color: #e4f2ff; }
  .card-price del { color: #a3aab6; font-size: calc(11px * var(--text-scale, 1)); }
  .game-skeleton { display: flex; flex-direction: column; gap: 9px; }
  .game-skeleton span { aspect-ratio: .72; border-radius: 9px; background: linear-gradient(100deg, rgb(var(--fg-rgb) / 0.0314) 20%, rgb(var(--fg-rgb) / 0.0824) 40%, rgb(var(--fg-rgb) / 0.0314) 60%); background-size: 220% 100%; animation: shimmer 1.4s var(--delay) ease-in-out infinite; }
  .game-skeleton i, .game-skeleton b { display: block; width: 72%; height: 13px; border-radius: 5px; background: rgb(var(--fg-rgb) / 0.0627); }
  .game-skeleton b { width: 45%; height: 11px; }
  .state-card { min-height: 300px; display: flex; flex-direction: column; align-items: flex-start; justify-content: center; gap: 13px; color: #d2d7e1; }
  .state-card strong { color: var(--fg); font-size: calc(24px * var(--text-scale, 1)); font-weight: 400; }
  .state-card span { font-size: calc(14px * var(--text-scale, 1)); color: #aeb8c7; }
  .state-card .filter-pill { margin-top: 8px; }
  .empty-state { align-items: center; text-align: center; }
  .refresh-indicator { position: fixed; right: var(--safe-x); bottom: 86px; color: #c9d4e4; font-size: calc(12px * var(--text-scale, 1)); }
  .bottom-hint { position: absolute; z-index: 3; right: var(--safe-x); bottom: 21px; padding: 9px 14px; border: 1px solid rgb(var(--fg-rgb) / 0.0863); border-radius: var(--radius-pill); background: #080a12b8; color: #b4bdcb; font-size: calc(11px * var(--text-scale, 1)); pointer-events: none; }
  .bottom-hint span { padding: 0 5px; color: #778499; }

  .detail-page { position: absolute; inset: 0; overflow-y: auto; isolation: isolate; background: #080a12; }
  .detail-background, .detail-scrim { position: fixed; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .detail-background { z-index: -2; object-fit: cover; object-position: center 24%; opacity: .54; }
  .detail-scrim { z-index: -1; background: linear-gradient(90deg, #080a13f2 0%, #080a13d9 48%, #080a1366 100%), linear-gradient(180deg, #080a138c 0%, #080a13a8 42%, #080a13 100%); }
  .back-button { position: sticky; z-index: 2; top: 22px; margin: 20px 0 0 var(--safe-x); padding: 10px 16px; border: 1px solid rgb(var(--fg-rgb) / 0.1569); border-radius: var(--radius-pill); background: #090c15bd; color: #f5f6fb; font-size: calc(13px * var(--text-scale, 1)); cursor: pointer; }
  .detail-layout { position: relative; z-index: 1; max-width: 1500px; margin: 14px auto 80px; padding: 0 6vw; }
  .detail-primary { width: min(820px, 66vw); }
  .game-logo { display: block; width: min(380px, 42vw); max-height: 170px; object-fit: contain; object-position: left bottom; margin: 26px 0 21px; filter: drop-shadow(0 6px 24px #000a); }
  .detail-title { margin: 34px 0 18px; font-size: 54px; font-weight: 400; letter-spacing: -.04em; }
  .detail-meta, .genre-list { color: #d0d5df; font-size: calc(13px * var(--text-scale, 1)); line-height: 1.65; }
  .genre-list { margin-top: 5px; color: #9fbce0; }
  .description { max-width: 700px; margin: 18px 0 20px; color: #e2e5eb; font-size: calc(15px * var(--text-scale, 1)); line-height: 1.6; }
  .detail-actions { display: flex; gap: 10px; margin: 22px 0 32px; }
  .primary-button, .secondary-button { min-height: 42px; padding: 0 18px; border: 1px solid rgb(var(--fg-rgb) / 0.1255); border-radius: var(--radius-pill); color: var(--fg); font-size: calc(13px * var(--text-scale, 1)); font-weight: 600; cursor: pointer; }
  .primary-button { background: linear-gradient(135deg, #1380e5, #0755a8); box-shadow: 0 5px 20px #0068c744; }
  .secondary-button { background: rgb(var(--fg-rgb) / 0.0824); }
  .inline-error { margin: -20px 0 22px; color: #ffb0ac; font-size: calc(12px * var(--text-scale, 1)); }
  .price-section, .screenshots-section, .requirements { margin: 26px 0; }
  .detail-section-title { display: flex; align-items: baseline; gap: 12px; margin-bottom: 12px; }
  .detail-section-title h3, .screenshots-section h3, .requirements h3 { font-size: calc(19px * var(--text-scale, 1)); font-weight: 500; }
  .detail-section-title span { color: #9da9b9; font-size: calc(11px * var(--text-scale, 1)); }
  .offer-list { display: flex; flex-direction: column; gap: 7px; }
  .offer-row { width: 100%; min-height: 57px; display: grid; grid-template-columns: 1fr auto 70px 155px; align-items: center; gap: 13px; padding: 9px 14px; border: 1px solid rgb(var(--fg-rgb) / 0.0863); border-radius: 10px; background: #10151fc9; text-align: left; cursor: pointer; }
  .offer-store { display: flex; align-items: center; gap: 9px; font-size: calc(13px * var(--text-scale, 1)); font-weight: 500; }
  .offer-store img { width: 20px; height: 20px; border-radius: 4px; object-fit: cover; }
  .offer-price { display: flex; align-items: center; gap: 9px; }
  .offer-price strong { font-size: calc(13px * var(--text-scale, 1)); }
  .offer-price del { color: #9ba5b3; font-size: calc(11px * var(--text-scale, 1)); }
  .offer-savings { color: #70e4bd; font-size: calc(12px * var(--text-scale, 1)); font-weight: 700; }
  .offer-cta { color: #a6d2ff; font-size: calc(11px * var(--text-scale, 1)); text-align: right; }
  .price-note { display: flex; align-items: center; gap: 14px; padding: 14px; border: 1px solid rgb(var(--fg-rgb) / 0.0863); border-radius: 10px; background: #10151fc9; font-size: calc(13px * var(--text-scale, 1)); }
  .price-note strong { margin-left: auto; font-size: calc(15px * var(--text-scale, 1)); }
  .price-note small, .muted-note { color: #a7b0be; font-size: calc(11px * var(--text-scale, 1)); }
  .muted-note { margin-top: 9px; }
  .screenshots { display: flex; gap: 11px; overflow-x: auto; padding: 13px 3px 18px; }
  .screenshot { width: 310px; aspect-ratio: 16/9; flex: 0 0 auto; overflow: hidden; border: 1px solid rgb(var(--fg-rgb) / 0.1333); border-radius: 8px; background: #10151f; cursor: pointer; }
  .screenshot img { width: 100%; height: 100%; display: block; object-fit: cover; }
  .requirements-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 13px; margin-top: 12px; }
  .requirement-card { padding: 15px; border: 1px solid rgb(var(--fg-rgb) / 0.0824); border-radius: 10px; background: #10151fc9; color: inherit; text-align: left; cursor: pointer; }
  .requirement-card strong { font-size: calc(12px * var(--text-scale, 1)); }
  .requirement-card p { margin-top: 9px; color: #c2c9d4; font-size: calc(11px * var(--text-scale, 1)); line-height: 1.6; }
  .detail-loading { display: flex; flex-direction: column; gap: 15px; width: min(660px, 72vw); margin: 70px 8vw; }
  .detail-loading span, .detail-loading i, .detail-loading b, .detail-loading small { display: block; height: 20px; border-radius: 6px; background: linear-gradient(100deg, rgb(var(--fg-rgb) / 0.0392) 20%, rgb(var(--fg-rgb) / 0.1255) 40%, rgb(var(--fg-rgb) / 0.0392) 60%); background-size: 220% 100%; animation: shimmer 1.4s ease-in-out infinite; }
  .detail-loading span { width: 46%; height: 74px; }
  .detail-loading i { width: 75%; }
  .detail-loading b { width: 90%; height: 90px; }
  .detail-loading small { width: 32%; height: 44px; margin-top: 20px; }
  .detail-error { position: relative; z-index: 1; max-width: 700px; margin: 100px 8vw; }
  .detail-error h2 { font-size: calc(32px * var(--text-scale, 1)); font-weight: 400; }
  .detail-error p { margin: 12px 0 22px; color: #bcc4d0; font-size: calc(14px * var(--text-scale, 1)); }
  @keyframes shimmer { to { background-position: -220% 0; } }
  @media (max-width: 1050px) {
    .game-grid { grid-template-columns: repeat(4, minmax(0, 1fr)); }
    .topbar { gap: 22px; }
    .brand { min-width: 230px; }
    .detail-primary { width: 84vw; }
  }
  @media (max-width: 700px) {
    .topbar { height: 140px; flex-wrap: wrap; gap: 8px 15px; align-content: center; }
    .brand { min-width: 0; flex: 1; }
    .brand-mark { width: 40px; height: 40px; }
    .brand h1 { font-size: calc(25px * var(--text-scale, 1)); }
    .brand p, .topbar time { display: none; }
    .search-wrap { order: 2; width: 100%; }
    .browse-content { inset-block-start: 140px; }
    .game-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px 12px; }
    .section-heading h2 { font-size: calc(24px * var(--text-scale, 1)); }
    .detail-layout { padding: 0 22px; }
    .detail-primary { width: 100%; }
    .detail-title { font-size: 37px; }
    .offer-row { grid-template-columns: 1fr auto; }
    .offer-cta { display: none; }
    .requirements-grid { grid-template-columns: 1fr; }
  }
</style>
