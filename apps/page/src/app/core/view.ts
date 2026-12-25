// Draws a scene with WebGL.

import type { Cast, Scene, Size, Thing, ThingKind } from './data';
import { JUMP, PARTS, between, momentOf, sized } from './tracks';
import {
  type Colour,
  type Eye,
  type Ray,
  type Vec3,
  axes,
  clamp,
  cross,
  dot,
  insert,
  length,
  minus,
  plus,
  scale,
} from './vectors';

const VERTEX = `#version 300 es
in vec3 place;
in vec3 normal;
in vec4 colour;
uniform mat4 view;
uniform vec3 move;
uniform vec3 size;
out vec3 at;
out vec3 up;
out vec4 tint;
void main() {
  at = place * size + move;
  up = normal / size;
  tint = colour;
  gl_Position = view * vec4(at, 1.0);
}`;

const FRAGMENT = `#version 300 es
precision highp float;
in vec3 at;
in vec3 up;
in vec4 tint;
uniform vec4 paint;
uniform vec3 eye;
uniform float highest;
uniform float grid;
uniform float light;
out vec4 result;
void main() {
  if (at.z > highest) discard;
  vec4 base = tint * paint;
  vec3 n = normalize(up);
  if (dot(n, eye - at) < 0.0) n = -n;
  float shade = mix(1.0, 0.5 + 0.3 * abs(n.z) + 0.2 * max(0.0, dot(n, normalize(vec3(-0.6, 0.35, 0.7)))), light);
  vec3 a = abs(n);
  vec2 flatPlace = a.z > a.x && a.z > a.y ? at.xy : a.x > a.y ? at.yz : at.xz;
  vec2 cell = abs(fract(flatPlace / 200.0 - 0.5) - 0.5) * 200.0 / max(fwidth(flatPlace), 0.001);
  float line = 1.0 - min(min(cell.x, cell.y), 1.0);
  float far = length(eye - at);
  shade *= 1.0 - 0.22 * line * grid * exp(-far / 9000.0);
  result = vec4(base.rgb * (tint.a > 1.5 ? 1.0 : shade), min(base.a, 1.0));
}`;

const COLOURS: Record<ThingKind, Colour> = {
  wall: [0.56, 0.61, 0.66, 1],
  scenery: [0.56, 0.61, 0.66, 1],
  glass: [0.6, 0.8, 0.95, 0.25],
  clip: [0.7, 0.5, 0.95, 0.18],
  shots: [0.95, 0.85, 0.4, 0.18],
  hurt: [0.95, 0.3, 0.25, 0.3],
  move: [0.35, 0.6, 1, 0.3],
  throw: [0.3, 0.9, 0.7, 0.3],
};
const BOT: Colour = [1, 0.62, 0.2, 1];
const GLOW: Colour = [1, 0.95, 0.8, 1];
const HEAD: Colour = [1, 0.36, 0.3, 1];
const HELPER: Colour = [0.4, 0.65, 1, 0.45];
const TRAIL_COLOUR: Colour = [1, 0.85, 0.5, 1];
const WHITE: Colour = [1, 1, 1, 1];
/** The opacity of what has the same colour in any light. */
const GLOWS = 2;
const FAR = 200000;
const NEAR = 10;
const TRAIL = 1.5;
const CIRCLE = 28;
const RINGS = 14;
const NUMBERS = 10;

/** Triangles or lines on the graphics card. */
interface Mesh {
  /** How its numbers are read. */
  array: WebGLVertexArrayObject;
  /** Its numbers. */
  buffer: WebGLBuffer;
  /** Its count of corners. */
  count: number;
}

/** How a mesh is drawn. */
interface Look {
  /** Where it is. */
  move?: Vec3;
  /** By how much it is stretched. */
  size?: Vec3;
  /** The colour by which its own ones are multiplied. */
  paint?: Colour;
  /** Whether it has the lines of the grid: 0 or 1. */
  grid?: number;
  /** Whether it has light and shadow: 0 or 1. */
  light?: number;
  /** What its corners make, if these are not triangles. */
  mode?: number;
}

/** A bot in a picture. */
export interface Shown {
  /** Its kind. */
  kind: number;
  /** Where it is. */
  place: Vec3;
  /** How wide and how high it is, as multiples of what its kind is. */
  size: Size;
  /** The share of its health that is left. */
  share?: number;
  /** Whether it has just been hit. */
  glow?: boolean;
}

