// Spatial 2D focus manager with per-zone and per-scope focus memory.
// Uses DOM data-focused attributes for zero-layout-thrash 60+ fps focus updates.

import { playMove } from "./sound";

export type Direction = "up" | "down" | "left" | "right";

export type FocusableOptions = {
  id: string;
  scope: string;
  zone: string;
  row?: number;
  col?: number;
  disabled?: boolean;
  upZone?: string;
  downZone?: string;
  leftZone?: string;
  rightZone?: string;
  onFocus?: () => void;
  onSelect?: () => void;
  onLeft?: () => boolean | void;
  onRight?: () => boolean | void;
  /** Return true to keep focus here (for controls that adjust vertically while editing). */
  onUp?: () => boolean | void;
  onDown?: () => boolean | void;
};

type RegisteredNode = FocusableOptions & {
  node: HTMLElement;
  row: number;
  col: number;
};

type ZoneTransitionMap = Partial<Record<Direction, string | (() => string | null)>>;

class SpatialFocusManager {
  focusedId = $state<string | null>(null);
  scopeStack = $state<string[]>(["boot"]);

  private items = new Map<string, RegisteredNode>();
  private zoneLinks = new Map<string, ZoneTransitionMap>();
  private zoneMemory = new Map<string, string>(); // `${scope}:${zone}` -> id
  private scopeMemory = new Map<string, string>(); // `${scope}` -> id
  private pointerX = NaN;
  private pointerY = NaN;

  get activeScope(): string {
    return this.scopeStack[this.scopeStack.length - 1] ?? "main";
  }

  setBaseScope(scope: string, initialId?: string): void {
    this.scopeStack = [scope];
    if (initialId) {
      this.scopeMemory.set(scope, initialId);
    }
    this.restoreOrFocusFirst(scope, initialId, true);
    if (initialId) {
      queueMicrotask(() => {
        if (this.activeScope === scope && this.focusedId !== initialId) {
          this.focus(initialId, { playSound: false });
        }
      });
    }
  }

  pushScope(scope: string, initialId?: string): void {
    if (this.scopeStack[this.scopeStack.length - 1] !== scope) {
      this.scopeStack = [...this.scopeStack, scope];
    }
    if (initialId) {
      this.scopeMemory.set(scope, initialId);
    }
    queueMicrotask(() => {
      if (this.activeScope === scope) this.restoreOrFocusFirst(scope, initialId, true);
    });
  }

  popScope(scope?: string): void {
    if (scope) {
      const idx = this.scopeStack.lastIndexOf(scope);
      if (idx > 0) {
        this.scopeStack = this.scopeStack.slice(0, idx);
      } else {
        return;
      }
    } else if (this.scopeStack.length > 1) {
      this.scopeStack = this.scopeStack.slice(0, -1);
    }
    const nextScope = this.activeScope;
    queueMicrotask(() => {
      if (this.activeScope === nextScope) this.restoreOrFocusFirst(nextScope, undefined, true);
    });
  }

  defineZoneLinks(scope: string, zone: string, links: ZoneTransitionMap): void {
    this.zoneLinks.set(`${scope}:${zone}`, links);
  }

  rememberZoneFocus(scope: string, zone: string, id: string): void {
    this.zoneMemory.set(`${scope}:${zone}`, id);
    this.scopeMemory.set(scope, id);
  }

  register(node: HTMLElement, opts: FocusableOptions): {
    update: (next: FocusableOptions) => void;
    destroy: () => void;
  } {
    let currentId = opts.id;
    const entry: RegisteredNode = {
      ...opts,
      row: opts.row ?? 0,
      col: opts.col ?? 0,
      node,
    };
    this.items.set(currentId, entry);
    node.dataset.focusId = currentId;
    node.dataset.focused = this.focusedId === currentId ? "true" : "false";

    const handlePointerMove = (event: PointerEvent) => {
      // Hover is a mouse idea: a finger dragging across tiles is a swipe (pointer.ts).
      if (event.pointerType === "touch") return;
      if (event.clientX === this.pointerX && event.clientY === this.pointerY) return;
      this.pointerX = event.clientX;
      this.pointerY = event.clientY;
      const item = this.items.get(currentId);
      if (!item || item.disabled || item.scope !== this.activeScope) return;
      if (this.focusedId !== currentId) {
        this.focus(currentId, { playSound: false, scroll: false });
      }
    };

    const handleClick = (ev: MouseEvent) => {
      const item = this.items.get(currentId);
      if (!item || item.disabled || item.scope !== this.activeScope) return;
      ev.stopPropagation();
      if (this.focusedId !== currentId) {
        this.focus(currentId, { playSound: false, scroll: false });
      }
      item.onSelect?.();
    };

    node.addEventListener("pointermove", handlePointerMove, { passive: true });
    node.addEventListener("click", handleClick);

    // Auto-focus if active scope currently has no valid focus
    if (entry.scope === this.activeScope && !entry.disabled) {
      const activeCurrent = this.focusedId ? this.items.get(this.focusedId) : undefined;
      if (!activeCurrent || activeCurrent.scope !== this.activeScope || activeCurrent.disabled) {
        const remembered = this.scopeMemory.get(this.activeScope);
        if (!remembered || remembered === currentId) {
          this.focus(currentId, { playSound: false });
        }
      }
    }

    return {
      update: (next: FocusableOptions) => {
        if (next.id !== currentId) {
          this.items.delete(currentId);
          const wasFocused = this.focusedId === currentId;
          currentId = next.id;
          node.dataset.focusId = currentId;
          if (wasFocused) {
            this.focusedId = currentId;
          }
        }
        const updated: RegisteredNode = {
          ...next,
          row: next.row ?? 0,
          col: next.col ?? 0,
          node,
        };
        this.items.set(currentId, updated);
        node.dataset.focused = this.focusedId === currentId ? "true" : "false";
      },
      destroy: () => {
        node.removeEventListener("pointermove", handlePointerMove);
        node.removeEventListener("click", handleClick);
        if (this.items.get(currentId)?.node !== node) return;
        this.items.delete(currentId);
        if (this.focusedId === currentId) {
          this.focusedId = null;
          queueMicrotask(() => {
            if (!this.focusedId) {
              this.restoreOrFocusFirst(this.activeScope, undefined, true);
            }
          });
        }
      },
    };
  }

