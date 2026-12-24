// Changes a copy of a scenario: its settings, its map and its name (docs/builder.md).

import { Service, computed, inject, signal } from '@angular/core';

import type { Change, Item, Line, Pair, Plan, Sheet } from '../core/data';
import { advice } from '../core/download';
import { type Aim, aimAt } from '../core/forming';
import { type Met, pick } from '../core/picking';
import { type Ray, type Vec3, each, plus } from '../core/vectors';
import { Catalog } from './catalog';
import { isWeb } from './link';
import { Notice } from './notice';
import { Pictures } from './pictures';
import { Server } from './server';

const SNAP = 10;
const FARTHEST = 1000;
const HALF = 50;
const STAND = 100;

/** Rounds a length to whole steps. */
export const snap = (value: number): number => Math.round(value / SNAP) * SNAP;

/** Where an item is while somebody drags it. */
export type Dragged = Pick<Item, 'middle'> & Partial<Pick<Item, 'size'>>;

/** Holds the copy and its changes. */
@Service()
export class Builder {
  /** What makes and saves the copy. */
  private readonly server = inject(Server);
  /** The list, which gets the copy when it is saved. */
  private readonly catalog = inject(Catalog);
  /** What says how it goes. */
  private readonly notice = inject(Notice);
  /** The pictures, for the place of something new. */
  private readonly pictures = inject(Pictures);
  /** Has the server make the copy again. The session says how. */
  reload: () => void = () => undefined;
  /** Whether somebody edits a copy. */
  readonly isOn = signal(false);
  /** The name of the copy. */
  readonly name = signal('');
  /** All changes in their order. */
  readonly changes = signal<Change[]>([]);
  /** What can be changed. */
  readonly sheet = signal<Sheet | null>(null);
  /** The game of the conversion. */
  readonly other = signal('the other game');
  /** Whether scenarios are converted. */
  readonly converts = this.server.converts.asReadonly();
  /** Whether the conversion is saved too, if there is one. */
  readonly hasBoth = signal(true);
  /** Whether it is being saved. */
  readonly isSaving = signal(false);
  /** Count of files that would be replaced. The next click does that. */
  readonly conflicts = signal(0);
  /** Whether the next click throws away all changes. */
  readonly isSure = signal(false);
  /** How often the server has refused a change. Fields show their old values then. */
  readonly refusals = signal(0);
  /** What is open in the settings. */
  readonly open = signal<ReadonlySet<string>>(new Set(['top']));
  /** Where somebody drags the chosen item. */
  readonly dragged = signal<Dragged | null>(null);
  /** The number of the chosen item. */
  private readonly id = signal<string | null>(null);
  /** The chosen item. */
  readonly chosen = computed<Item | null>(() => {
    const item = this.sheet()?.items.find(({ id }) => id === this.id());
    return item ? { ...item, ...this.dragged() } : null;
  });
  /** Whether the numbers of items are about to change, so nobody can use them. */
  isStale = false;
  /** The number of the scenario. */
  private scenario = 0;
  /** Where the browser keeps the changes. */
  private key = '';
  /** Count of changes that the server has taken. */
  private good = 0;
  /** Whether the item that the server adds next is chosen. */
  private wantsNew = false;

  /** What the server needs to make the copy. */
  get plan(): Plan {
    return { name: this.name(), changes: this.changes() };
  }

  /** Begins to edit a copy of a scenario, with the changes of last time. */
  start({ id, name, game }: Line): void {
    this.scenario = id;
    this.key = `copy:${game}:${name}`;
    this.good = 0;
    this.wantsNew = this.isStale = false;
    this.sheet.set(null);
    this.id.set(null);
    this.dragged.set(null);
    const last = this.remembered();
    this.name.set(last?.name ?? `${name} copy`);
    this.changes.set(last?.changes ?? []);
    this.isOn.set(true);
    this.forget();
  }

  /** Goes back to the list. The changes are kept for the next time. */
  close(): void {
    this.isOn.set(false);
  }

  /** Returns the changes of last time. What is not readable does not count. */
  private remembered(): Partial<Plan> | null {
    try {
      return JSON.parse(localStorage.getItem(this.key) ?? 'null') as Partial<Plan> | null;
    } catch {
      return null;
    }
  }

  /** Takes a new version of the copy. */
  accept({ sheet, games }: Pair): void {
    if (!sheet) return;
    const old = new Set(this.sheet()?.items.map(({ id }) => id));
    if (this.wantsNew) this.id.set(sheet.items.find(({ id }) => !old.has(id))?.id ?? null);
    this.wantsNew = this.isStale = false;
    this.sheet.set(sheet);
    this.good = this.changes().length;
    this.other.set(games[1]);
  }

  /** Takes back the last change if it does not work. Those of last time are kept, because the reason can be another one. */
  refuse(message: string): void {
    this.wantsNew = false;
    const count = this.changes().length;
    if (!this.sheet()) {
      const hint = ' Your changes of last time are still there. Throw them away to begin again.';
      this.notice.complain(message + (count ? hint : ''));
      return;
    }
    if (count > this.good) this.changes.update((changes) => changes.slice(0, -1));
    this.keep();
    this.forget();
    this.refusals.update((refusals) => refusals + 1);
    this.isStale = this.changes().length > this.good;
    if (this.isStale) this.reload();
    this.notice.complain(message);
  }

