// The page of the app: the list, the camera, the time, the runs, the report and the installation.

import { Builder } from './builder.js';
import { Run } from './run.js';
import { View, axes, placeAt } from './view.js';

const $ = id => document.getElementById(id);
const MOST_LINES = 200;
const TIME = 60;
const MOST_SEEDS = 2 ** 32;
const MOUSE = ['dpi', 'cm', 'field'];
const PATIENCE = 700;
const WALK = 900;
const TURN = 0.0035;
const BEHIND = 450;

const figures = [...document.querySelectorAll('figure')];
const views = figures.map(figure => new View(figure.querySelector('canvas')));
const camera = { mode: 'eyes', offset: [0, 0, 0], yaw: 0, pitch: 0 };
const keys = new Set();
const state = { scenarios: [], game: null, id: null, pair: null, time: 0, plays: true, wanted: 0, asks: false, run: null, results: [null, null] };

/** Makes an element with some text and children. */
function make(tag, text, ...children) {
  const element = document.createElement(tag);
  element.textContent = text;
  element.append(...children);
  return element;
}

/** Says something above the pictures. */
function say(text, isWrong = false) {
  $('status').textContent = text;
  $('status').classList.toggle('is-wrong', isWrong);
}

/** Asks the server for something. */
async function ask(path, options) {
  const answer = await fetch(path, options);
  const data = await answer.json();
  if (data.error) throw new Error(data.error);
  return data;
}

/** Shows the scenarios that match the search. */
function list() {
  const words = $('search').value.toLowerCase().split(/\s+/);
  const found = state.scenarios.filter(({ name, game }) =>
    (!state.game || game === state.game) && words.every(word => name.toLowerCase().includes(word)));
  $('list').replaceChildren(...found.slice(0, MOST_LINES).map(({ id, name, game, is_shared }) => {
    const button = make('button', name, make('small', is_shared ? `${game}, workshop` : game));
    button.setAttribute('aria-current', id === state.id);
    button.addEventListener('click', () => choose(id));
    return make('li', '', button);
  }));
  const rest = found.length - MOST_LINES;
  $('more').textContent = rest > 0 ? `${rest} more. Type a part of the name to find them.` : `${found.length} scenarios`;
}

/** Reads which scenarios there are. */
async function refresh() {
  state.scenarios = await ask('/api/scenarios');
  list();
}

/** Plays a scenario, or the copy of it that somebody edits. */
async function choose(id) {
  const { name } = state.scenarios.find(it => it.id === id);
  const isNew = id !== state.id;
  const number = ++state.wanted;
  state.id = id;
  state.asks = false;
  if (isNew) state.results = [null, null];
  results();
  $('title').textContent = builder.isOn ? builder.name : name;
  $('install').disabled = $('edit').disabled = true;
  figures.forEach(figure => { figure.querySelector('.take').disabled = true; });
  $('install').textContent = 'Install conversion';
  say('Converting and playing. Some scenarios take a few seconds.');
  list();
  try {
    const query = `id=${id}&time=${TIME}&life=${$('life').value}&seed=${seed()}`;
    const pair = await (builder.isOn ? send(`/api/build?${query}`, builder.plan) : ask(`/api/play?${query}`));
    if (number !== state.wanted) return;
    builder.settle();
    state.pair = pair;
    if (!builder.isOn) state.time = 0;
    pair.scenes.forEach((scene, i) => views[i].load(scene));
    document.querySelectorAll('figcaption').forEach((caption, i) => {
      caption.textContent = `${pair.games[i]}${i ? ' (conversion)' : builder.isOn ? ' (your copy)' : ' (original)'}`;
    });
    if (builder.isOn) builder.accept(pair);
    if (isNew) aim('eyes');
    numbers();
    report(pair.report);
    const waits = pair.scenes[0].bots.some(bot => bot.waits) && $('life').value === '0';
    say(`The conversion is called “${pair.names[1]}”.${waits ? ' Its bots wait for the first hit, which they get after a second here.' : ''}`);
    $('install').disabled = $('edit').disabled = false;
    figures.forEach(figure => { figure.querySelector('.take').disabled = false; });
  } catch (error) {
    if (number !== state.wanted) return;
    builder.settle();
    if (builder.isOn) builder.refuse(error.message);
    else say(error.message, true);
    figures.forEach(figure => { figure.querySelector('.take').disabled = !state.pair; });
  }
}

