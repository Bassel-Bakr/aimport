// Changes a copy of a scenario: its settings, its map and its name (docs/builder.md).

import { axes } from './view.js';

const $ = id => document.getElementById(id);
const SNAP = 10;
const CLICK = 4;
const STEEP = 0.3;
const MOST_MARKS = 400;
const SHAFT = 70;
const FARTHEST = 1000;
const HALF = 50;
const STAND = 100;
const KINDS = { scenario: 'Scenario', player: 'Player', weapon: 'Weapon', bot: 'Bot', movement: 'Movement', other: 'Other' };
const COLOURS = { spawn: [0.35, 1, 0.55, 1], mark: [0.75, 0.75, 0.8, 1] };
const CHOSEN = [1, 0.71, 0.33, 1];
const AXES = [[1, 0.4, 0.35, 1], [0.4, 0.9, 0.45, 1], [0.45, 0.65, 1, 1]];
const NUMBERS = [['middle', 'Middle', 'cm'], ['size', 'Size', 'cm'], ['turn', 'Turn', '°']];
const NAMES = { middle: ['ahead', 'right', 'up'], size: ['ahead', 'right', 'up'], turn: ['roll', 'pitch', 'yaw'] };

const plus = (a, b, times = 1) => a.map((v, i) => v + b[i] * times);
const minus = (a, b) => plus(a, b, -1);
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const snap = (value, isFree) => isFree ? value : Math.round(value / SNAP) * SNAP;
const short = value => Number(value.toFixed(2));

/** Returns how far away a ray meets the box of an item. Nothing closer than the least distance counts. */
function meet({ middle, size, axes: own }, from, way, least) {
  const to = minus(middle, from);
  let near = -Infinity, far = Infinity;
  for (let k = 0; k < 3; k++) {
    const start = dot(own[k], to), speed = dot(own[k], way), half = Math.max(size[k] / 2, 2);
    if (Math.abs(speed) < 1e-9) {
      if (Math.abs(start) > half) return null;
      continue;
    }
    const ends = [(start - half) / speed, (start + half) / speed].sort((a, b) => a - b);
    near = Math.max(near, ends[0]);
    far = Math.min(far, ends[1]);
  }
  if (near > far || far < least) return null;
  if (near >= least) return near;
  return least > 0 ? least : null;
}

/** Changes the copy that the left picture shows. */
export class Builder {
  constructor({ view, camera, make, say, send, reload, refresh }) {
    Object.assign(this, { view, camera, make, say, send, reload, refresh });
    this.isOn = false;
    this.open = new Set(['top']);
    $('undo').addEventListener('click', () => this.undo());
    $('discard').addEventListener('click', () => this.discard());
    $('save').addEventListener('click', () => this.save());
    $('add').addEventListener('click', () => this.addItem());
    $('copy').addEventListener('change', () => {
      this.name = $('copy').value.trim();
      this.changed();
    });
  }

  /** What the server needs to make the copy. */
  get plan() {
    return { name: this.name, changes: this.changes };
  }

  /** The item that is chosen, where it is while somebody drags it. */
  get chosen() {
    const item = this.sheet?.items.find(({ id }) => id === this.id);
    return item && { ...item, ...this.drag?.wanted };
  }

  /** Begins to edit a copy of a scenario, with the changes of last time. */
  start({ id, name, game }) {
    this.key = `copy:${game}:${name}`;
    let last = null;
    try {
      last = JSON.parse(localStorage.getItem(this.key));
    } catch { /* what is not readable does not count */ }
    Object.assign(this, { isOn: true, scenario: id, original: name, sheet: null, id: null, drag: null, press: null, good: 0, wantsNew: false, isStale: false });
    this.name = last?.name ?? `${name} copy`;
    this.changes = last?.changes ?? [];
    $('copy').value = this.name;
    $('browse').hidden = true;
    $('builder').hidden = false;
    document.body.classList.add('is-building');
    this.forget();
  }

  /** Goes back to the list. The changes are kept for the next time. */
  close() {
    this.isOn = false;
    $('browse').hidden = false;
    $('builder').hidden = true;
    document.body.classList.remove('is-building');
  }

