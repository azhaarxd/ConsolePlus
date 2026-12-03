import {
  get_store_deals,
  get_store_featured,
  get_store_game_details,
  get_store_price_comparison,
  get_store_vendor_list,
  get_store_wishlist,
  cache_store_image,
  resolve_cached_store_images,
  open_store_url,
  search_store_games,
  toggle_store_wishlist,
  IS_MOCK,
} from "./api";

export type StoreCategory = "trending" | "deals" | "new" | "free";

export type StoreGame = {
  id: string;
  title: string;
  steamAppId?: string;
  cheapsharkGameId?: string;
  coverUrl?: string;
  heroUrl?: string;
  logoUrl?: string;
  headerUrl?: string;
  priceLabel?: string;
  priceSource?: string;
  normalPriceLabel?: string;
  discountPercent?: number;
  storeUrl?: string;
};

export type StoreOffer = {
  store: string;
  price: string;
  retailPrice?: string;
  savings?: number;
  url?: string;
  icon?: string;
};

export type StoreGameDetails = StoreGame & {
  description: string;
  releaseDate: string;
  developers: string[];
  publishers: string[];
  genres: string[];
  metacriticScore?: number;
  userReviews?: number;
  steamPrice?: string;
  historicalLow?: string;
  offers: StoreOffer[];
  screenshots: string[];
  minimumRequirements?: string;
  recommendedRequirements?: string;
};

type JsonRecord = Record<string, unknown>;

const STEAM_CDN = "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps";

function record(value: unknown): JsonRecord {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? value as JsonRecord
    : {};
}

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

function text(value: unknown): string | undefined {
  return typeof value === "string" && value.trim() ? value.trim() : undefined;
}

function numeric(value: unknown): number | undefined {
  const parsed = typeof value === "number" ? value : Number(value);
  return Number.isFinite(parsed) ? parsed : undefined;
}

function ids(value: unknown): string[] {
  return list(value).map(text).filter((value): value is string => Boolean(value));
}

function imageUrls(appId?: string) {
  if (!appId || !/^\d+$/.test(appId)) return {};
  const base = `${STEAM_CDN}/${appId}`;
  return {
    coverUrl: `${base}/library_600x900_2x.jpg`,
    heroUrl: `${base}/library_hero.jpg`,
    logoUrl: `${base}/logo.png`,
    headerUrl: `${base}/header.jpg`,
  };
}

function steamPriceLabel(price: unknown): string | undefined {
  const value = record(price);
  const formatted = text(value.final_formatted);
  if (formatted) return formatted;
  const cents = numeric(value.final);
  return cents === undefined ? undefined : `₹${(cents / 100).toLocaleString("en-IN", { maximumFractionDigits: 2 })}`;
}

function featuredGame(value: unknown): StoreGame | undefined {
  const item = record(value);
  const appId = String(item.id ?? "");
  const title = text(item.name);
  if (!title || !/^\d+$/.test(appId)) return undefined;
  const price = item.final_price;
  const initial = item.original_price;
  return {
    id: `steam-${appId}`,
    title,
    steamAppId: appId,
    ...imageUrls(appId),
    priceLabel: steamPriceLabel({ final: price }),
    priceSource: "Steam · INR",
    normalPriceLabel: numeric(initial) && numeric(initial)! > numeric(price ?? 0)!
      ? steamPriceLabel({ final: initial })
      : undefined,
    discountPercent: numeric(item.discount_percent),
    storeUrl: `https://store.steampowered.com/app/${appId}/`,
  };
}

function searchGame(value: unknown): StoreGame | undefined {
  const item = record(value);
  const appId = String(item.id ?? "");
  const title = text(item.name);
  if (!title || !/^\d+$/.test(appId)) return undefined;
  return {
    id: `steam-${appId}`,
    title,
    steamAppId: appId,
    ...imageUrls(appId),
    priceLabel: steamPriceLabel(item.price),
    priceSource: "Steam · INR",
    discountPercent: numeric(record(item.price).discount_percent),
    storeUrl: `https://store.steampowered.com/app/${appId}/`,
  };
}