  focus(
    id: string,
    options: { playSound?: boolean; vertical?: boolean; scroll?: boolean } = {}
  ): boolean {
    const target = this.items.get(id);
    if (!target || target.disabled || target.scope !== this.activeScope) return false;

    const prevId = this.focusedId;
    if (prevId && prevId !== id) {
      const prev = this.items.get(prevId);
      if (prev) {
        prev.node.dataset.focused = "false";
      }
    }

    this.focusedId = id;
    target.node.dataset.focused = "true";
    this.zoneMemory.set(`${target.scope}:${target.zone}`, id);
    this.scopeMemory.set(target.scope, id);

    if (options.playSound && prevId !== id) {
      playMove(Boolean(options.vertical));
    }

    if (options.scroll !== false) {
      const scroller = target.node.closest<HTMLElement>("[data-focus-scroll]");
      if (scroller) {
        const bounds = scroller.getBoundingClientRect();
        const item = target.node.getBoundingClientRect();
        const scale = bounds.height / scroller.offsetHeight || 1;
        if (item.bottom > bounds.bottom - 5) scroller.scrollTop += (item.bottom - bounds.bottom + 8) / scale;
        if (item.top < bounds.top + 5) scroller.scrollTop -= (bounds.top - item.top + 8) / scale;
      }
    }
    target.onFocus?.();
    return true;
  }

  focusZone(zone: string, preferredId?: string, playSound = false): boolean {
    const scope = this.activeScope;
    if (preferredId && this.focus(preferredId, { playSound })) {
      return true;
    }
    const mem = this.zoneMemory.get(`${scope}:${zone}`);
    if (mem && this.focus(mem, { playSound })) {
      return true;
    }
    const candidates = this.getZoneItems(scope, zone);
    if (candidates.length === 0) return false;
    candidates.sort((a, b) => a.row - b.row || a.col - b.col);
    return this.focus(candidates[0].id, { playSound });
  }

  restoreOrFocusFirst(scope: string, preferredId?: string, silent = true): void {
    if (preferredId && this.items.get(preferredId)?.scope === scope) {
      if (this.focus(preferredId, { playSound: !silent })) return;
    }
    const remembered = this.scopeMemory.get(scope);
    if (remembered && this.items.get(remembered)?.scope === scope) {
      if (this.focus(remembered, { playSound: !silent })) return;
    }
    const allInScope = Array.from(this.items.values()).filter(
      (i) => i.scope === scope && !i.disabled
    );
    if (allInScope.length > 0) {
      allInScope.sort((a, b) => a.row - b.row || a.col - b.col);
      this.focus(allInScope[0].id, { playSound: !silent });
    }
  }

