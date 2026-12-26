// Moves and stretches the chosen item with the mouse.

import { Service, inject } from '@angular/core';

import type { Item } from '../core/data';
import { type Figure, outlineOf, placedAt, spotsOf } from '../core/figure';
import { cornerOf, meet, pick } from '../core/picking';
import {
  type Colour,
  type Ray,
  type Vec3,
  axes,
  dot,
  each,
  insert,
  length,
  minus,
  plus,
  scale,
} from '../core/vectors';
import { type Marks, addLine } from '../core/view';
import { Builder, type Dragged, snap } from './builder';
import { Pictures } from './pictures';

const CLICK = 4;
const STEEP = 0.3;
const MOST_MARKS = 400;
const SHAFT = 70;
const CLOSE = 50;
const SMALLEST = 10;
const CORNERS: [number, number][] = [
  [-1, -1],
  [-1, 1],
  [1, -1],
  [1, 1],
];
const CHOSEN: Colour = [0.5, 0.8, 1, 1];
const LINE: Colour = [0.35, 1, 0.55, 0.8];
const AXES: Colour[] = [
  [1, 0.4, 0.35, 1],
  [0.4, 0.9, 0.45, 1],
  [0.45, 0.65, 1, 1],
];
const FAINT = 0.3;
const COLOURS: Partial<Record<Item['kind'], Colour>> = {
  spawn: [0.35, 1, 0.55, 1],
  mark: [0.75, 0.75, 0.8, 1],
};

/** A ball at a side of the chosen item, which stretches it. */
interface Handle {
  /** The axis of the item. */
  axis: number;
  /** The direction away from the item. */
  way: Vec3;
  /** Where it is. */
  place: Vec3;
  /** Its radius. */
  radius: number;
}

/** What the mouse holds. */
interface Drag {
  /** Where the mouse was at first. */
  start: PointerEvent;
  /** The item as it was. */
  item: Item;
  /** The handle, or nothing if the item itself is held. */
  handle: Handle | null;
  /** The point of the item where the mouse was. */
  point: Vec3;
  /** How far away that is. */
  far: number;
}

/** Returns a colour through which somebody sees more. */
const faded = ([red, green, blue]: Colour): Colour => [red, green, blue, FAINT];

/** Draws the edges of the box around an item, with its size and its turn. */
function addBox(lines: Marks['lines'], item: Item, paint: Colour): void {
  for (const axis of [0, 1, 2]) {
    for (const corner of CORNERS) {
      const end = (sign: number) => cornerOf(item, insert(axis, sign, corner));
      addLine(lines, end(-1), end(1), paint);
    }
  }
}

/** Does what the mouse does in the picture of the copy. */
@Service()
export class Grip {
  /** The copy. */
  private readonly builder = inject(Builder);
  /** The pictures. */
  private readonly pictures = inject(Pictures);
  /** The begin of a click or a drag, with the item there. */
  private press: { start: PointerEvent; item: Item | null } | null = null;
  /** What the mouse holds. */
  private drag: Drag | null = null;

  /** Returns the ray under the mouse. */
  private ray(event: PointerEvent): Ray | null {
    const [view] = this.pictures.views;
    const box = view.canvas.getBoundingClientRect();
    return view.ray((event.clientX - box.left) / box.width, (event.clientY - box.top) / box.height);
  }

  /** Returns the handles at the sides of what is chosen. A flat shape with points has none for its depth. */
  private handles(): Handle[] {
    const chosen = this.builder.held();
    const eye = this.pictures.views[0]?.last?.place;
    if (!chosen?.can_size || !eye) return [];
    const sides = [0, 1, 2].filter((axis) => !this.builder.formed() || chosen.size[axis] > 0);
    return sides.flatMap((axis) =>
      [1, -1].map((sign) => {
        const way = scale(chosen.axes[axis], sign);
        const place = plus(chosen.middle, way, chosen.size[axis] / 2);
        return { axis, way, place, radius: 0.014 * length(minus(place, eye)) };
      }),
    );
  }

  /** Begins to drag the chosen item or one of its handles, if the mouse is there. */
  down(event: PointerEvent, showsHidden: boolean): boolean {
    const { builder } = this;
    const sheet = builder.sheet();
    const ray = this.ray(event);
    if (!builder.isOn() || event.button !== 0 || !sheet || !ray || builder.isStale) return false;
    const handle = this.handles().find(({ place, radius }) => {
      const to = minus(place, ray.from);
      const along = dot(to, ray.way);
      return along > 0 && length(minus(to, scale(ray.way, along))) < radius * 1.6;
    });
    const seen = sheet.items.filter((item) => showsHidden || !item.is_hidden);
    const met = pick(seen, ray, this.pictures.views[0].last?.highest ?? null);
    const chosen = builder.held();
    const formed = builder.formed();
    const flat = formed && chosen ? meet(chosen, ray, 0) : null;
    const isOwn = !!formed && met.item?.change === formed.change;
    const isHeld = formed
      ? isOwn || (flat !== null && flat < met.far)
      : met.item?.id === chosen?.id;
    this.press = { start: event, item: met.item };
    this.drag = null;
    if (chosen && (handle || isHeld)) {
      const far = flat ?? met.far;
      const point = plus(ray.from, ray.way, far);
      this.drag = { start: event, item: chosen, handle: handle ?? null, point, far };
    }
    return Boolean(this.drag);
  }

