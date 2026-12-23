// Finds what the mouse points at in the map of a copy.

import type { Item } from './data';
import { type Ray, type Vec3, dot, minus } from './vectors';

/** Something that a ray meets. */
export interface Met {
  /** The item, or nothing. */
  item: Item | null;
  /** How far away it is. */
  far: number;
}

/** Returns how far away a ray meets the box of an item, or nothing. Nothing closer than the least distance counts. */
export function meet(
  { middle, size, axes }: Item,
  { from, way }: Ray,
  least: number,
): number | null {
  const to = minus(middle, from);
  let near = -Infinity;
  let far = Infinity;
  for (const axis of [0, 1, 2]) {
    const start = dot(axes[axis], to);
    const speed = dot(axes[axis], way);
    const half = Math.max(size[axis] / 2, 2);
    if (Math.abs(speed) < 1e-9) {
      if (Math.abs(start) > half) return null;
      continue;
    }
    const [one, other] = [(start - half) / speed, (start + half) / speed];
    near = Math.max(near, Math.min(one, other));
    far = Math.min(far, Math.max(one, other));
  }
  if (near > far || far < least) return null;
  if (near >= least) return near;
  return least > 0 ? least : null;
}

/** Returns the first item that a ray meets. Nothing above the highest height counts. */
export function pick(items: Item[], ray: Ray, highest: number | null): Met {
  const isCut = highest !== null && ray.way[2] < 0;
  const least = isCut ? Math.max(0, (highest - ray.from[2]) / ray.way[2]) : 0;
  let best: Met = { item: null, far: Infinity };
  for (const item of items) {
    const far = meet(item, ray, least);
    if (far !== null && far < best.far) best = { item, far };
  }
  return best;
}

/** Returns a corner of an item, or the middle of an edge or a side. Each sign says which end of an axis it is at. */
export const cornerOf = (
  { middle, size, axes }: Pick<Item, 'middle' | 'size' | 'axes'>,
  signs: Vec3,
): Vec3 =>
  [0, 1, 2].reduce<Vec3>((point, axis) => {
    const step = (signs[axis] * size[axis]) / 2;
    const way = axes[axis];
    return [point[0] + way[0] * step, point[1] + way[1] * step, point[2] + way[2] * step];
  }, middle);
