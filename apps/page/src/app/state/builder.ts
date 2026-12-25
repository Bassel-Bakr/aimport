// Changes a copy of a scenario: its settings, its map and its name (docs/builder.md).

import { Service, computed, inject, signal } from '@angular/core';

import type { Change, Item, Line, Pair, Plan, Sheet } from '../core/data';
import { advice } from '../core/download';
import { type Aim, aimAt } from '../core/forming';
import { type Met, pick } from '../core/picking';
import { type Source, sourceOf } from '../core/source';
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

/** A change with what only the page knows about it. */
export type Step = Change & {
  /** How somebody made the shape that begins here. */
  source?: Source;
  /** Whether it belongs together with the one before it. */
  isJoined?: boolean;
};

/** An imported shape of the map. */
export interface Root {
  /** Its settings. */
  source: Source;
  /** Its mesh, if it has any. */
  body: Item | null;
  /** The changes that take it away. */
  gone: Change[];
}

/** Returns what the server needs to know about a change. */
const bare = ({ source: _source, isJoined: _isJoined, ...change }: Step): Change => change;

/** Returns the position of the first of the changes that belong together with one. */
function firstOf(steps: Step[], at: number): number {
  let first = at;
  while (first > 0 && steps[first]?.isJoined) first--;
  return first;
}

/** Returns all changes but the last ones that belong together. */
const withoutLast = (steps: Step[]): Step[] => steps.slice(0, firstOf(steps, steps.length - 1));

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
  readonly changes = signal<Step[]>([]);
  /** How many steps somebody can take back. */
  readonly count = computed(() => this.changes().filter((step) => !step.isJoined).length);
  /** The steps that somebody took back, the last one at the end. */
  readonly undone = signal<Step[][]>([]);
  /** What can be changed. */
  readonly sheet = signal<Sheet | null>(null);
  /** The game of the conversion. */
  readonly other = signal('the other game');
  /** The description of a copy whose file has none. */
  readonly note = signal('');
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
  /** Everything in the map with a mesh that is not one of the game, and how it was made if that is known. */
  readonly shapes = computed(() => {
    const items = this.sheet()?.items.filter(({ mesh }) => mesh) ?? [];
    return items.map((item) => ({ item, root: this.rootOf(item) }));
  });
  /** How the chosen item was imported, if that is known. */
  readonly root = computed(() => {
    const chosen = this.chosen();
    return chosen && this.rootOf(chosen);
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
    return { name: this.name(), changes: this.changes().map(bare) };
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
    this.undone.set([]);
    this.note.set('');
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
    if (this.wantsNew) {
      const made = sheet.items.find(({ change }) => (change ?? -1) >= this.good);
      const item = made ?? sheet.items.find(({ id }) => !old.has(id));
      this.id.set(item?.id ?? null);
    }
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
    if (count > this.good) this.changes.update(withoutLast);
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
      localStorage.setItem(
        this.key,
        JSON.stringify({ name: this.name(), changes: this.changes() }),
      );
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

  /** Puts new changes behind the others. What was taken back before is gone then. */
  private append(steps: Step[]): void {
    this.changes.update((old) => [...old, ...steps]);
    this.undone.set([]);
  }

  /** Adds a change. */
  add(change: Change): void {
    this.append([change]);
    this.changed();
  }

  /** Adds changes of settings that are one step. */
  join(changes: Change[]): void {
    this.append(changes.map((change, i) => (i ? { ...change, isJoined: true } : change)));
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
    const steps = this.changes();
    if (!steps.length) return;
    const rest = withoutLast(steps);
    this.undone.update((undone) => [...undone, steps.slice(rest.length)]);
    this.changes.set(rest);
    this.good = Math.min(this.good, rest.length);
    this.renumber();
  }

  /** Makes the change again that was taken back last. */
  redo(): void {
    const steps = this.undone().at(-1);
    if (!steps) return;
    this.undone.update((undone) => undone.slice(0, -1));
    this.changes.update((old) => [...old, ...steps]);
    this.renumber();
  }

  /** Takes back all changes after a second click. */
  discard(): void {
    if (!this.isSure()) {
      this.isSure.set(true);
      return;
    }
    this.changes.set([]);
    this.undone.set([]);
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

  /** Copies or removes the chosen item. A shape goes away with its path. */
  act(what: 'copy' | 'remove'): void {
    const item = this.id();
    if (item === null || this.isStale) return;
    const root = this.root();
    const isShape = what === 'remove' && root?.body?.id === item;
    const steps: Change[] = isShape ? root.gone : [{ do: what, item }];
    this.put(steps);
    this.wantsNew = what === 'copy';
  }

  /** Returns what the middle of the picture looks at, and how far away that is. */
  private seen(
    showsHidden: boolean,
    counts: (item: Item) => boolean = () => true,
  ): (Met & { ray: Ray }) | null {
    const [view] = this.pictures.views;
    const ray = view.ray(0.5, 0.5);
    const sheet = this.sheet();
    if (!ray || !sheet) return null;
    const seen = sheet.items.filter((item) => (showsHidden || !item.is_hidden) && counts(item));
    return { ray, ...pick(seen, ray, view.last?.highest ?? null) };
  }

  /** Returns where something flat has to stand to be in the middle of the picture. Only blocks count, but not the shape itself. */
  aim(eyes: Vec3, showsHidden: boolean, shape: Item | null = null): Aim | null {
    const met = this.seen(showsHidden, ({ id, kind }) => kind === 'block' && id !== shape?.id);
    if (!met) return null;
    const { ray, far, item } = met;
    return far <= FARTHEST ? aimAt(ray, far, item, eyes) : aimAt(ray, FARTHEST, null, eyes);
  }

  /** Returns how an item was imported and what takes it away again. A duplicate goes alone. */
  private rootOf(item: Item): Root | null {
    const steps = this.changes();
    const remove: Change = { do: 'remove', item: item.id };
    if (item.change === null) {
      const source = item.mesh?.note ? sourceOf(item.mesh.note) : null;
      return source && { source: { ...source, isFollowed: false }, body: item, gone: [remove] };
    }
    const first = firstOf(steps, item.change);
    const source = steps[first]?.source;
    if (!source) return null;
    const next = steps.findIndex((step, i) => i > first && !step.isJoined);
    const last = next < 0 ? steps.length : next;
    const isOwn = ({ change }: Item): boolean =>
      change !== null && change >= first && change < last;
    const meshes = this.sheet()?.items.filter((it) => it.mesh && isOwn(it)) ?? [];
    if (item.mesh && source.kind === 'prop' && meshes[0]?.id !== item.id) {
      return { source: { ...source, isFollowed: false }, body: item, gone: [remove] };
    }
    const made = steps.flatMap((step, change): Change[] =>
      change >= first && change < last && ['shape', 'path', 'spawns'].includes(step.do)
        ? [{ do: 'drop', change }]
        : [],
    );
    return { source, body: item.mesh ? item : (meshes[0] ?? null), gone: [remove, ...made] };
  }

  /** Adds changes that belong together and put something new into the map, with the settings that it was made with. */
  put(changes: Change[], source?: Source): void {
    if (this.isStale) return;
    this.wantsNew = true;
    const steps = changes.map((change, i) => ({
      ...change,
      ...(i ? { isJoined: true } : { source }),
    }));
    this.append(steps);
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
    this.put([{ do: 'add', kind, middle }]);
  }
}