/** A ball that marks something. */
export interface Ball {
  /** Where it is. */
  place: Vec3;
  /** Its radius. */
  radius: number;
  /** Its colour. */
  paint: Colour;
}

/** Lines and balls. */
export interface Marking {
  /** The corners of all lines, as numbers of a mesh. */
  lines: number[];
  /** The balls. */
  balls: Ball[];
}

/** What a picture shows besides its scene. */
export interface Marks extends Marking {
  /** What is on top of everything. */
  top: Marking;
}

/** What a picture shows. */
export interface Picture {
  /** The bots. */
  bots: Shown[];
  /** The field of view of a 16:9 screen from left to right, in degrees. */
  field: number;
  /** Whether invisible walls are drawn. */
  clips?: boolean;
  /** The time until which bots have trails, if they have any. */
  trails?: number;
  /** The height above which nothing is drawn. */
  highest?: number | null;
  /** What it shows besides the scene. */
  marks?: Marks | null;
}

/** The camera of the last picture. */
export interface Last {
  /** Where it was. */
  place: Vec3;
  /** Where it looked. */
  camera: Eye;
  /** Its field of view. */
  field: number;
  /** The height above which nothing was drawn. */
  highest: number | null;
}

/** Returns where the settings of the program are. */
function places(gl: WebGL2RenderingContext, program: WebGLProgram) {
  const at = (name: string) => gl.getUniformLocation(program, name);
  return {
    view: at('view'),
    move: at('move'),
    size: at('size'),
    paint: at('paint'),
    eye: at('eye'),
    highest: at('highest'),
    grid: at('grid'),
    light: at('light'),
  };
}

/** Returns the matrix of a camera at a place. */
function matrix(place: Vec3, camera: Eye, aspect: number, field: number): Float32Array {
  const [ahead, right, up] = axes(camera);
  const tall = 16 / 9 / Math.tan((field * Math.PI) / 360);
  const depth = [(FAR + NEAR) / (FAR - NEAR), (-2 * FAR * NEAR) / (FAR - NEAR)];
  const rows = [scale(right, tall / aspect), scale(up, tall), scale(ahead, depth[0]), ahead];
  const last = [0, 0, depth[1], 0];
  const all = rows.map((row, i) => [...row, last[i] - dot(row, place)]);
  return new Float32Array([0, 1, 2, 3].flatMap((column) => all.map((row) => row[column])));
}

/** Adds the triangles of flat sides to a list of numbers. */
function addSides(list: number[], sides: Vec3[][], colour: Colour): void {
  for (const side of sides) {
    for (let i = 2; i < side.length; i++) {
      const normal = cross(minus(side[i - 1], side[0]), minus(side[i], side[0]));
      for (const corner of [side[0], side[i - 1], side[i]])
        list.push(...corner, ...normal, ...colour);
    }
  }
}

/** Adds a line to a list of numbers. */
export function addLine(list: number[], from: Vec3, to: Vec3, colour: Colour): void {
  for (const point of [from, to]) list.push(...point, 0, 0, 1, ...colour);
}

/** Returns the colour of a bot that has a share of its health left. */
function tired(share: number): Colour {
  const light = 0.45 + 0.55 * clamp(share, 0, 1);
  return [BOT[0] * light, BOT[1] * light, BOT[2] * light, 1];
}

/** Returns the colour of something. Things of another size are a little lighter or darker, so that they stand out. */
function colourOf({ kind, sides, colour }: Thing): Colour {
  if (colour) return [colour[0] / 255, colour[1] / 255, colour[2] / 255, GLOWS];
  const corners = sides.flat();
  const wave = [0, 1, 2].reduce((sum, axis) => {
    const values = corners.map((corner) => corner[axis]);
    const [low, high] = values.reduce(([l, h], v) => [Math.min(l, v), Math.max(h, v)], [1e9, -1e9]);
    return sum + Math.log(Math.max(high - low, 0) + 20) * (2 + axis);
  }, 0);
  const factor = 1 + 0.16 * Math.sin(wave);
  const [r, g, b, a] = COLOURS[kind];
  return [r * factor, g * factor, b * factor, a];
}

