// Points and ways in space. Lengths are in centimetres, x leads ahead, y to the right and z up.

/** A point or a way. */
export type Vec3 = [number, number, number];

/** A colour with its opacity, each part from 0 to 1. */
export type Colour = [number, number, number, number];

/** Where a camera looks, in radians. */
export interface Eye {
  /** Turn to the right. */
  yaw: number;
  /** Turn up. */
  pitch: number;
  /** Turn to its right side, if there is any. */
  roll?: number;
}

/** A line from a point into one direction. */
export interface Ray {
  /** Where it begins. */
  from: Vec3;
  /** Its direction, which is 1 long. */
  way: Vec3;
}

/** Goes from a point along a way, once or as often as wanted. */
export const plus = (a: Vec3, b: Vec3, times = 1): Vec3 => [
  a[0] + b[0] * times,
  a[1] + b[1] * times,
  a[2] + b[2] * times,
];

/** Returns the way from the second point to the first one. */
export const minus = (a: Vec3, b: Vec3): Vec3 => plus(a, b, -1);

/** Makes a way longer or shorter. */
export const scale = (a: Vec3, by: number): Vec3 => [a[0] * by, a[1] * by, a[2] * by];

/** Returns the scalar product. */
export const dot = (a: Vec3, b: Vec3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** Returns the cross product. */
export const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];

/** Returns the length of a way. */
export const length = (a: Vec3): number => Math.hypot(...a);

/** Changes each number of a point. */
export const each = (a: Vec3, change: (value: number, axis: number) => number): Vec3 => [
  change(a[0], 0),
  change(a[1], 1),
  change(a[2], 2),
];

/** Returns a vector with a value on one axis and the others on the axes that are left. */
export function insert(axis: number, value: number, [a, b]: [number, number]): Vec3 {
  if (axis === 0) return [value, a, b];
  return axis === 1 ? [a, value, b] : [a, b, value];
}

/** Keeps a number between two limits. */
export const clamp = (value: number, low: number, high: number): number =>
  Math.max(low, Math.min(high, value));

/** Returns where a camera looks, what is on its right and what is above it. */
export function axes({ yaw, pitch, roll = 0 }: Eye): [Vec3, Vec3, Vec3] {
  const ahead: Vec3 = [
    Math.cos(pitch) * Math.cos(yaw),
    Math.cos(pitch) * Math.sin(yaw),
    Math.sin(pitch),
  ];
  const right: Vec3 = [-Math.sin(yaw), Math.cos(yaw), 0];
  const up = cross(ahead, right);
  if (!roll) return [ahead, right, up];
  const [level, tilt] = [Math.cos(roll), Math.sin(roll)];
  return [ahead, plus(scale(right, level), up, -tilt), plus(scale(up, level), right, tilt)];
}

/** Returns the axes of something with a turn in degrees: roll, pitch and yaw. */
export function axesOf(turn: Vec3): [Vec3, Vec3, Vec3] {
  const [roll, pitch, yaw] = turn.map((degrees) => (degrees * Math.PI) / 180);
  return axes({ yaw, pitch, roll });
}

/** Returns the axes of something that a quaternion has turned, whose part without an axis is the last one. It can have any length but 0. */
export function axesBy([x, y, z, w]: readonly number[]): [Vec3, Vec3, Vec3] {
  const axis: Vec3 = [x, y, z];
  const twice = 2 / (dot(axis, axis) + w * w);
  const turn = (way: Vec3): Vec3 => {
    const side = cross(axis, way);
    return plus(plus(way, side, twice * w), cross(axis, side), twice);
  };
  return [turn([1, 0, 0]), turn([0, 1, 0]), turn([0, 0, 1])];
}

/** Returns the turn in degrees of something with these axes: roll, pitch and yaw. */
export function turnOf([ahead, right]: [Vec3, Vec3, Vec3]): Vec3 {
  const eye = eyeOf(ahead);
  const [, level, up] = axes(eye);
  const roll = Math.atan2(-dot(right, up), dot(right, level));
  return each([roll, eye.pitch, eye.yaw], (angle) => (angle * 180) / Math.PI);
}

/** Returns the camera that is turned by some degrees: to the right, up and to its right side. */
export const eyeAt = ([yaw, pitch, roll]: Vec3): Eye => ({
  yaw: (yaw * Math.PI) / 180,
  pitch: (pitch * Math.PI) / 180,
  roll: (roll * Math.PI) / 180,
});

/** Returns the camera that looks along a way. */
export const eyeOf = (way: Vec3): Eye => ({
  yaw: Math.atan2(way[1], way[0]),
  pitch: Math.asin(clamp(way[2], -1, 1)),
});