function dealGame(value: unknown): StoreGame | undefined {
  const item = record(value);
  const title = text(item.title);
  const gameId = text(item.gameID);
  if (!title || !gameId) return undefined;
  const steamAppId = text(item.steamAppID);
  const sale = numeric(item.salePrice);
  const normal = numeric(item.normalPrice);
  const percent = numeric(item.savings);
  const dealId = text(item.dealID);
  return {
    id: `deal-${gameId}-${dealId ?? "offer"}`,
    title,
    steamAppId,
    cheapsharkGameId: gameId,
    ...imageUrls(steamAppId),
    priceLabel: sale === undefined ? undefined : `$${sale.toFixed(2)} USD`,
    priceSource: "CheapShark · USD",
    normalPriceLabel: normal === undefined ? undefined : `$${normal.toFixed(2)} USD`,
    discountPercent: percent === undefined ? undefined : Math.round(percent),
    storeUrl: dealId ? `https://www.cheapshark.com/redirect?dealID=${encodeURIComponent(dealId)}` : undefined,
  };
}

function steamItems(raw: unknown, key: string): StoreGame[] {
  const root = record(raw);
  const categories = Object.keys(record(root.featured_categories)).length
    ? record(root.featured_categories)
    : root;
  return list(record(categories[key]).items)
    .map(featuredGame)
    .filter((game): game is StoreGame => Boolean(game));
}