/** Returns a point of a circle around the upright axis, from its radius, its height and its number. */
function rim([radius, height]: [number, number], i: number): Vec3 {
  const angle = (2 * Math.PI * i) / CIRCLE;
  return [radius * Math.cos(angle), radius * Math.sin(angle), height];
}

/** Returns a round body from its outline, which has pairs of a radius and a height. */
function round(outline: [number, number][]): Vec3[][] {
  const sides: Vec3[][] = [];
  for (let i = 0; i < CIRCLE; i++) {
    for (let j = 1; j < outline.length; j++) {
      const quad = [
        rim(outline[j - 1], i),
        rim(outline[j - 1], i + 1),
        rim(outline[j], i + 1),
        rim(outline[j], i),
      ];
      sides.push(quad.filter((p, k) => length(minus(p, quad[(k + 1) % 4])) > 3e-5));
    }
  }
  return sides;
}

/** Returns the sides of a box. */
function boxSides(): Vec3[][] {
  const corners: [number, number][] = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ];
  const side = (axis: number, end: number) => corners.map((corner) => insert(axis, end, corner));
  return [0, 1, 2].flatMap((axis) => [side(axis, -1), side(axis, 1)]);
}

const SHAPES: Record<Cast['shape'], Vec3[][]> = {
  sphere: round(
    Array.from({ length: RINGS + 1 }, (_, i) => [
      Math.sin((Math.PI * i) / RINGS),
      -Math.cos((Math.PI * i) / RINGS),
    ]),
  ),
  cylinder: round([
    [0, -1],
    [1, -1],
    [1, 1],
    [0, 1],
  ]),
  box: boxSides(),
};

/** Returns where the bot with a number is at a time, and which kind it is, or nothing. */
export function placeAt(scene: Scene, slot: number, time: number): Shown | null {
  const track = scene.tracks[slot];
  const count = track.length / PARTS;
  const exact = Math.min(time * scene.rate, count - 1);
  const index = Math.floor(exact);
  if (index < 0 || track[PARTS * index] < 0) return null;
  const read = (i: number) => momentOf(track, i);
  const from = read(index);
  const next = Math.min(index + 1, count - 1);
  const to = track[PARTS * next] === track[PARTS * index] ? read(next) : from;
  const way = minus(to.place, from.place);
  const part = length(way) > JUMP ? 0 : exact - index;
  return { ...from, place: plus(from.place, way, part), size: between(from.size, to.size, part) };
}

/** Returns something that the browser should have made. */
function made<T>(thing: T | null, name: string): T {
  if (!thing) throw new Error(`This browser cannot draw in 3D (${name} is missing).`);
  return thing;
}

/** Builds the program that draws everything. */
function link(gl: WebGL2RenderingContext): WebGLProgram {
  const program = made(gl.createProgram(), 'a program');
  const sources = [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, FRAGMENT],
  ] as const;
  for (const [kind, source] of sources) {
    const shader = made(gl.createShader(kind), 'a shader');
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      throw new Error(gl.getShaderInfoLog(shader) ?? 'a shader does not work');
    }
    gl.attachShader(program, shader);
  }
  ['place', 'normal', 'colour'].forEach((name, i) => gl.bindAttribLocation(program, i, name));
  gl.linkProgram(program);
  gl.useProgram(program);
  return program;
}

/** A canvas that shows a scene. */
export class View {
  /** What draws. */
  private readonly gl: WebGL2RenderingContext;
  /** Where the settings of the program are. */
  private readonly at: ReturnType<typeof places>;
  /** The shapes of bots, 1 large. */
  private readonly shapes: Record<Cast['shape'], Mesh>;
  /** Lines that change with each picture. */
  private readonly lines: Mesh;
  /** The map. */
  private map: Record<'solid' | 'clear' | 'hidden', Mesh> | null = null;
  /** The triangles that stop shots, each as a corner and two edges. */
  private walls: [Vec3, Vec3, Vec3][] = [];
  /** The scene. */
  private scene: Scene | null = null;
  /** The camera of the last picture. */
  last: Last | null = null;