/** Returns the number from which all chance comes. */
function seed() {
  const number = Math.floor(Number($('seed').value));
  return number >= 0 && number < MOST_SEEDS ? number : 1;
}

/** Returns the settings of the mouse and the view, and remembers them. */
function mouse() {
  const values = MOUSE.map(id => [id, $(id).checkValidity() && $(id).value ? Number($(id).value) : Number($(id).defaultValue)]);
  values.forEach(([id, value]) => localStorage.setItem(id, value));
  return Object.fromEntries(values);
}

/** Sends something to the server. */
function send(path, content) {
  return ask(path, { method: 'POST', headers: { 'X-Aimport': '1' }, body: content && JSON.stringify(content) });
}

/** Lets the user play one of the versions. */
async function take(side) {
  const figure = figures[side], [cross, score, ready] = ['.cross', '.score', '.ready'].map(it => figure.querySelector(it));
  figures.forEach(it => { it.querySelector('.take').disabled = true; });
  say('Getting the run ready.');
  let begin;
  try {
    begin = await send(`/api/start?id=${state.id}&side=${side}&seed=${seed()}`, builder.isOn ? builder.plan : undefined);
  } catch (error) {
    figures.forEach(it => { it.querySelector('.take').disabled = false; });
    return say(error.message, true);
  }
  const { id } = state;
  const done = (count, message) => {
    state.run = null;
    figure.classList.remove('is-played');
    [cross, score, ready].forEach(it => { it.hidden = true; });
    figures.forEach(it => { it.querySelector('.take').disabled = false; });
    document.exitPointerLock();
    if (document.fullscreenElement) document.exitFullscreen();
    if (count && id === state.id) state.results[side] = count;
    results();
    say(message ?? 'The run is over. The table shows your last run of each version.', Boolean(message));
  };
  state.run = new Run({ view: views[side], scene: state.pair.scenes[side], begin, ask: send, keys, settings: mouse(), done });
  state.run.side = side;
  figure.classList.add('is-played');
  [cross, score, ready].forEach(it => { it.hidden = false; });
  say('Click into the picture to start.');
}

/** Tells whether something worked soon. Some browsers never answer. */
function works(promise) {
  const late = new Promise(done => setTimeout(done, PATIENCE, false));
  return Promise.race([Promise.resolve(promise).then(() => true, () => false), late]);
}

/** Begins to count the time after a click, with a locked mouse and the whole screen if the browser allows them. */
async function begin(run) {
  const figure = figures[run.side], { canvas } = views[run.side];
  figure.querySelector('.ready').hidden = true;
  const isLocked = await works(canvas.requestPointerLock({ unadjustedMovement: true })) || await works(canvas.requestPointerLock());
  if (isLocked) await works(figure.requestFullscreen());
  else say(`This browser does not hold the mouse, so the view stops turning at the edge of the window. Open ${location.origin} in Chrome or Edge to play.`, true);
  run.start();
}

/** Shows how the run goes. */
function score({ side, count, scene, clock }) {
  const { kills, hits, shots } = count;
  const time = scene.time_limit ? Math.max(0, scene.time_limit - clock) : clock;
  figures[side].querySelector('.score').textContent = `${time.toFixed(1)} s   ${kills} kills   ${shots ? Math.round(100 * hits / shots) : 0}%`;
}