  move(dir: Direction): boolean {
    const scope = this.activeScope;
    const current = this.focusedId ? this.items.get(this.focusedId) : undefined;

    if (!current || current.scope !== scope || current.disabled) {
      this.restoreOrFocusFirst(scope, undefined, false);
      return true;
    }

    if (dir === "left" && current.onLeft) {
      if (current.onLeft() === true) return true;
    }
    if (dir === "right" && current.onRight) {
      if (current.onRight() === true) return true;
    }
    if (dir === "up" && current.onUp) {
      if (current.onUp() === true) return true;
    }
    if (dir === "down" && current.onDown) {
      if (current.onDown() === true) return true;
    }

    const isVertical = dir === "up" || dir === "down";

    // 1. Search inside current zone
    const sameZone = this.getZoneItems(scope, current.zone).filter(
      (i) => i.id !== current.id
    );
    const inZoneNext = this.pickInZone(current, sameZone, dir);
    if (inZoneNext) {
      return this.focus(inZoneNext.id, { playSound: true, vertical: isVertical });
    }

    // 2. Transition to linked zone
    const itemOverride =
      dir === "up"
        ? current.upZone
        : dir === "down"
          ? current.downZone
          : dir === "left"
            ? current.leftZone
            : current.rightZone;

    const mapLink = this.zoneLinks.get(`${scope}:${current.zone}`)?.[dir];
    const resolvedZone =
      itemOverride ?? (typeof mapLink === "function" ? mapLink() : mapLink);

    if (resolvedZone) {
      const targetItems = this.getZoneItems(scope, resolvedZone);
      if (targetItems.length > 0) {
        const memId = this.zoneMemory.get(`${scope}:${resolvedZone}`);
        if (memId) {
          const memItem = targetItems.find((i) => i.id === memId);
          if (memItem) {
            return this.focus(memItem.id, { playSound: true, vertical: isVertical });
          }
        }
        const entry = this.pickEntryInZone(current, targetItems, dir);
        if (entry) {
          return this.focus(entry.id, { playSound: true, vertical: isVertical });
        }
      }
    }

    return false;
  }

  selectCurrent(): boolean {
    const scope = this.activeScope;
    const current = this.focusedId ? this.items.get(this.focusedId) : undefined;
    if (!current || current.scope !== scope || current.disabled) return false;
    current.onSelect?.();
    return true;
  }

  private getZoneItems(scope: string, zone: string): RegisteredNode[] {
    const list: RegisteredNode[] = [];
    for (const item of this.items.values()) {
      if (item.scope === scope && item.zone === zone && !item.disabled) {
        list.push(item);
      }
    }
    return list;
  }

  private pickInZone(
    cur: RegisteredNode,
    peers: RegisteredNode[],
    dir: Direction
  ): RegisteredNode | null {
    if (dir === "left") {
      const sameRow = peers
        .filter((p) => p.row === cur.row && p.col < cur.col)
        .sort((a, b) => b.col - a.col);
      if (sameRow.length > 0) return sameRow[0];
      return null;
    }

    if (dir === "right") {
      const sameRow = peers
        .filter((p) => p.row === cur.row && p.col > cur.col)
        .sort((a, b) => a.col - b.col);
      if (sameRow.length > 0) return sameRow[0];
      return null;
    }

    if (dir === "up") {
      const above = peers.filter((p) => p.row < cur.row);
      if (above.length === 0) return null;
      const maxRow = Math.max(...above.map((p) => p.row));
      const nearestRow = above.filter((p) => p.row === maxRow);
      nearestRow.sort(
        (a, b) => Math.abs(a.col - cur.col) - Math.abs(b.col - cur.col)
      );
      return nearestRow[0];
    }

    // down
    const below = peers.filter((p) => p.row > cur.row);
    if (below.length === 0) return null;
    const minRow = Math.min(...below.map((p) => p.row));
    const nearestRow = below.filter((p) => p.row === minRow);
    nearestRow.sort(
      (a, b) => Math.abs(a.col - cur.col) - Math.abs(b.col - cur.col)
    );
    return nearestRow[0];
  }

  private pickEntryInZone(
    cur: RegisteredNode,
    targets: RegisteredNode[],
    dir: Direction
  ): RegisteredNode | null {
    if (targets.length === 0) return null;
    const copy = [...targets];
    if (dir === "down") {
      const minRow = Math.min(...copy.map((t) => t.row));
      const rowItems = copy.filter((t) => t.row === minRow);
      rowItems.sort(
        (a, b) => Math.abs(a.col - cur.col) - Math.abs(b.col - cur.col)
      );
      return rowItems[0];
    }
    if (dir === "up") {
      const maxRow = Math.max(...copy.map((t) => t.row));
      const rowItems = copy.filter((t) => t.row === maxRow);
      rowItems.sort(
        (a, b) => Math.abs(a.col - cur.col) - Math.abs(b.col - cur.col)
      );
      return rowItems[0];
    }
    if (dir === "right") {
      const minCol = Math.min(...copy.map((t) => t.col));
      const colItems = copy.filter((t) => t.col === minCol);
      colItems.sort(
        (a, b) => Math.abs(a.row - cur.row) - Math.abs(b.row - cur.row)
      );
      return colItems[0];
    }
    const maxCol = Math.max(...copy.map((t) => t.col));
    const colItems = copy.filter((t) => t.col === maxCol);
    colItems.sort(
      (a, b) => Math.abs(a.row - cur.row) - Math.abs(b.row - cur.row)
    );
    return colItems[0];
  }
}

export const focusManager = new SpatialFocusManager();

/** Svelte action for spatial-navigable focusable elements */
export function focusable(node: HTMLElement, options: FocusableOptions) {
  return focusManager.register(node, options);
}