  /** Prepares a canvas. */
  constructor(readonly canvas: HTMLCanvasElement) {
    const context = canvas.getContext('webgl2', {
      antialias: true,
      powerPreference: 'high-performance',
    });
    const gl = (this.gl = made(context, 'WebGL 2'));
    const program = link(gl);
    this.at = places(gl, program);
    const shape = (sides: Vec3[][]) => {
      const list: number[] = [];
      addSides(list, sides, WHITE);
      return this.mesh(list);
    };
    this.shapes = {
      sphere: shape(SHAPES.sphere),
      cylinder: shape(SHAPES.cylinder),
      box: shape(SHAPES.box),
    };
    this.lines = this.mesh([]);
    gl.enable(gl.DEPTH_TEST);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** Makes a mesh from numbers: a point, a direction of the light and a colour for each corner. */
  private mesh(list: number[]): Mesh {
    const { gl } = this;
    const array = made(gl.createVertexArray(), 'an array');
    const buffer = made(gl.createBuffer(), 'a buffer');
    gl.bindVertexArray(array);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    [
      [3, 0],
      [3, 12],
      [4, 24],
    ].forEach(([size, start], i) => {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, size, gl.FLOAT, false, 4 * NUMBERS, start);
    });
    const mesh = { array, buffer, count: 0 };
    this.refill(mesh, list);
    return mesh;
  }