function cleanHtml(value: unknown): string | undefined {
  const source = text(value);
  if (!source) return undefined;
  return source
    .replace(/<[^>]*>/g, " ")
    .replace(/&nbsp;/gi, " ")
    .replace(/&amp;/gi, "&")
    .replace(/&#39;|&rsquo;/gi, "'")
    .replace(/&quot;/gi, '"')
    .replace(/\s+/g, " ")
    .trim();
}

const mockGames: StoreGame[] = [
  { id: "steam-1245620", title: "ELDEN RING", steamAppId: "1245620", ...imageUrls("1245620"), priceLabel: "₹3,599", priceSource: "Steam · INR", discountPercent: 0, storeUrl: "https://store.steampowered.com/app/1245620/" },
  { id: "steam-1091500", title: "Cyberpunk 2077", steamAppId: "1091500", ...imageUrls("1091500"), priceLabel: "₹2,999", priceSource: "Steam · INR", discountPercent: 0, storeUrl: "https://store.steampowered.com/app/1091500/" },
  { id: "steam-1086940", title: "Baldur's Gate 3", steamAppId: "1086940", ...imageUrls("1086940"), priceLabel: "₹2,999", priceSource: "Steam · INR", discountPercent: 0, storeUrl: "https://store.steampowered.com/app/1086940/" },
  { id: "steam-570", title: "Dota 2", steamAppId: "570", ...imageUrls("570"), priceLabel: "Free to Play", priceSource: "Steam · INR", discountPercent: 0, storeUrl: "https://store.steampowered.com/app/570/" },
  { id: "steam-730", title: "Counter-Strike 2", steamAppId: "730", ...imageUrls("730"), priceLabel: "Free to Play", priceSource: "Steam · INR", discountPercent: 0, storeUrl: "https://store.steampowered.com/app/730/" },
  { id: "deal-1-1", title: "Hades", steamAppId: "1145360", cheapsharkGameId: "1", ...imageUrls("1145360"), priceLabel: "$8.49 USD", priceSource: "CheapShark · USD", normalPriceLabel: "$24.99 USD", discountPercent: 66, storeUrl: "https://www.cheapshark.com/redirect?dealID=preview" },
  { id: "deal-2-2", title: "Hollow Knight", steamAppId: "367520", cheapsharkGameId: "2", ...imageUrls("367520"), priceLabel: "$7.49 USD", priceSource: "CheapShark · USD", normalPriceLabel: "$14.99 USD", discountPercent: 50, storeUrl: "https://www.cheapshark.com/redirect?dealID=preview" },
];

export const storeService = {
  async browse(category: StoreCategory, query = ""): Promise<StoreGame[]> {
    if (IS_MOCK) {
      const source = category === "deals"
        ? mockGames.filter((game) => game.priceSource?.includes("CheapShark"))
        : category === "free"
          ? mockGames.filter((game) => game.priceLabel === "Free to Play")
          : category === "new"
            ? [...mockGames].reverse()
            : mockGames;
      return source.filter((game) => game.title.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));
    }

    if (query.trim()) {
      const raw = await search_store_games(query.trim());
      return list(record(raw).items)
        .map(searchGame)
        .filter((game): game is StoreGame => Boolean(game));
    }

    if (category === "deals") {
      const raw = await get_store_deals();
      return list(raw).map(dealGame).filter((game): game is StoreGame => Boolean(game));
    }

    const raw = await get_store_featured();
    const section = category === "new" ? "new_releases" : category === "free" ? "freegames" : "top_sellers";
    let games = steamItems(raw, section);
    if (category === "free" && games.length === 0) {
      const freeSearch = await search_store_games("free to play");
      games = list(record(freeSearch).items)
        .filter((item) => numeric(record(record(item).price).final) === 0)
        .map(searchGame)
        .filter((game): game is StoreGame => Boolean(game))
        .map((game) => ({ ...game, priceLabel: "Free to Play" }));
    }
    return games;
  },

  async details(game: StoreGame): Promise<StoreGameDetails> {
    if (IS_MOCK) {
      return {
        ...game,
        description: `${game.title} is ready to explore. Browse the latest details and offers without leaving Console+.`,
        releaseDate: "Available now",
        developers: ["Featured Studio"],
        publishers: ["Featured Publisher"],
        genres: ["Action", "Adventure"],
        metacriticScore: 89,
        userReviews: 12450,
        steamPrice: game.priceSource?.includes("Steam") ? game.priceLabel : "₹1,499",
        historicalLow: "$8.49 USD",
        offers: [
          { store: "Steam", price: "$14.99 USD", retailPrice: "$29.99 USD", savings: 50, url: game.storeUrl },
          { store: "GOG", price: "$16.99 USD", retailPrice: "$29.99 USD", savings: 43, url: "https://www.gog.com/" },
        ],
        screenshots: [game.heroUrl, game.coverUrl].filter((url): url is string => Boolean(url)),
        minimumRequirements: "64-bit processor and operating system\n8 GB RAM\nDirectX 11 compatible graphics",
        recommendedRequirements: "64-bit processor and operating system\n16 GB RAM\nDedicated graphics card",
      };
    }

    if (!game.steamAppId) {
      return {
        ...game,
        description: "Steam details are not available for this deal.",
        releaseDate: "Not available",
        developers: [],
        publishers: [],
        genres: [],
        offers: [],
        screenshots: [],
      };
    }

    const raw = await get_store_game_details(game.steamAppId);
    const payload = record(record(raw)[game.steamAppId]);
    if (payload.success !== true) throw new Error("Steam does not have details for this game.");
    const data = record(payload.data);
    const priceOverview = record(data.price_overview);
    let cheapsharkGameId = game.cheapsharkGameId;
    if (!cheapsharkGameId) {
      try {
        const deals = await get_store_deals();
        const normalizedTitle = game.title.toLocaleLowerCase().replace(/[^a-z0-9]/g, "");
        const matchingDeal = list(deals).map(record).find((deal) =>
          deal.steamAppID === game.steamAppId
          || text(deal.title)?.toLocaleLowerCase().replace(/[^a-z0-9]/g, "") === normalizedTitle
        );
        cheapsharkGameId = text(matchingDeal?.gameID);
      } catch {
        // Steam details remain usable without cross-store price data.
      }
    }

    const [comparisonResult, storesResult] = cheapsharkGameId
      ? await Promise.allSettled([get_store_price_comparison(cheapsharkGameId), get_store_vendor_list()])
      : [];
    let offers: StoreOffer[] = [];
    let historicalLow: string | undefined;
    if (comparisonResult?.status === "fulfilled") {
      const rawComparison = comparisonResult.value;
      const comparison = Array.isArray(rawComparison) ? record(rawComparison[0]) : record(rawComparison);
      const storeInfo = new Map(
        list(storesResult?.status === "fulfilled" ? storesResult.value : [])
          .map(record)
          .map((store) => {
            const iconPath = text(record(store.images).icon);
            return [
              String(store.storeID ?? ""),
              {
                name: text(store.storeName) ?? "Store",
                icon: iconPath
                  ? new URL(iconPath, "https://www.cheapshark.com").toString()
                  : undefined,
              },
            ] as const;
          }),
      );
      offers = list(comparison.deals).map(record).map((deal) => {
        const dealId = text(deal.dealID);
        const storeId = String(deal.storeID ?? "");
        const sale = numeric(deal.price);
        const retail = numeric(deal.retailPrice);
        const info = storeInfo.get(storeId);
        return {
          store: info?.name ?? "PC Store",
          icon: info?.icon,
          price: sale === undefined ? "Price unavailable" : `$${sale.toFixed(2)} USD`,
          retailPrice: retail === undefined ? undefined : `$${retail.toFixed(2)} USD`,
          savings: numeric(deal.savings),
          url: dealId ? `https://www.cheapshark.com/redirect?dealID=${encodeURIComponent(dealId)}` : undefined,
        };
      });
      const low = numeric(record(comparison.cheapestPriceEver).price);
      historicalLow = low === undefined ? undefined : `$${low.toFixed(2)} USD`;
    }

    const requirements = record(data.pc_requirements);
    const metacritic = record(data.metacritic);
    const recommendations = record(data.recommendations);
    const screenshots = list(data.screenshots)
      .map((shot) => text(record(shot).path_full))
      .filter((url): url is string => Boolean(url));

    return {
      ...game,
      cheapsharkGameId,
      description: text(data.short_description) ?? cleanHtml(data.about_the_game) ?? "No description is available.",
      releaseDate: text(record(data.release_date).date) ?? "Not announced",
      developers: ids(data.developers),
      publishers: ids(data.publishers),
      genres: list(data.genres).map((genre) => text(record(genre).description)).filter((genre): genre is string => Boolean(genre)),
      metacriticScore: numeric(metacritic.score),
      userReviews: numeric(recommendations.total),
      steamPrice: steamPriceLabel(priceOverview),
      historicalLow,
      offers,
      screenshots,
      minimumRequirements: cleanHtml(requirements.minimum),
      recommendedRequirements: cleanHtml(requirements.recommended),
      storeUrl: `https://store.steampowered.com/app/${game.steamAppId}/`,
    };
  },

  async wishlist(): Promise<string[]> {
    if (IS_MOCK) {
      try {
        const value: unknown = JSON.parse(localStorage.getItem("consoleplus.store-wishlist") ?? "[]");
        return Array.isArray(value) ? value.filter((id): id is string => typeof id === "string") : [];
      } catch {
        return [];
      }
    }
    return get_store_wishlist();
  },

  async toggleWishlist(appId: string): Promise<string[]> {
    if (IS_MOCK) {
      const current = new Set(await this.wishlist());
      if (current.has(appId)) current.delete(appId);
      else current.add(appId);
      const next = [...current];
      localStorage.setItem("consoleplus.store-wishlist", JSON.stringify(next));
      return next;
    }
    return toggle_store_wishlist(appId);
  },

  async openStore(url: string): Promise<void> {
    if (IS_MOCK) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }
    await open_store_url(url);
  },

  async cacheImage(url: string): Promise<string> {
    if (IS_MOCK) return url;
    return cache_store_image(url);
  },

  async resolveImages(urls: string[]): Promise<Record<string, string>> {
    if (IS_MOCK || urls.length === 0) return {};
    return resolve_cached_store_images([...new Set(urls)]);
  },
};