  /** Goes on dragging. Returns whether there is something to drag. */
  move(event: PointerEvent): boolean {
    if (!this.drag) return false;
    const { start, handle } = this.drag;
    const { dragged } = this.builder;
    const way = Math.hypot(event.clientX - start.clientX, event.clientY - start.clientY);
    if (way < CLICK && !dragged()) return true;
    const ray = this.ray(event);
    if (!ray) return true;
    const next = handle
      ? this.stretched(this.drag, handle, ray, event.altKey)
      : { middle: this.moved(this.drag, ray, event) };
    if (next) dragged.set(next);
    return true;
  }

  /** Returns where the mouse has moved the item. */
  private moved({ start, item, point, far }: Drag, ray: Ray, event: PointerEvent): Vec3 {
    const pixel = far * this.pictures.views[0].pixel();
    let step: Vec3 = [0, 0, 0];
    if (event.shiftKey) {
      step = [0, 0, (start.clientY - event.clientY) * pixel];
    } else if (Math.abs(ray.way[2]) > STEEP) {
      const reach = (point[2] - ray.from[2]) / ray.way[2];
      if (reach > 0) step = minus(plus(ray.from, ray.way, reach), point);
    } else {
      const [, right] = axes(this.pictures.camera);
      step = scale(right, (event.clientX - start.clientX) * pixel);
    }
    return each(item.middle, (value, axis) => {
      const next = value + step[axis];
      return Math.abs(step[axis]) < 1e-6 || event.altKey ? next : snap(next);
    });
  }

  /** Returns how the mouse has stretched the item. The other side stays where it is. */
  private stretched(
    { item }: Drag,
    handle: Handle,
    { from, way }: Ray,
    isFree: boolean,
  ): Dragged | null {
    const to = minus(handle.place, from);
    const slope = dot(handle.way, way);
    const rest = 1 - slope * slope;
    if (rest < 0.01) return null;
    const reach = (slope * dot(way, to) - dot(handle.way, to)) / rest;
    const wanted = item.size[handle.axis] + reach;
    const long = isFree ? Math.max(1, wanted) : Math.max(SMALLEST, snap(wanted));
    const size = each(item.size, (value, axis) => (axis === handle.axis ? long : value));
    const middle = plus(item.middle, handle.way, (long - item.size[handle.axis]) / 2);
    return { size, middle };
  }

  /** Ends a drag or a click. */
  up(event: PointerEvent): void {
    const { press, drag, builder } = this;
    this.press = null;
    this.drag = null;
    if (!builder.isOn() || !press) return;
    const chosen = builder.held();
    const formed = builder.formed();
    if (drag && chosen && builder.dragged()) {
      const isSame = (['middle', 'size'] as const).every(
        (key) => length(minus(chosen[key], drag.item[key])) < 1e-6,
      );
      if (isSame) builder.dragged.set(null);
      else builder.place(chosen);
      return;
    }
    const way = Math.hypot(
      event.clientX - press.start.clientX,
      event.clientY - press.start.clientY,
    );
    const isInside = !!drag && !!formed && press.item?.change !== formed.change;
    if (way < CLICK && !isInside) builder.click(press.item);
  }

  /** Ends the picture of a drag as soon as its result is there. */
  settle(): void {
    if (!this.press) this.builder.dragged.set(null);
  }

  /** Draws the line and the points of a shape, also where somebody drags it. */
  private trace({ balls, top }: Marks, figure: Figure): void {
    const { line, isClosed } = outlineOf(figure);
    const places = placedAt(figure, line);
    places.slice(isClosed ? 0 : 1).forEach((end, i) => {
      const next = isClosed ? places[(i + 1) % places.length] : places[i];
      addLine(top.lines, end, next, LINE);
    });
    for (const place of placedAt(figure, spotsOf(figure))) {
      balls.push({ place, radius: 14, paint: CHOSEN });
    }
  }

  /** Returns what the picture of the copy shows besides the scene. */
  marks(): Marks | null {
    const sheet = this.builder.sheet();
    if (!this.builder.isOn() || !sheet) return null;
    const marks: Marks = { lines: [], balls: [], top: { lines: [], balls: [] } };
    const eye = this.pictures.views[0]?.last?.place;
    const formed = this.builder.formed();
    const isOld = ({ change }: Item): boolean => !!formed && change === formed.change;
    for (const item of sheet.items
      .filter((it) => COLOURS[it.kind] && !(eye && length(minus(it.middle, eye)) < CLOSE))
      .filter((it) => !isOld(it))
      .slice(0, MOST_MARKS)) {
      const { kind, middle, axes: own } = item;
      const paint = COLOURS[kind] ?? CHOSEN;
      marks.balls.push({ place: middle, radius: 14, paint });
      addLine(marks.lines, middle, plus(middle, own[0], SHAFT), paint);
      if (!item.can_size) continue;
      addBox(marks.lines, item, paint);
      addBox(marks.top.lines, item, faded(paint));
    }
    if (formed) this.trace(marks, formed.figure);
    const chosen = this.builder.held();
    if (!chosen) return marks;
    addBox(marks.top.lines, chosen, CHOSEN);
    marks.top.balls = this.handles().map(({ place, radius, axis }) => ({
      place,
      radius,
      paint: AXES[axis],
    }));
    return marks;
  }
}