/** Shows the last run of each version. */
function results() {
  const { results: all, pair } = state;
  $('runs').hidden = !all.some(Boolean);
  if ($('runs').hidden) return;
  $('runs').querySelectorAll('thead th').forEach((cell, i) => {
    if (i) cell.textContent = `${pair.games[i - 1]}${i > 1 ? ' (conversion)' : ' (original)'}`;
  });
  const rows = {
    Kills: ({ kills }) => kills,
    Accuracy: ({ hits, shots }) => shots ? `${(100 * hits / shots).toFixed(1)}%` : 'no shots',
    Damage: ({ damage }) => Math.round(damage),
    Time: ({ time }) => `${time.toFixed(1)} s`,
    Deaths: ({ deaths }) => deaths,
  };
  $('runs').querySelector('tbody').replaceChildren(...Object.entries(rows).map(([name, show]) => {
    const head = make('th', name);
    head.scope = 'row';
    return make('tr', '', head, ...all.map(count => make('td', count ? show(count) : 'not played')));
  }));
}

/** Shows how the bots of both versions move. */
function numbers() {
  const rows = state.pair.scenes.map(measure);
  const names = ['Mean speed', 'Distance from the player', 'Height above the eyes'];
  $('numbers').hidden = false;
  $('numbers').querySelectorAll('thead th').forEach((cell, i) => {
    if (i) cell.textContent = state.pair.games[i - 1];
  });
  $('numbers').querySelector('tbody').replaceChildren(...names.map((name, row) => {
    const head = make('th', name);
    head.scope = 'row';
    return make('tr', '', head, ...rows.map(cells => make('td', cells[row])));
  }));
}

/** Measures the targets of a scene. */
function measure({ tracks, bots, eyes, rate }) {
  let way = 0, moments = 0;
  const far = [], high = [];
  for (const track of tracks) {
    for (let i = 0; i < track.length; i += 4) {
      if (track[i] < 0 || bots[track[i]].is_helper) continue;
      const step = [1, 2, 3].map(k => track[i + k]);
      far.push(Math.hypot(step[0] - eyes[0], step[1] - eyes[1], step[2] - eyes[2]));
      high.push(step[2] - eyes[2]);
      const length = i + 4 < track.length && track[i + 4] === track[i]
        ? Math.hypot(...[1, 2, 3].map(k => track[i + 4 + k] - track[i + k])) : Infinity;
      if (length * rate < 20000) {
        way += length;
        moments++;
      }
    }
  }
  const range = list => {
    if (!list.length) return 'no bots';
    list.sort((a, b) => a - b);
    const [low, top] = [0.05, 0.95].map(share => list[Math.floor((list.length - 1) * share)] / 100);
    return `${low.toFixed(1)} to ${top.toFixed(1)} m`;
  };
  return [moments ? `${(way * rate / moments / 100).toFixed(1)} m/s` : 'no bots', range(far), range(high)];
}

/** Shows the report with what is lost first. */
function report(text) {
  const parts = {};
  let part = null;
  for (const line of text.split('\n')) {
    if (/^\S.*:$/.test(line)) parts[line.slice(0, -1)] = part = [];
    else if (/^ {2}\S/.test(line) && part) part.push([line.trim()]);
    else if (/^ {3,}\S/.test(line) && part?.length) part.at(-1).push(line.trim());
  }
  const names = ['Not converted', 'Approximated', 'Converted'].filter(name => parts[name]);
  $('report').replaceChildren(...names.map((name, i) => {
    const lines = parts[name].map(([first, ...reasons]) => make('li', first, ...reasons.map(it => make('small', it))));
    const box = make('details', '', make('summary', `${name} (${lines.length})`), make('ul', '', ...lines));
    box.open = i === 1;
    return box;
  }));
}

/** Puts the camera somewhere. */
function aim(mode) {
  camera.mode = mode;
  document.querySelectorAll('[data-camera]').forEach(button => button.setAttribute('aria-pressed', button.dataset.camera === mode));
  if (!state.pair) return;
  const [scene] = state.pair.scenes;
  const yaw = Math.atan2(scene.ahead[1], scene.ahead[0]);
  Object.assign(camera, { offset: [0, 0, 0], yaw, pitch: Math.asin(Math.max(-1, Math.min(1, scene.ahead[2]))) });
  camera.highest = null;
  if (mode === 'above') {
    const [low, high] = bounds(scene);
    const span = Math.max(high[0] - low[0], high[1] - low[1], 600);
    camera.offset = low.map((v, i) => (v + high[i]) / 2 - scene.eyes[i]);
    camera.offset[2] = high[2] - scene.eyes[2] + 0.85 * span;
    camera.pitch = -Math.PI / 2 + 0.001;
    camera.highest = high[2] - scene.eyes[2] + 150;
  }
}