  /** Takes a new version of the copy. */
  accept({ sheet, games }) {
    const old = new Set(this.sheet?.items.map(({ id }) => id));
    if (this.wantsNew) this.id = sheet.items.find(({ id }) => !old.has(id))?.id ?? null;
    this.wantsNew = this.isStale = false;
    this.sheet = sheet;
    this.good = this.changes.length;
    $('other').textContent = games[1];
    this.show();
  }

  /** Takes back the last change if it does not work. Those of last time are kept, because the reason can be another one. */
  refuse(message) {
    this.wantsNew = false;
    if (!this.sheet) {
      const hint = this.changes.length ? ' Your changes of last time are still there. Throw them away to begin again.' : '';
      this.say(message + hint, true);
      return;
    }
    if (this.changes.length > this.good) this.changes.pop();
    this.keep();
    this.forget();
    this.show();
    this.isStale = this.changes.length > this.good;
    if (this.isStale) this.reload();
    this.say(message, true);
  }

  /** Remembers the changes in this browser. */
  keep() {
    localStorage.setItem(this.key, JSON.stringify(this.plan));
  }

  /** Lets the user save or throw away from the beginning. */
  forget() {
    this.asks = false;
    $('save').textContent = 'Save';
    $('discard').textContent = 'Throw away';
    delete $('discard').dataset.sure;
    const count = this.changes.length;
    $('undo').disabled = $('discard').disabled = !count;
    $('undo').textContent = count ? `Undo (${count})` : 'Undo';
  }

  /** Lets nobody choose an item until the server has sent the new numbers of all items. */
  renumber() {
    this.id = null;
    this.isStale = true;
    this.changed();
  }

  /** Has the server make the copy again. */
  changed() {
    this.keep();
    this.forget();
    this.reload();
  }

  /** Adds a change. */
  add(change) {
    this.changes.push(change);
    this.changed();
  }

  /** Takes back the last change. */
  undo() {
    if (!this.changes.length) return;
    this.changes.pop();
    this.good = Math.min(this.good, this.changes.length);
    this.renumber();
  }

  /** Takes back all changes after a second click. */
  discard() {
    if (!$('discard').dataset.sure) {
      $('discard').dataset.sure = 1;
      $('discard').textContent = `Throw away all ${this.changes.length}?`;
      return;
    }
    this.changes = [];
    this.good = 0;
    this.renumber();
  }

  /** Saves the copy, and its conversion if the user wants that too. */
  async save() {
    const both = $('both').checked ? 1 : 0;
    $('save').disabled = true;
    try {
      const { written, existing, backup } = await this.send(`/api/save?id=${this.scenario}&both=${both}&replace=${this.asks ? 1 : 0}`, this.plan);
      this.asks = existing.length > 0;
      $('save').textContent = this.asks ? `Replace ${existing.length} files` : 'Save';
      this.say(this.asks
        ? `${existing.length} files are there already with something else in them. Press Replace to back them up and replace them.`
        : `Saved “${this.name}” (${written.length} files).${backup ? ` The old ones are in ${backup}.` : ''}`);
      if (!this.asks) await this.refresh();
    } catch (error) {
      this.say(error.message, true);
    }
    $('save').disabled = false;
  }

