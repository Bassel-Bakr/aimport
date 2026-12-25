// The animation of what a setting does to the way of a bot (docs/builder.md, "What a setting does").

import { Service, inject } from '@angular/core';

import type { Change, Field, Group, Scene } from '../core/data';
import { SHOWN, type Seen, type Ways, compared, othersOf } from '../core/ways';
import { Builder } from './builder';
import { KNOWN } from './panes';
import { Server } from './server';
import { Session } from './session';

const REST = 500;
const TRAIL = 1.5;
const WIDTH = 264;
const HEIGHT = 72;
const EDGE = 4;
const PAINT = '#f28b1e';
const QUIET = matchMedia('(prefers-reduced-motion: reduce)');
const SKIPPED = new Set<Group['kind']>(['player', 'weapon']);

/** Waits for some milliseconds. */
const rest = (time: number): Promise<void> => new Promise((done) => setTimeout(done, time));

/** Returns what a value is called. */
const called = ({ kind, unit }: Field, value: string): string => {
  if (kind === 'switch') return value === 'true' ? 'On' : 'Off';
  return unit ? `${value} ${unit}` : value;
};

/** Returns what another value is compared with that of now. */
const nameOf = ({ kind, value }: Field, other: string): string => {
  if (kind !== 'number' && kind !== 'whole') return 'Other';
  return Number(other) > Number(value) ? 'More' : 'Less';
};

/** Draws a way until a moment: the trail behind it, and the bot itself unless all of it is trail. */
function draw(
  canvas: HTMLCanvasElement,
  lane: (Seen | null)[],
  ways: Ways,
  now: number | null,
): void {
  const context = canvas.getContext('2d');
  if (!context) return;
  const [left, low, right, top] = ways.box;
  const scale = Math.min(
    (WIDTH - 2 * EDGE) / Math.max(right - left, 1e-3),
    (HEIGHT - 2 * EDGE) / Math.max(top - low, 1e-3),
  );
  const x = (seen: Seen): number => WIDTH / 2 + (seen.x - (left + right) / 2) * scale;
  const y = (seen: Seen): number => HEIGHT / 2 - (seen.y - (low + top) / 2) * scale;
  const sharp = canvas.width / WIDTH;
  context.setTransform(sharp, 0, 0, sharp, 0, 0);
  context.clearRect(0, 0, WIDTH, HEIGHT);
  context.strokeStyle = context.fillStyle = PAINT;
  context.lineWidth = 1.5;
  const last =
    now === null ? lane.length - 1 : Math.min(Math.floor(now * ways.rate), lane.length - 1);
  const long = now === null ? lane.length : TRAIL * ways.rate;
  for (let i = Math.max(1, Math.ceil(last - long)); i <= last; i++) {
    const [from, to] = [lane[i - 1], lane[i]];
    if (!from || !to || to.isNew) continue;
    context.globalAlpha = now === null ? 0.6 : 1 - (last - i) / long;
    context.beginPath();
    context.moveTo(x(from), y(from));
    context.lineTo(x(to), y(to));
    context.stroke();
  }
  const bot = now === null ? null : lane[last];
  if (!bot) return;
  const [wide, high] = [bot.wide, bot.high].map((size) => Math.max(size * scale, 2));
  context.globalAlpha = 0.9;
  context.beginPath();
  context.roundRect(x(bot) - wide, y(bot) - high, 2 * wide, 2 * high, Math.min(wide, high));
  context.fill();
}

/** Plays a copy with two values of a setting, and shows both beside each other. */
@Service()
export class Motion {
  /** The copy. */
  private readonly builder = inject(Builder);
  /** What plays it. */
  private readonly server = inject(Server);
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** The last copy without a change, which most animations share. */
  private last: { key: string; scene: Promise<Scene> } | null = null;

  /** Returns the picture for a setting on the page after the mouse has rested there, if the setting changes how a bot moves. */
  async picture(place: HTMLElement, isThere: () => boolean): Promise<HTMLElement | null> {
    const line = place.closest<HTMLElement>('[data-setting]');
    const field = line && this.find(line.dataset['group'], line.dataset['setting']);
    if (!field) return null;
    await rest(REST);
    if (!isThere()) return null;
    const group = line.dataset['group'] ?? '';
    const all = othersOf(field).map(async (value) => {
      const change: Change = { do: 'set', group, key: field.key, value };
      const ways = await this.compare(change).catch(() => null);
      return ways && { value, ways };
    });
    const found = (await Promise.all(all)).find((it) => it !== null);
    return found && isThere() ? this.show(field, found.value, found.ways) : null;
  }

  /** Finds a setting that can change how a bot moves. */
  private find(id?: string, key?: string): Field | null {
    const group = this.builder.sheet()?.groups.find((it) => it.id === id);
    const [game] = this.session.pair()?.games ?? [];
    if (!group?.is_used || SKIPPED.has(group.kind) || !KNOWN.get(`${game}/${key}`)?.moves) {
      return null;
    }
    return group.fields.find((it) => it.key === key) ?? null;
  }

  /** Plays the copy with and without a change. */
  private async compare(change: Change): Promise<Ways | null> {
    const { id, seed } = this.session.wish;
    const { plan } = this.builder;
    const key = JSON.stringify([id, seed, plan.changes]);
    if (this.last?.key !== key) {
      this.last = { key, scene: this.server.glimpse(id, seed, plan, SHOWN) };
    }
    const next = { ...plan, changes: [...plan.changes, change] };
    const [old, other] = await Promise.all([
      this.last.scene,
      this.server.glimpse(id, seed, next, SHOWN),
    ]);
    return compared(old, other);
  }

  /** Builds the picture, which moves as long as it is on the page. */
  private show(field: Field, value: string, ways: Ways): HTMLElement {
    const box = document.createElement('div');
    box.className = 'mt-1.5 mb-1 flex flex-col gap-1.5 font-normal';
    const names = ['Now', nameOf(field, value)];
    const canvases = [field.value, value].map((it, i) => {
      const row = document.createElement('div');
      const head = document.createElement('div');
      head.className = 'mb-0.5 flex justify-between gap-3 opacity-80';
      head.append(
        ...[names[i], called(field, it)].map((text) =>
          Object.assign(document.createElement('span'), { textContent: text }),
        ),
      );
      const canvas = document.createElement('canvas');
      canvas.className = 'bg-background/12 block rounded-sm';
      const sharp = Math.min(devicePixelRatio || 1, 2);
      [canvas.width, canvas.height] = [WIDTH * sharp, HEIGHT * sharp];
      [canvas.style.width, canvas.style.height] = [`${WIDTH}px`, `${HEIGHT}px`];
      row.append(head, canvas);
      box.append(row);
      return canvas;
    });
    const start = performance.now();
    const step = (time: number): void => {
      const now = QUIET.matches ? null : ((time - start) / 1000) % SHOWN;
      canvases.forEach((canvas, i) => draw(canvas, ways.lanes[i], ways, now));
      if (box.isConnected && !QUIET.matches) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
    return box;
  }
}