/** Returns the box around the eyes of the player and all places of targets. */
function bounds({ tracks, bots, eyes }) {
  const low = [...eyes], high = [...eyes];
  for (const track of tracks) {
    for (let i = 0; i < track.length; i += 4) {
      if (track[i] < 0 || bots[track[i]].is_helper) continue;
      for (let k = 0; k < 3; k++) {
        low[k] = Math.min(low[k], track[i + 1 + k]);
        high[k] = Math.max(high[k], track[i + 1 + k]);
      }
    }
  }
  return [low, high];
}

/** Returns the point of a scene from which the camera is measured. */
function base(scene) {
  if (camera.mode !== 'bot') return scene.eyes;
  const slot = scene.tracks.findIndex((_, slot) => {
    const bot = placeAt(scene, slot, state.time);
    return bot && !scene.bots[bot.kind].is_helper;
  });
  if (slot < 0) return scene.last ?? scene.eyes;
  const { place } = placeAt(scene, slot, state.time);
  const [ahead] = axes(camera);
  return scene.last = place.map((v, i) => v - ahead[i] * BEHIND);
}

/** Moves the camera by the keys. */
function walk(time) {
  const [ahead, right] = axes(camera);
  const way = (plus, minus) => keys.has(plus) - keys.has(minus);
  const step = WALK * time * (keys.has('ShiftLeft') || keys.has('ShiftRight') ? 4 : 1);
  const [x, y, z] = [way('KeyW', 'KeyS'), way('KeyD', 'KeyA'), way('KeyE', 'KeyQ')];
  camera.offset = camera.offset.map((v, i) => v + step * (ahead[i] * x + right[i] * y + (i === 2 ? z : 0)));
}

/** Draws the next picture. */
let before = performance.now();
function frame(now) {
  const passed = Math.min(0.1, (now - before) / 1000);
  before = now;
  if (state.run) {
    state.run.frame(passed);
    if (state.run) score(state.run);
  } else if (state.pair) {
    walk(passed);
    if (state.plays) state.time = (state.time + passed * $('speed').value) % TIME;
    $('time').value = state.time;
    $('clock').textContent = `${state.time.toFixed(1)} s`;
    const field = Math.max(40, Math.min(150, Number($('field').value) || 103));
    state.pair.scenes.forEach((scene, i) => {
      const place = base(scene).map((v, k) => v + camera.offset[k]);
      const highest = camera.highest === null ? null : scene.eyes[2] + camera.highest;
      const bots = scene.tracks.map((_, slot) => placeAt(scene, slot, state.time)).filter(Boolean);
      const trails = $('trails').checked ? state.time : undefined;
      const marks = i ? null : builder.marks();
      views[i].draw(place, camera, { bots, field, clips: $('clips').checked, trails, highest, marks });
    });
  }
  requestAnimationFrame(frame);
}

/** Pauses or goes on. */
function toggle() {
  state.plays = !state.plays;
  $('pause').textContent = state.plays ? 'Pause' : 'Continue';
}

/** Installs the conversion. Files that would be replaced need a second click. */
async function install() {
  const { id, asks } = state;
  $('install').disabled = true;
  try {
    const { written, existing, backup } = await send(`/api/install?id=${id}&replace=${asks ? 1 : 0}`);
    if (id !== state.id) return;
    state.asks = existing.length > 0;
    if (state.asks) {
      say(`${existing.length} installed files are different. Press Replace to back them up and replace them.`);
      $('install').textContent = `Replace ${existing.length} files`;
    } else {
      say(`Installed ${written.length} files.${backup ? ` The old ones are in ${backup}.` : ''}`);
      $('install').textContent = 'Install conversion';
    }
  } catch (error) {
    say(error.message, true);
  }
  $('install').disabled = false;
}