  /** Shows the settings and the chosen item. */
  show() {
    const { scrollTop } = $('builder');
    const focus = document.activeElement?.dataset?.field;
    this.showItem();
    this.showKinds();
    const groups = Object.keys(KINDS).flatMap(kind => this.sheet.groups.filter(group => group.kind === kind));
    const [used, unused] = [true, false].map(is => groups.filter(group => group.is_used === is));
    const rest = unused.length ? [this.fold('unused', `Not used (${unused.length})`, () => unused.map(group => this.group(group)))] : [];
    $('settings').replaceChildren(...used.map(group => this.group(group)), ...rest);
    if (focus) document.querySelector(`[data-field="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
    $('builder').scrollTop = scrollTop;
  }

  /** Makes something to open, which is filled then. It stays open when the settings are shown again. */
  fold(id, title, fill) {
    const box = this.make('details', '', this.make('summary', title));
    const body = this.make('div', '');
    box.append(body);
    const open = () => body.childElementCount || body.replaceChildren(...fill());
    box.open = this.open.has(id);
    if (box.open) open();
    box.addEventListener('toggle', event => {
      event.stopPropagation();
      this.open[box.open ? 'add' : 'delete'](id);
      if (box.open) open();
    });
    return box;
  }

  /** Shows the settings of a group, with the usual ones first, and its lists. */
  group({ id, kind, name, fields, lists }) {
    const [usual, more] = [true, false].map(is => fields.filter(({ label }) => Boolean(label) === is));
    const show = list => list.map(field => this.field(id, field));
    const title = kind === 'scenario' ? KINDS[kind] : `${KINDS[kind]}: ${name}`;
    return this.fold(id, title, () => {
      const rest = lists.map(list => this.list(id, id, list));
      if (!usual.length) return [...show(more), ...rest];
      return [...show(usual), ...rest, ...(more.length ? [this.fold(`${id}/more`, `More settings (${more.length})`, () => show(more))] : [])];
    });
  }

  /** Shows a list of a group. Its path says where it is, because an entry can have lists too. */
  list(group, path, { key, label, can_grow: canGrow, entries }) {
    const own = `${path}/${key}`;
    const button = (text, change) => {
      const it = this.make('button', text);
      it.addEventListener('click', () => {
        if (this.isStale) return;
        this.isStale = true;
        if (change.do === 'grow') this.open.add(`${own}/${entries.length}`);
        this.add({ group, list: key, ...change });
      });
      return it;
    };
    return this.fold(own, `${label} (${entries.length})`, () => [
      ...entries.map(({ name, fields, lists }, index) => this.fold(`${own}/${index}`, name, () => [
        ...fields.map(field => this.field(group, field)),
        ...lists.map(list => this.list(group, `${own}/${index}`, list)),
        ...(canGrow ? [button('Remove', { do: 'shrink', index })] : []),
      ])),
      ...(canGrow ? [button('Add', { do: 'grow' })] : []),
    ]);
  }

  /** Shows a setting. */
  field(group, { key, value, kind, label, unit, options }) {
    const input = document.createElement(options.length ? 'select' : 'input');
    if (options.length) {
      const all = options.includes(value) ? options : [value, ...options];
      input.append(...all.map(option => this.make('option', option)));
      input.value = value;
    } else if (kind === 'switch') {
      input.type = 'checkbox';
      input.checked = value === 'true';
    } else {
      input.type = kind;
      input.value = value;
      if (kind === 'number') input.step = 'any';
    }
    input.dataset.field = `${group}/${key}`;
    input.addEventListener('change', () => {
      const wanted = kind === 'switch' ? String(input.checked) : input.value;
      if (kind === 'number' && !input.value) input.value = value;
      else if (wanted !== value) this.add({ do: 'set', group, key, value: wanted });
    });
    const line = this.make('label', '', this.make('span', label ?? key), input, this.make('small', unit));
    line.title = key;
    line.className = kind;
    return line;
  }

  /** Shows what can be added to the map. The choice stays. */
  showKinds() {
    const { kinds } = this.sheet, old = $('kind').value;
    $('kind').replaceChildren(...kinds.map(({ id, name }) => {
      const option = this.make('option', name);
      option.value = id;
      return option;
    }));
    if (kinds.some(({ id }) => id === old)) $('kind').value = old;
    $('new').hidden = !kinds.length;
  }

  /** Adds something new where the middle of the picture looks. It stands on what is there. */
  addItem() {
    if (!this.sheet || this.isStale || !this.view.last) return;
    const kind = $('kind').value, ray = this.view.ray(0.5, 0.5);
    const { far } = this.pick(ray);
    const place = plus(ray.from, ray.way, Math.min(far, FARTHEST)).map(v => snap(v, false));
    const lift = ['bots', 'player'].includes(kind) ? STAND : HALF;
    const middle = far <= FARTHEST ? plus(place, [0, 0, lift]) : place;
    this.wantsNew = true;
    this.changes.push({ do: 'add', kind, middle });
    this.renumber();
  }

  /** Shows the numbers of the chosen item. */
  showItem() {
    const { chosen } = this;
    if (!chosen) {
      $('item').replaceChildren(this.make('p', 'Click something in the left picture to change it.'));
      return;
    }
    const rows = NUMBERS.filter(([key]) => key !== 'size' || chosen.can_size).map(([key, label, unit]) => {
      const inputs = chosen[key].map((value, i) => {
        const input = document.createElement('input');
        Object.assign(input, { type: 'number', step: 'any', value: short(value), title: NAMES[key][i], ariaLabel: `${label}, ${NAMES[key][i]}` });
        input.dataset.field = `item/${key}/${i}`;
        input.addEventListener('change', () => {
          if (!input.value) return void (input.value = short(value));
          const wanted = [...chosen[key]];
          wanted[i] = Number(input.value);
          this.place({ ...chosen, [key]: wanted });
        });
        return input;
      });
      return this.make('div', '', this.make('span', `${label} (${unit})`), ...inputs);
    });
    const buttons = [['Duplicate', 'copy'], ['Delete', 'remove']].map(([text, what]) => {
      const button = this.make('button', text);
      button.addEventListener('click', () => this.act(what));
      return button;
    });
    const hint = this.make('p', 'Drag it to move it, with Shift up and down. Everything moves in steps of 10 cm, but not with Alt.');
    $('item').replaceChildren(this.make('h3', chosen.name), ...rows, this.make('p', '', ...buttons), hint);
  }

  /** Puts the chosen item somewhere. */
  place({ id, middle, size, turn }) {
    this.add({ do: 'place', item: id, middle, size, turn });
  }

  /** Copies or removes the chosen item. */
  act(what) {
    const item = this.id;
    if (item === null) return;
    this.wantsNew = what === 'copy';
    this.changes.push({ do: what, item });
    this.renumber();
  }

  /** Chooses an item, or none. */
  choose(id) {
    this.id = id;
    this.showItem();
  }

  /** Returns where a ray of the mouse begins, and its way. */
  ray(event) {
    const box = this.view.canvas.getBoundingClientRect();
    return this.view.ray((event.clientX - box.left) / box.width, (event.clientY - box.top) / box.height);
  }

  /** Returns the first item that a ray meets, and how far away. */
  pick({ from, way }) {
    const { highest } = this.view.last;
    const cut = highest !== undefined && highest !== null && way[2] < 0 ? Math.max(0, (highest - from[2]) / way[2]) : 0;
    const found = { item: null, far: Infinity };
    for (const item of this.sheet?.items ?? []) {
      if (item.is_hidden && !$('clips').checked) continue;
      const far = meet(item, from, way, cut);
      if (far !== null && far < found.far) Object.assign(found, { item, far });
    }
    return found;
  }

  /** Returns the handles at the sides of the chosen item. */
  handles() {
    const { chosen } = this;
    if (!chosen?.can_size) return [];
    return [0, 1, 2].flatMap(axis => [1, -1].map(sign => {
      const way = chosen.axes[axis].map(v => v * sign);
      const place = plus(chosen.middle, way, chosen.size[axis] / 2);
      const radius = 0.014 * Math.hypot(...minus(place, this.view.last.place));
      return { axis, way, place, radius };
    }));
  }

  /** Begins to drag the chosen item or one of its handles, if the mouse is there. */
  down(event) {
    if (!this.isOn || event.button !== 0 || !this.sheet || this.isStale) return false;
    const ray = this.ray(event), { from, way } = ray;
    const start = { x: event.clientX, y: event.clientY };
    const handle = this.handles().find(({ place, radius }) => {
      const to = minus(place, from), along = dot(to, way);
      return along > 0 && Math.hypot(...minus(to, way.map(v => v * along))) < radius * 1.6;
    });
    const { item, far } = this.pick(ray);
    this.press = { ...start, item };
    this.drag = null;
    if (handle) this.drag = { ...start, handle, item: this.chosen };
    else if (item && item.id === this.id) this.drag = { ...start, far, point: plus(from, way, far), item: this.chosen };
    return Boolean(this.drag);
  }

  /** Goes on dragging. */
  move(event) {
    if (!this.drag) return false;
    if (Math.hypot(event.clientX - this.drag.x, event.clientY - this.drag.y) < CLICK && !this.drag.wanted) return true;
    this.drag.wanted = this.drag.handle ? this.stretched(event) : { middle: this.moved(event) };
    this.showItem();
    return true;
  }

  /** Returns where the mouse has moved the item. */
  moved(event) {
    const { item, point, far, x, y } = this.drag, { from, way } = this.ray(event);
    const pixel = far * this.view.pixel();
    let step;
    if (event.shiftKey) {
      step = [0, 0, (y - event.clientY) * pixel];
    } else if (Math.abs(way[2]) > STEEP) {
      const reach = (point[2] - from[2]) / way[2];
      step = reach > 0 ? minus(plus(from, way, reach), point) : [0, 0, 0];
    } else {
      const [, right] = axes(this.camera);
      step = right.map(v => v * (event.clientX - x) * pixel);
    }
    return item.middle.map((v, i) => Math.abs(step[i]) < 1e-6 ? v : snap(v + step[i], event.altKey));
  }

  /** Returns how the mouse has stretched the item. The other side stays where it is. */
  stretched(event) {
    const { item, handle } = this.drag, { from, way } = this.ray(event);
    const to = minus(handle.place, from), slope = dot(handle.way, way), rest = 1 - slope * slope;
    if (rest < 0.01) return this.drag.wanted;
    const reach = (slope * dot(way, to) - dot(handle.way, to)) / rest;
    const size = [...item.size];
    size[handle.axis] = Math.max(event.altKey ? 1 : SNAP, snap(size[handle.axis] + reach, event.altKey));
    return { size, middle: plus(item.middle, handle.way, (size[handle.axis] - item.size[handle.axis]) / 2) };
  }

  /** Ends a drag or a click. */
  up(event) {
    if (!this.isOn || !this.press) return;
    const { drag, press } = this;
    this.press = null;
    if (drag?.wanted) {
      const wanted = this.chosen;
      const isSame = ['middle', 'size'].every(key => wanted[key].every((v, i) => Math.abs(v - drag.item[key][i]) < 1e-6));
      if (isSame) this.drag = null;
      else this.place(wanted);
      return;
    }
    this.drag = null;
    if (Math.hypot(event.clientX - press.x, event.clientY - press.y) < CLICK) this.choose(press.item?.id ?? null);
  }

  /** Ends the picture of a drag as soon as its result is there. */
  settle() {
    if (!this.press) this.drag = null;
  }

  /** Does what a key says. */
  type(event) {
    if (!this.isOn) return false;
    if (event.code === 'KeyZ' && (event.ctrlKey || event.metaKey)) this.undo();
    else if (event.code === 'Delete') this.act('remove');
    else if (event.code === 'Escape') this.choose(null);
    else return false;
    event.preventDefault();
    return true;
  }

  /** Returns what the left picture shows besides the scene. */
  marks() {
    if (!this.isOn || !this.sheet) return null;
    const marks = { lines: [], balls: [], top: { lines: [], balls: [] } };
    const line = (list, from, to, colour) => [from, to].forEach(point => list.push(...point, 0, 0, 1, ...colour));
    for (const { kind, middle, axes: [ahead] } of this.sheet.items.filter(({ kind }) => COLOURS[kind]).slice(0, MOST_MARKS)) {
      marks.balls.push({ place: middle, radius: 14, paint: COLOURS[kind] });
      line(marks.lines, middle, plus(middle, ahead, SHAFT), COLOURS[kind]);
    }
    const { chosen } = this;
    if (!chosen) return marks;
    const corner = signs => signs.reduce((point, sign, k) => plus(point, chosen.axes[k], sign * chosen.size[k] / 2), chosen.middle);
    for (let axis = 0; axis < 3; axis++) {
      for (const [a, b] of [[-1, -1], [-1, 1], [1, -1], [1, 1]]) {
        const ends = [-1, 1].map(end => {
          const signs = [a, b];
          signs.splice(axis, 0, end);
          return corner(signs);
        });
        line(marks.top.lines, ...ends, CHOSEN);
      }
    }
    marks.top.balls = this.handles().map(({ place, radius, axis }) => ({ place, radius, paint: AXES[axis] }));
    return marks;
  }
}