  /** Remembers the changes in this browser. */
  private keep(): void {
    try {
      localStorage.setItem(this.key, JSON.stringify(this.plan));
    } catch {
      this.notice.complain(
        'This browser has no room to remember all changes. Save the copy before you close the page.',
      );
    }
  }

  /** Lets the user save or throw away from the beginning. */
  private forget(): void {
    this.conflicts.set(0);
    this.isSure.set(false);
  }

  /** Has the server make the copy again. */
  private changed(): void {
    this.keep();
    this.forget();
    this.reload();
  }

  /** Lets nobody choose an item until the server has sent the new numbers of all items. */
  private renumber(): void {
    this.id.set(null);
    this.isStale = true;
    this.changed();
  }

  /** Gives the copy another name. */
  rename(name: string): void {
    this.name.set(name.trim());
    this.changed();
  }

  /** Adds a change. */
  add(change: Change): void {
    this.changes.update((changes) => [...changes, change]);
    this.changed();
  }

  /** Makes a list longer or shorter. The numbers of its entries change, so the next one has to wait. */
  resize(change: Change): void {
    if (this.isStale) return;
    this.isStale = true;
    this.add(change);
  }

  /** Takes back the last change. */
  undo(): void {
    if (!this.changes().length) return;
    this.changes.update((changes) => changes.slice(0, -1));
    this.good = Math.min(this.good, this.changes().length);
    this.renumber();
  }

  /** Takes back all changes after a second click. */
  discard(): void {
    if (!this.isSure()) {
      this.isSure.set(true);
      return;
    }
    this.changes.set([]);
    this.good = 0;
    this.renumber();
  }

  /** Saves the copy, and its conversion if the user wants that too. */
  async save(): Promise<void> {
    this.isSaving.set(true);
    const hasBoth = this.converts() && this.hasBoth();
    try {
      if (isWeb) {
        const copy = this.server.downloadCopy(this.scenario, this.plan, hasBoth);
        this.notice.say(advice(await copy));
        this.isSaving.set(false);
        return;
      }
      const { written, existing, backup } = await this.server.save(
        this.scenario,
        this.plan,
        hasBoth,
        this.conflicts() > 0,
      );
      this.conflicts.set(existing.length);
      if (existing.length) {
        this.notice.say(
          `${existing.length} files are there already with something else in them. Press Replace to back them up and replace them.`,
        );
      } else {
        const old = backup ? ` The old ones are in ${backup}.` : '';
        this.notice.say(`Saved “${this.name()}” (${written.length} files).${old}`);
        await this.catalog.refresh();
      }
    } catch (error) {
      this.notice.complain(error);
    }
    this.isSaving.set(false);
  }

  /** Remembers whether something in the settings is open. */
  fold(id: string, isOpen: boolean): void {
    if (this.open().has(id) === isOpen) return;
    const open = new Set(this.open());
    if (isOpen) open.add(id);
    else open.delete(id);
    this.open.set(open);
  }

  /** Chooses an item, or none. */
  choose(id: string | null): void {
    this.id.set(id);
  }

  /** Puts the chosen item somewhere. */
  place({ id, middle, size, turn }: Item): void {
    this.add({ do: 'place', item: id, middle, size, turn });
  }

  /** Copies or removes the chosen item. */
  act(what: 'copy' | 'remove'): void {
    const item = this.id();
    if (item === null || this.isStale) return;
    this.wantsNew = what === 'copy';
    this.changes.update((changes) => [...changes, { do: what, item }]);
    this.renumber();
  }

  /** Returns what the middle of the picture looks at, and how far away that is. */
  private seen(showsHidden: boolean): (Met & { ray: Ray }) | null {
    const [view] = this.pictures.views;
    const ray = view.ray(0.5, 0.5);
    const sheet = this.sheet();
    if (!ray || !sheet) return null;
    const seen = sheet.items.filter((item) => showsHidden || !item.is_hidden);
    return { ray, ...pick(seen, ray, view.last?.highest ?? null) };
  }

  /** Returns where something flat has to stand to be in the middle of the picture. */
  aim(eyes: Vec3, showsHidden: boolean): Aim | null {
    const met = this.seen(showsHidden);
    if (!met) return null;
    const { ray, far, item } = met;
    return far <= FARTHEST ? aimAt(ray, far, item, eyes) : aimAt(ray, FARTHEST, null, eyes);
  }

  /** Adds changes that put something new into the map. */
  put(...changes: Change[]): void {
    if (this.isStale) return;
    this.wantsNew = true;
    this.changes.update((old) => [...old, ...changes]);
    this.renumber();
  }

  /** Adds something new where the middle of the picture looks. It stands on what is there. */
  addItem(kind: string, showsHidden: boolean): void {
    const met = this.seen(showsHidden);
    if (!met) return;
    const { ray, far } = met;
    const place = each(plus(ray.from, ray.way, Math.min(far, FARTHEST)), snap);
    const lift: Vec3 = [0, 0, ['bots', 'player'].includes(kind) ? STAND : HALF];
    const middle = far <= FARTHEST ? plus(place, lift) : place;
    this.put({ do: 'add', kind, middle });
  }
}
