// Draws a scene with WebGL. Lengths are in centimetres, x leads ahead, y to the right and z up.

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
  result = vec4(base.rgb * shade, base.a);
}`;

const COLOURS = {
  wall: [0.56, 0.61, 0.66, 1], scenery: [0.56, 0.61, 0.66, 1], glass: [0.6, 0.8, 0.95, 0.25],
  clip: [0.7, 0.5, 0.95, 0.18], shots: [0.95, 0.85, 0.4, 0.18],
  hurt: [0.95, 0.3, 0.25, 0.3], move: [0.35, 0.6, 1, 0.3], throw: [0.3, 0.9, 0.7, 0.3],
};
const BOT = [1, 0.62, 0.2, 1];
const GLOW = [1, 0.95, 0.8, 1];
const HEAD = [1, 0.36, 0.3, 1];
const HELPER = [0.4, 0.65, 1, 0.45];
const FAR = 200000;
const NEAR = 4;
const JUMP = 400;
const TRAIL = 1.5;

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** Returns where a camera looks, what is on its right and what is above it. */
export function axes({ yaw, pitch }) {
  const ahead = [Math.cos(pitch) * Math.cos(yaw), Math.cos(pitch) * Math.sin(yaw), Math.sin(pitch)];
  const right = [-Math.sin(yaw), Math.cos(yaw), 0];
  return [ahead, right, cross(ahead, right)];
}

/** Returns the matrix of a camera at a place. The field of view is that of a 16:9 screen from left to right, in degrees. */
function matrix(place, camera, aspect, field) {
  const [ahead, right, up] = axes(camera);
  const tall = 16 / 9 / Math.tan(field * Math.PI / 360);
  const depth = [(FAR + NEAR) / (FAR - NEAR), -2 * FAR * NEAR / (FAR - NEAR)];
  const rows = [right.map(v => v * tall / aspect), up.map(v => v * tall), ahead.map(v => v * depth[0]), ahead];
  const last = [0, 0, depth[1], 0];
  const all = rows.map((row, i) => [...row, last[i] - dot(row, place)]);
  return new Float32Array([0, 1, 2, 3].flatMap(column => all.map(row => row[column])));
}

/** Adds the triangles of flat sides to a list of numbers. */
function addSides(list, sides, colour) {
  for (const side of sides) {
    for (let i = 2; i < side.length; i++) {
      const normal = cross(sub(side[i - 1], side[0]), sub(side[i], side[0]));
      for (const corner of [side[0], side[i - 1], side[i]]) list.push(...corner, ...normal, ...colour);
    }
  }
}

/** Returns the colour of a bot that has a share of its health left. */
const tired = share => BOT.map((v, i) => i === 3 ? 1 : v * (0.45 + 0.55 * Math.max(0, Math.min(1, share))));

/** Returns the colour of something. Things of another size are a little lighter or darker, so that they stand out. */
function colourOf(kind, sides) {
  const corners = sides.flat();
  const size = [0, 1, 2].map(k => corners.reduce(([low, high], c) => [Math.min(low, c[k]), Math.max(high, c[k])], [1e9, -1e9]));
  const wave = size.reduce((sum, [low, high], k) => sum + Math.log(Math.max(high - low, 0) + 20) * (2 + k), 0);
  const factor = 1 + 0.16 * Math.sin(wave);
  const [r, g, b, a] = COLOURS[kind];
  return [r * factor, g * factor, b * factor, a];
}

/** Returns a round body from its outline, which has pairs of a radius and a height. */
function round(outline) {
  const count = 28, sides = [];
  const at = ([r, z], i) => [r * Math.cos(2 * Math.PI * i / count), r * Math.sin(2 * Math.PI * i / count), z];
  for (let i = 0; i < count; i++) {
    for (let j = 1; j < outline.length; j++) {
      const quad = [at(outline[j - 1], i), at(outline[j - 1], i + 1), at(outline[j], i + 1), at(outline[j], i)];
      sides.push(quad.filter((p, k) => dot(sub(p, quad[(k + 1) % 4]), sub(p, quad[(k + 1) % 4])) > 1e-9));
    }
  }
  return sides;
}

const SHAPES = {
  sphere: round(Array.from({ length: 15 }, (_, i) => [Math.sin(Math.PI * i / 14), -Math.cos(Math.PI * i / 14)])),
  cylinder: round([[0, -1], [1, -1], [1, 1], [0, 1]]),
  box: [0, 1, 2].flatMap(axis => [-1, 1].map(end => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => {
    const point = [a, b];
    point.splice(axis, 0, end);
    return point;
  }))),
};

/** Returns where the bot with a number is at a time, and which kind it is, or nothing. */
export function placeAt(scene, slot, time) {
  const track = scene.tracks[slot], count = track.length / 4;
  const exact = Math.min(time * scene.rate, count - 1), index = Math.floor(exact);
  if (index < 0 || track[4 * index] < 0) return null;
  const read = i => [track[4 * i + 1], track[4 * i + 2], track[4 * i + 3]];
  const from = read(index), next = Math.min(index + 1, count - 1);
  const to = track[4 * next] === track[4 * index] ? read(next) : from;
  const way = sub(to, from), part = Math.hypot(...way) > JUMP ? 0 : exact - index;
  return { kind: track[4 * index], place: from.map((v, i) => v + way[i] * part) };
}

/** A canvas that shows a scene. */
export class View {
  constructor(canvas) {
    this.canvas = canvas;
    const gl = this.gl = canvas.getContext('webgl2', { antialias: true, powerPreference: 'high-performance' });
    if (!gl) throw new Error('This browser cannot draw in 3D (WebGL 2 is missing).');
    const program = this.program = gl.createProgram();
    for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      gl.attachShader(program, shader);
    }
    ['place', 'normal', 'colour'].forEach((name, i) => gl.bindAttribLocation(program, i, name));
    gl.linkProgram(program);
    gl.useProgram(program);
    this.at = Object.fromEntries(['view', 'move', 'size', 'paint', 'eye', 'highest', 'grid', 'light']
      .map(name => [name, gl.getUniformLocation(program, name)]));
    this.shapes = Object.fromEntries(Object.entries(SHAPES).map(([name, sides]) => {
      const list = [];
      addSides(list, sides, [1, 1, 1, 1]);
      return [name, this.mesh(list)];
    }));
    this.trail = this.mesh([]);
    gl.enable(gl.DEPTH_TEST);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** Makes a mesh from numbers. */
  mesh(list) {
    const gl = this.gl, array = gl.createVertexArray(), buffer = gl.createBuffer();
    gl.bindVertexArray(array);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    [[3, 0], [3, 12], [4, 24]].forEach(([size, start], i) => {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, size, gl.FLOAT, false, 40, start);
    });
    const mesh = { array, buffer, count: 0 };
    this.fill(mesh, list);
    return mesh;
  }

  /** Gives a mesh other numbers. */
  fill(mesh, list) {
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(list), gl.DYNAMIC_DRAW);
    mesh.count = list.length / 10;
  }

  /** Takes a scene. */
  load(scene) {
    const gl = this.gl;
    for (const mesh of Object.values(this.meshes ?? {})) {
      gl.deleteBuffer(mesh.buffer);
      gl.deleteVertexArray(mesh.array);
    }
    this.scene = scene;
    const lists = { solid: [], clear: [], hidden: [] };
    const walls = scene.solids.filter(({ kind }) => ['wall', 'glass', 'shots'].includes(kind)).flatMap(({ sides }) => sides);
    this.walls = walls.flatMap(side => side.slice(2).map((corner, i) => [side[0], sub(side[i + 1], side[0]), sub(corner, side[0])]));
    for (const { kind, sides } of [...scene.solids, ...scene.zones]) {
      const list = kind === 'clip' || kind === 'shots' ? lists.hidden : COLOURS[kind][3] < 1 ? lists.clear : lists.solid;
      addSides(list, sides, colourOf(kind, sides));
    }
    this.meshes = Object.fromEntries(Object.entries(lists).map(([name, list]) => [name, this.mesh(list)]));
  }

  /** Tells whether a wall stops a shot before it has flown so far. */
  blocks(from, way, far) {
    return this.walls.some(([corner, one, other]) => {
      const p = cross(way, other), size = dot(one, p);
      if (Math.abs(size) < 1e-9) return false;
      const to = sub(from, corner), u = dot(to, p) / size;
      if (u < 0 || u > 1) return false;
      const q = cross(to, one), v = dot(way, q) / size;
      if (v < 0 || u + v > 1) return false;
      const length = dot(other, q) / size;
      return length > 0.01 && length < far;
    });
  }

  /** Draws a mesh somewhere. */
  put(mesh, { move = [0, 0, 0], size = [1, 1, 1], paint = [1, 1, 1, 1], grid = 0, light = 1, mode } = {}) {
    if (!mesh.count) return;
    const gl = this.gl, at = this.at;
    gl.uniform3fv(at.move, move);
    gl.uniform3fv(at.size, size);
    gl.uniform4fv(at.paint, paint);
    gl.uniform1f(at.grid, grid);
    gl.uniform1f(at.light, light);
    gl.bindVertexArray(mesh.array);
    gl.drawArrays(mode ?? gl.TRIANGLES, 0, mesh.count);
  }

  /** Returns the length of a pixel at a distance of 1. */
  pixel() {
    return 2 * Math.tan(this.last.field * Math.PI / 360) * 9 / 16 / Math.max(1, this.canvas.clientHeight);
  }

  /** Returns the ray through a point of the last picture, which is a share of its width and height. */
  ray(x, y) {
    const { place, camera, field } = this.last, { clientWidth, clientHeight } = this.canvas;
    const [ahead, right, up] = axes(camera), half = Math.tan(field * Math.PI / 360) * 9 / 16;
    const [wide, high] = [(2 * x - 1) * half * clientWidth / Math.max(1, clientHeight), (1 - 2 * y) * half];
    const way = ahead.map((v, i) => v + right[i] * wide + up[i] * high), length = Math.hypot(...way);
    return { from: place, way: way.map(v => v / length) };
  }

  /** Draws lines and balls, on top of everything if wanted. */
  putMarks({ lines, balls }, isTop) {
    const gl = this.gl;
    if (isTop) gl.disable(gl.DEPTH_TEST);
    this.fill(this.trail, lines);
    this.put(this.trail, { light: 0, mode: gl.LINES });
    balls.forEach(({ place, radius, paint }) => this.put(this.shapes.sphere, { move: place, size: Array(3).fill(radius), paint }));
    gl.enable(gl.DEPTH_TEST);
  }

  /** Draws everything with some bots, and marks if there are any. The camera is at a place of this scene. */
  draw(place, camera, { bots, field, clips, trails, highest, marks }) {
    const { gl, canvas, scene, at } = this;
    this.last = { place, camera, field, highest };
    const scale = Math.min(window.devicePixelRatio || 1, 2);
    const [width, height] = [canvas.clientWidth, canvas.clientHeight].map(v => Math.max(1, Math.round(v * scale)));
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    gl.viewport(0, 0, width, height);
    gl.clearColor(0.05, 0.06, 0.07, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (!scene) return;
    gl.uniformMatrix4fv(at.view, false, matrix(place, camera, width / height, field));
    gl.uniform3fv(at.eye, place);
    gl.uniform1f(at.highest, highest ?? 1e9);
    gl.disable(gl.BLEND);
    gl.depthMask(true);
    this.put(this.meshes.solid, { grid: 1 });
    const [helpers, targets] = [true, false].map(is => bots.filter(bot => scene.bots[bot.kind].is_helper === is));
    targets.forEach(bot => this.putBot(bot, bot.glow ? GLOW : tired(bot.share ?? 1)));
    if (trails !== undefined) this.putTrails(trails);
    if (marks) this.putMarks(marks, false);
    gl.enable(gl.BLEND);
    gl.depthMask(false);
    helpers.forEach(bot => this.putBot(bot, HELPER));
    this.put(this.meshes.clear);
    if (clips) this.put(this.meshes.hidden);
    gl.depthMask(true);
    if (marks) this.putMarks(marks.top, true);
  }

  /** Draws a bot. */
  putBot({ kind, place }, paint) {
    const { shape, radius, height, head } = this.scene.bots[kind];
    const least = v => Math.max(v, 3);
    this.put(this.shapes[shape], { move: place, size: [least(radius), least(radius), least(height / 2)], paint });
    if (head) this.put(this.shapes.sphere, { move: [place[0], place[1], place[2] + head[1]], size: Array(3).fill(head[0]), paint: HEAD });
  }

  /** Draws where the bots have just been. */
  putTrails(time) {
    const { scene, gl } = this, steps = Math.round(TRAIL * scene.rate), list = [];
    scene.tracks.forEach((_, slot) => {
      let last = null;
      for (let i = steps; i >= 0; i--) {
        const now = time - i / scene.rate, bot = now >= 0 ? placeAt(scene, slot, now) : null;
        const is_shown = bot && !scene.bots[bot.kind].is_helper;
        if (last && is_shown && Math.hypot(...sub(last, bot.place)) < JUMP) {
          for (const point of [last, bot.place]) list.push(...point, 0, 0, 1, 1, 0.85, 0.5, 1);
        }
        last = is_shown ? bot.place : null;
      }
    });
    this.fill(this.trail, list);
    this.put(this.trail, { light: 0, mode: gl.LINES });
  }
}
