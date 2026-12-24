// Asks the program, or the converter in the browser.

import { Service, signal } from '@angular/core';

import type { Begin, Line, Moment, Outcome, Pair, Plan, Post } from '../core/data';
import { type Download, save } from '../core/download';
import { ask } from './link';

const TIME = 60;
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

/** Asks the server. Whatever goes wrong there is thrown here. */
@Service()
export class Server {
  /** Whether scenarios are converted. The browser remembers it. */
  readonly converts = signal(localStorage.getItem(KEY) !== String(false));
  /** Whether conversions may use recordings. */
  readonly usesRecordings = signal(false);

  /** Converts scenarios from now on, or not. */
  setConverts(isOn: boolean): void {
    localStorage.setItem(KEY, String(isOn));
    this.converts.set(isOn);
  }

  /** What a question about a conversion begins with after the question mark. */
  private about(id: number): string {
    return `id=${id}&recordings=${Number(this.usesRecordings())}`;
  }

  /** Asks for something. */
  private async ask<T>(path: string, post?: Post): Promise<T> {
    const answer = await ask(path, post);
    const data = answer.data as T & { error?: string };
    if (data.error) throw new Error(data.error);
    const { name } = data as Partial<Download>;
    if (answer.file && name) save(name, answer.file);
    return data;
  }

  /** Sends something. */
  private send<T>(path: string, content?: object): Promise<T> {
    return this.ask(path, { content: content && JSON.stringify(content) });
  }

  /** Opens a file, and lists all scenarios then. */
  async open(file: File): Promise<Line[]> {
    return this.ask(`/api/open?name=${file.name}`, { content: await file.arrayBuffer() });
  }

  /** Lists all scenarios. */
  scenarios(): Promise<Line[]> {
    return this.ask('/api/scenarios');
  }

  /** Plays a scenario, or a copy of it with changes, and its conversion if scenarios are converted. */
  play({ id, life, seed }: Wish, plan?: Plan): Promise<Pair> {
    const convert = Number(this.converts());
    const query = `${this.about(id)}&time=${TIME}&life=${life}&seed=${seed}&convert=${convert}`;
    return plan ? this.send(`/api/build?${query}`, plan) : this.ask(`/api/play?${query}`);
  }

  /** Begins a run of a version. */
  start({ id, seed }: Wish, side: number, plan?: Plan): Promise<Begin> {
    return this.send(`/api/start?${this.about(id)}&side=${side}&seed=${seed}`, plan);
  }

  /** Tells what the player of a run does, and returns what happens then. */
  turn(run: number, turn: object): Promise<Moment[]> {
    return this.send(`/api/turn?run=${run}`, turn);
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