const isTyping = ({ target }) => target.matches?.('input:not([type="range"], [type="checkbox"]), select');
addEventListener('keydown', event => {
  if (state.run) {
    event.preventDefault();
    if (event.code === 'Escape') state.run.end();
    else keys.add(event.code);
    return;
  }
  if (!isTyping(event) && builder.type(event)) return;
  if (isTyping(event) || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.code === 'Space' && !event.target.matches('button, input')) {
    event.preventDefault();
    toggle();
  }
  keys.add(event.code);
});
addEventListener('keyup', event => keys.delete(event.code));
addEventListener('blur', () => keys.clear());
document.addEventListener('pointerlockchange', () => {
  if (!document.pointerLockElement && state.run?.isOn) state.run.end();
});
for (const { canvas } of views) {
  canvas.addEventListener('mousedown', event => {
    if (!state.run || event.button !== 0 || views[state.run.side].canvas !== canvas) return;
    if (state.run.isOn) state.run.hold(true);
    else begin(state.run);
  });
  canvas.addEventListener('pointerdown', event => {
    if (state.run) return;
    canvas.setPointerCapture(event.pointerId);
    document.activeElement?.blur();
    if (canvas === views[0].canvas) builder.down(event);
  });
  canvas.addEventListener('pointerup', event => canvas === views[0].canvas && builder.up(event));
  canvas.addEventListener('pointermove', event => {
    if (!event.buttons || state.run) return;
    if (canvas === views[0].canvas && builder.move(event)) return;
    camera.yaw += event.movementX * TURN;
    camera.pitch = Math.max(-1.57, Math.min(1.57, camera.pitch - event.movementY * TURN));
  });
}
addEventListener('mouseup', event => event.button === 0 && state.run?.hold(false));
addEventListener('mousemove', event => state.run?.turn(event.movementX, event.movementY));
$('search').addEventListener('input', list);
$('edit').addEventListener('click', () => {
  builder.start(state.scenarios.find(it => it.id === state.id));
  choose(state.id);
});
$('leave').addEventListener('click', () => {
  builder.close();
  choose(state.id);
});
$('pause').addEventListener('click', toggle);
$('seed').addEventListener('change', () => state.id !== null && choose(state.id));
$('reseed').addEventListener('click', () => {
  $('seed').value = Math.floor(Math.random() * MOST_SEEDS);
  if (state.id !== null) choose(state.id);
});
figures.forEach((figure, side) => figure.querySelector('.take').addEventListener('click', event => {
  event.target.blur();
  take(side);
}));
MOUSE.forEach(id => {
  $(id).value = localStorage.getItem(id) ?? $(id).defaultValue;
  $(id).addEventListener('change', mouse);
});
$('time').addEventListener('input', () => { state.time = Number($('time').value); });
$('life').addEventListener('change', () => state.id !== null && choose(state.id));
$('install').addEventListener('click', install);
document.querySelectorAll('[data-camera]').forEach(button => button.addEventListener('click', () => aim(button.dataset.camera)));

const builder = new Builder({ view: views[0], camera, make, say, send, reload: () => choose(state.id), refresh });
try {
  state.scenarios = await ask('/api/scenarios');
  const games = [null, ...new Set(state.scenarios.map(({ game }) => game))];
  $('games').replaceChildren(...games.map(game => {
    const button = make('button', game ?? 'All');
    button.setAttribute('aria-pressed', game === state.game);
    button.addEventListener('click', () => {
      state.game = game;
      [...$('games').children].forEach(it => it.setAttribute('aria-pressed', it === button));
      list();
    });
    return button;
  }));
  list();
} catch (error) {
  say(error.message, true);
}
aim('eyes');
requestAnimationFrame(frame);
