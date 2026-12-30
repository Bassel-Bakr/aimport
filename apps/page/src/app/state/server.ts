// Asks the program, or the converter in the browser.

import { Service, signal } from '@angular/core';

import type {
  Begin,
  Course,
  Like,
  Line,
  Moment,
  Outcome,
  Pair,
  Plan,
  Post,
  Preview,
  Scene,
  Traits,
} from '../core/data';
import { type Download, save } from '../core/download';
import { TIME } from '../core/stretch';
import { ask } from './link';

const KEY = 'converts';

/** How a scenario is watched. */
export interface Wish {
  /** The number of the scenario. */
  id: number;
  /** Seconds after which each bot dies, or 0. */
  life: number;
  /** The number from which all chance comes. */
  seed: number;
}

/** Which movement of a bot somebody wants. Switches are 0 or 1. */
export interface Movement {
  /** The second at which it starts. */
  from: number;
  /** The second at which it ends. */
  to: number;
  /** The number of the version. */
  side: number;
  /** The place of the bot among those that are there at the same time. */
  slot: number;
  /** The number of the game that gets the files. */
  game: number;
  /** Whether the places are saved, and not the keys. */
  places: number;
  /** Whether the bot goes back the same way. */
  back: number;
  /** How many of them are saved, each with another seed. */
  count: number;
}

/** Asks the server. Whatever goes wrong there is thrown here. */
@Service()
export class Server {
  /** Whether scenarios are converted. The browser remembers it. */
  readonly converts = signal(localStorage.getItem(KEY) !== String(false));
  /** What somebody has chosen for conversions, by the short names of the choices. All others are as recommended. */
  readonly choices = signal<Record<string, boolean>>({});

  /** Converts scenarios from now on, or not. */
  setConverts(isOn: boolean): void {
    localStorage.setItem(KEY, String(isOn));
    this.converts.set(isOn);
  }

  /** What a question about a conversion begins with after the question mark. */
  private about(id: number): string {
    const choices = Object.entries(this.choices());
    return [`id=${id}`, ...choices.map(([key, isOn]) => `${key}=${Number(isOn)}`)].join('&');
  }

  /** Asks for something. */
  private async ask<T>(path: string, post?: Post): Promise<T> {
    const answer = await ask(path, post);
    const data = answer.data as (T & { error?: string }) | null;
    if (data?.error) throw new Error(data.error);
    const name = (data as Partial<Download> | null)?.name;
    if (answer.file && name) save(name, answer.file);
    return data as T;
  }

  /** Sends something. */
  private send<T>(path: string, content?: object): Promise<T> {
    return this.ask(path, { content: content && JSON.stringify(content) });
  }

  /** Opens a file, and lists all scenarios then. */
  async open(file: File): Promise<Line[]> {
    return this.ask(`/api/open?name=${file.name}`, { content: await file.arrayBuffer() });
  }

  /** Returns where the archive of KovaaKs is in the folder of Steam. Only the browser version needs that. */
  archive(): Promise<string> {
    return this.ask('/api/archive');
  }

  /** Lets the browser version read the archive, piece by piece and without a copy of it. */
  async show(file: File): Promise<void> {
    await this.ask(`/api/game?length=${file.size}`, { content: file });
  }

  /** Lists all scenarios. */
  scenarios(): Promise<Line[]> {
    return this.ask('/api/scenarios');
  }

  /** Has the program read its folders again, and lists all scenarios. */
  reread(): Promise<Line[]> {
    return this.send('/api/scenarios', {});
  }

  /** Says what all scenarios look like. The first time takes some seconds. */
  likes(): Promise<Like[]> {
    return this.ask('/api/traits');
  }

  /** Says what a copy of a scenario looks like, if somebody sees a target in it. */
  look(id: number, plan: Plan): Promise<Traits | null> {
    return this.send(`/api/traits?${this.about(id)}`, plan);
  }

  /** Plays a scenario, or a copy of it with changes, and another one or its conversion if scenarios are converted. */
  play({ id, life, seed }: Wish, plan?: Plan, other?: number): Promise<Pair> {
    const second = other === undefined ? `convert=${Number(this.converts())}` : `beside=${other}`;
    const query = `${this.about(id)}&time=${TIME}&life=${life}&seed=${seed}&${second}`;
    return plan ? this.send(`/api/build?${query}`, plan) : this.ask(`/api/play?${query}`);
  }

  /** Plays only a copy for some seconds in which nobody shoots. */
  async glimpse(id: number, seed: number, plan: Plan, time: number): Promise<Scene> {
    const query = `${this.about(id)}&time=${time}&life=0&seed=${seed}&convert=0`;
    const pair = await this.send<Pair>(`/api/build?${query}`, plan);
    return pair.scenes[0];
  }

  /** Begins a run of a version. */
  start({ id, seed }: Wish, side: number, plan?: Plan): Promise<Begin> {
    return this.send(`/api/start?${this.about(id)}&side=${side}&seed=${seed}`, plan);
  }

  /** Tells what the player of a run does, and returns what happens then. */
  turn(run: number, turn: object): Promise<Moment[]> {
    return this.send(`/api/turn?run=${run}`, turn);
  }

  /** Returns the query about a movement in a scenario. */
  private aboutMovement({ id, life, seed }: Wish, movement: Movement): string {
    const parts = Object.entries(movement).map(([key, value]) => `${key}=${value}`);
    return [this.about(id), `life=${life}`, `seed=${seed}`, ...parts].join('&');
  }

  /** Says which files a movement would have. */
  movement(wish: Wish, movement: Movement, plan?: Plan): Promise<Preview> {
    return this.send(`/api/movement?${this.aboutMovement(wish, movement)}`, plan);
  }

  /** Returns a path that lets a bot repeat a stretch of its way. */
  path(wish: Wish, movement: Movement, plan?: Plan): Promise<Course> {
    return this.send(`/api/path?${this.aboutMovement(wish, movement)}`, plan);
  }

  /** Puts a movement into the folders of its game, or has the browser save it. */
  exportMovement(
    wish: Wish,
    movement: Movement,
    replaces: boolean,
    plan?: Plan,
  ): Promise<Outcome | Download> {
    const query = `${this.aboutMovement(wish, movement)}&replace=${Number(replaces)}`;
    return this.send(`/api/export?${query}`, plan);
  }

  /** Installs the conversion of a scenario. */
  install(id: number, replaces: boolean): Promise<Outcome> {
    return this.send(`/api/install?${this.about(id)}&replace=${Number(replaces)}`);
  }

  /** Has the browser save the conversion of a scenario. */
  download(id: number): Promise<Download> {
    return this.send(`/api/install?${this.about(id)}`);
  }

  /** Has the browser save a copy, and its conversion if wanted. */
  downloadCopy(id: number, plan: Plan, hasBoth: boolean): Promise<Download> {
    return this.send(`/api/save?${this.about(id)}&both=${Number(hasBoth)}`, plan);
  }

  /** Saves a copy, and its conversion if wanted. */
  save(id: number, plan: Plan, hasBoth: boolean, replaces: boolean): Promise<Outcome> {
    const query = `${this.about(id)}&both=${Number(hasBoth)}&replace=${Number(replaces)}`;
    return this.send(`/api/save?${query}`, plan);
  }
}
