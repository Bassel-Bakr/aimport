// How the sides of the page are arranged: their widths, and the panels of the editor (docs/builder.md).

import { Service, computed, inject, signal } from '@angular/core';

import {
  type Drop,
  FIRST,
  type PanelId,
  type Places,
  type Side,
  dropped,
  isUsual,
  nudged,
  placesOf,
  widthOf,
} from '../core/panels';
import { Builder } from './builder';

const KEY = 'layout';
const WIDTH: Record<Side, number> = { left: 352, right: 400 };
const PHONE = matchMedia('(width < 48rem)');

/** What the browser remembers. */
interface Kept {
  /** The width of each side in pixels. */
  widths: Record<Side, number>;
  /** The sides that are closed. */
  closed: Side[];
  /** The panels that are open. */
  open: PanelId[];
  /** Where the panels are. */
  places: Places;
}

/** Reads what the browser remembers. What is not readable does not count. */
function remembered(): Kept {
  let kept: Partial<Kept> = {};
  try {
    kept = (JSON.parse(localStorage.getItem(KEY) ?? '{}') ?? {}) as Partial<Kept>;
  } catch {
    localStorage.removeItem(KEY);
  }
  const { widths, closed, open, places } = kept;
  const width = (side: Side): number => widthOf(Number(widths?.[side]) || WIDTH[side]);
  return {
    widths: { left: width('left'), right: width('right') },
    closed: (['left', 'right'] as const).filter((side) => closed?.includes?.(side)),
    open: FIRST.left.filter((id) =>
      (open ?? ['save', 'about', 'map', 'points', 'scenario']).includes?.(id),
    ),
    places: placesOf(places),
  };
}

/** Knows how the sides are arranged, and remembers it. */
@Service()
export class Layout {
  /** The copy, which decides which panels there are. */
  private readonly builder = inject(Builder);
  /** All of it. */
  private readonly kept = signal(remembered());
  /** Whether the page is as narrow as a phone. */
  private readonly isPhone = signal(PHONE.matches);
  /** Where somebody would drop the panel that the mouse holds. */
  readonly drop = signal<Drop | null>(null);
  /** The width of each side. */
  readonly widths = computed(() => this.kept().widths);
  /** Whether the panels are where they are at first. */
  readonly isUsual = computed(() => isUsual(this.kept().places));
  /** The panels for which the copy has something. */
  private readonly there = computed((): PanelId[] => {
    const sheet = this.builder.sheet();
    const groups = sheet?.groups ?? [];
    const isThere = (id: PanelId): boolean => {
      if (id === 'save') return true;
      if (id === 'about' || id === 'map' || id === 'points') return !!sheet;
      if (id === 'unused') return groups.some((group) => !group.is_used);
      return groups.some((group) => group.is_used && group.kind === id);
    };
    return FIRST.left.filter(isThere);
  });

  /** Notices when the window becomes as narrow as a phone. */
  constructor() {
    PHONE.addEventListener('change', () => this.isPhone.set(PHONE.matches));
  }

  /** Changes something, and remembers it. */
  private change(part: Partial<Kept>): void {
    this.kept.update((kept) => ({ ...kept, ...part }));
    localStorage.setItem(KEY, JSON.stringify(this.kept()));
  }

  /** Tells whether a side is closed. A phone shows one side after the other, so there is nothing to close. */
  isClosed(side: Side): boolean {
    return !this.isPhone() && this.kept().closed.includes(side);
  }

  /** Opens or closes a side. */
  close(side: Side, isClosed: boolean): void {
    const others = this.kept().closed.filter((it) => it !== side);
    this.change({ closed: isClosed ? [...others, side] : others });
  }

  /** Gives a side another width, or its usual one. */
  resize(side: Side, width = WIDTH[side]): void {
    this.change({ widths: { ...this.kept().widths, [side]: widthOf(width) } });
  }

  /** Returns the panels of a side. A phone has all of them on the left. */
  panels(side: Side): PanelId[] {
    const { left, right } = this.kept().places;
    const all = this.isPhone() ? { left: [...left, ...right], right: [] } : { left, right };
    return all[side].filter((id) => this.there().includes(id));
  }

  /** Tells whether a panel is open. */
  isOpen(id: PanelId): boolean {
    return this.kept().open.includes(id);
  }

  /** Opens or folds a panel. */
  fold(id: PanelId, isOpen = !this.isOpen(id)): void {
    const others = this.kept().open.filter((it) => it !== id);
    this.change({ open: isOpen ? [...others, id] : others });
  }

  /** Puts a panel where somebody drops it. */
  move(drop: Drop): void {
    this.change({ places: dropped(this.kept().places, drop) });
  }

  /** Moves a panel with an arrow key. Returns whether it goes anywhere. */
  nudge(id: PanelId, key: string): boolean {
    const drop = nudged(this.kept().places, id, key, this.there());
    if (!drop || (this.isPhone() && drop.side === 'right')) return false;
    if (this.isClosed(drop.side)) this.close(drop.side, false);
    this.move(drop);
    return true;
  }

  /** Puts all panels back to where they are at first. */
  reset(): void {
    this.change({ places: FIRST });
  }
}
