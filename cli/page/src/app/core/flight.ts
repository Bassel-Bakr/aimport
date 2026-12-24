// Lets the projectiles of the player fly.

import type { Projectile } from './data';
import { type Vec3, length, plus, scale } from './vectors';

const LONGEST = 10;

/** A projectile in the air. */
export interface Flying {
  /** Where it is. */
  place: Vec3;
  /** Its speed. */
  speed: Vec3;
  /** Seconds since the shot. */
  age: number;
}

/** What ends a flight. */
export interface Landing<T> {
  /** Where it ends. */
  place: Vec3;
  /** What it meets, or nothing for a wall. */
  target: T | null;
}

/** Returns a projectile that leaves a place in a direction of length 1. */
export function launch(kind: Projectile, place: Vec3, way: Vec3): Flying {
  return { place, speed: scale(way, kind.speed), age: 0 };
}

/**
 * Lets all projectiles fly for a time. Returns those that are still in the air, and where the others ended. What
 * one meets on a way of some length comes from outside: a target with its distance, or a wall.
 */
export function fly<T extends { far: number }>(
  kind: Projectile,
  all: Flying[],
  passed: number,
  meet: (from: Vec3, way: Vec3, far: number) => T | 'wall' | null,
): { left: Flying[]; ended: Landing<T>[] } {
  const left: Flying[] = [];
  const ended: Landing<T>[] = [];
  for (const { place, speed, age } of all) {
    const next = plus(speed, [0, 0, -kind.gravity * passed]);
    const step = scale(plus(speed, next), passed / 2);
    const far = length(step);
    const way = scale(step, 1 / Math.max(far, 1e-9));
    const met = far > 0 ? meet(place, way, far) : null;
    if (met) {
      const target = met === 'wall' ? null : met;
      ended.push({ place: plus(place, way, target?.far ?? far), target });
    } else if (age < LONGEST) {
      left.push({ place: plus(place, step), speed: next, age: age + passed });
    }
  }
  return { left, ended };
}