  /** Gives a mesh other numbers. */
  private refill(mesh: Mesh, list: number[]): void {
    const { gl } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(list), gl.DYNAMIC_DRAW);
    mesh.count = list.length / NUMBERS;
  }

  /** Takes a scene. */
  load(scene: Scene): void {
    for (const { array, buffer } of Object.values(this.map ?? {})) {
      this.gl.deleteBuffer(buffer);
      this.gl.deleteVertexArray(array);
    }
    this.scene = scene;
    const stopping = scene.solids.filter(({ kind }) => ['wall', 'glass', 'shots'].includes(kind));
    this.walls = stopping
      .flatMap(({ sides }) => sides)
      .flatMap((side) =>
        side
          .slice(2)
          .map((corner, i): [Vec3, Vec3, Vec3] => [
            side[0],
            minus(side[i + 1], side[0]),
            minus(corner, side[0]),
          ]),
      );
    const lists = { solid: [] as number[], clear: [] as number[], hidden: [] as number[] };
    for (const thing of [...scene.solids, ...scene.zones]) {
      const isHidden = thing.kind === 'clip' || thing.kind === 'shots';
      const list = isHidden ? lists.hidden : COLOURS[thing.kind][3] < 1 ? lists.clear : lists.solid;
      addSides(list, thing.sides, colourOf(thing));
    }
    this.map = {
      solid: this.mesh(lists.solid),
      clear: this.mesh(lists.clear),
      hidden: this.mesh(lists.hidden),
    };
  }

  /** Tells whether a wall stops a shot before it has flown so far. */
  blocks(from: Vec3, way: Vec3, far: number): boolean {
    return this.walls.some(([corner, one, other]) => {
      const p = cross(way, other);
      const size = dot(one, p);
      if (Math.abs(size) < 1e-9) return false;
      const to = minus(from, corner);
      const u = dot(to, p) / size;
      if (u < 0 || u > 1) return false;
      const q = cross(to, one);
      const v = dot(way, q) / size;
      if (v < 0 || u + v > 1) return false;
      const reach = dot(other, q) / size;
      return reach > 0.01 && reach < far;
    });
  }

  /** Draws a mesh somewhere. */
  private put(mesh: Mesh, look: Look = {}): void {
    if (!mesh.count) return;
    const { gl, at } = this;
    gl.uniform3fv(at.move, look.move ?? [0, 0, 0]);
    gl.uniform3fv(at.size, look.size ?? [1, 1, 1]);
    gl.uniform4fv(at.paint, look.paint ?? WHITE);
    gl.uniform1f(at.grid, look.grid ?? 0);
    gl.uniform1f(at.light, look.light ?? 1);
    gl.bindVertexArray(mesh.array);
    gl.drawArrays(look.mode ?? gl.TRIANGLES, 0, mesh.count);
  }

  /** Returns the length of a pixel at a distance of 1. */
  pixel(): number {
    const half = Math.tan(((this.last?.field ?? 90) * Math.PI) / 360);
    return (2 * half * 9) / 16 / Math.max(1, this.canvas.clientHeight);
  }

  /** Returns the ray through a point of the last picture, which is a share of its width and height. */
  ray(x: number, y: number): Ray | null {
    if (!this.last) return null;
    const { place, camera, field } = this.last;
    const { clientWidth, clientHeight } = this.canvas;
    const [ahead, right, up] = axes(camera);
    const half = (Math.tan((field * Math.PI) / 360) * 9) / 16;
    const wide = ((2 * x - 1) * half * clientWidth) / Math.max(1, clientHeight);
    const way = plus(plus(ahead, right, wide), up, (1 - 2 * y) * half);
    return { from: place, way: scale(way, 1 / length(way)) };
  }

  /** Draws everything with some bots. The camera is at a place of this scene. */
  draw(place: Vec3, camera: Eye, picture: Picture): void {
    const { gl, canvas, scene, at, map } = this;
    const { bots, field, clips, trails, highest = null, marks } = picture;
    this.last = { place, camera: { ...camera }, field, highest };
    const sharp = Math.min(window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.round(canvas.clientWidth * sharp));
    const height = Math.max(1, Math.round(canvas.clientHeight * sharp));
    if (canvas.width !== width || canvas.height !== height)
      Object.assign(canvas, { width, height });
    gl.viewport(0, 0, width, height);
    gl.clearColor(0.05, 0.05, 0.05, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (!scene || !map) return;
    gl.uniformMatrix4fv(at.view, false, matrix(place, camera, width / height, field));
    gl.uniform3fv(at.eye, place);
    gl.uniform1f(at.highest, highest ?? 1e9);
    gl.disable(gl.BLEND);
    gl.depthMask(true);
    this.put(map.solid, { grid: 1 });
    const isHelper = (bot: Shown) => scene.bots[bot.kind].is_helper;
    for (const bot of bots) {
      if (!isHelper(bot)) this.putBot(scene, bot, bot.glow ? GLOW : tired(bot.share ?? 1));
    }
    if (trails !== undefined) this.putTrails(scene, trails);
    if (marks) this.putMarks(marks, false);
    gl.enable(gl.BLEND);
    gl.depthMask(false);
    bots.filter(isHelper).forEach((bot) => this.putBot(scene, bot, HELPER));
    this.put(map.clear);
    if (clips) this.put(map.hidden);
    gl.depthMask(true);
    if (marks) this.putMarks(marks.top, true);
  }

  /** Draws lines and balls, on top of everything if wanted. */
  private putMarks({ lines, balls }: Marking, isTop: boolean): void {
    const { gl } = this;
    if (isTop) gl.disable(gl.DEPTH_TEST);
    this.refill(this.lines, lines);
    this.put(this.lines, { light: 0, mode: gl.LINES });
    for (const { place, radius, paint } of balls) {
      this.put(this.shapes.sphere, { move: place, size: [radius, radius, radius], paint });
    }
    gl.enable(gl.DEPTH_TEST);
  }

  /** Draws a bot. */
  private putBot(scene: Scene, { kind, place, size }: Shown, paint: Colour): void {
    const { shape, radius, height, head } = sized(scene.bots[kind], size);
    const wide = Math.max(radius, 3);
    this.put(this.shapes[shape], {
      move: place,
      size: [wide, wide, Math.max(height / 2, 3)],
      paint,
    });
    if (!head) return;
    const [ball, above] = head;
    this.put(this.shapes.sphere, {
      move: plus(place, [0, 0, above]),
      size: [ball, ball, ball],
      paint: HEAD,
    });
  }

  /** Draws where the bots have just been. */
  private putTrails(scene: Scene, time: number): void {
    const list: number[] = [];
    scene.tracks.forEach((_, slot) => {
      let last: Vec3 | null = null;
      for (let i = Math.round(TRAIL * scene.rate); i >= 0; i--) {
        const now = time - i / scene.rate;
        const bot = now >= 0 ? placeAt(scene, slot, now) : null;
        const next: Vec3 | null = bot && !scene.bots[bot.kind].is_helper ? bot.place : null;
        if (last && next && length(minus(last, next)) < JUMP)
          addLine(list, last, next, TRAIL_COLOUR);
        last = next;
      }
    });
    this.refill(this.lines, list);
    this.put(this.lines, { light: 0, mode: this.gl.LINES });
  }
}
