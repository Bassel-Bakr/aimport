// Talks with the server.

import { Service } from '@angular/core';

import type { Begin, Line, Moment, Outcome, Pair, Plan } from '../core/data';

const TIME = 60;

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
  /** Asks for something. */
  private async ask<T>(path: string, options?: RequestInit): Promise<T> {
    const answer = await fetch(path, options);
    const data: T & { error?: string } = await answer.json();
    if (data.error) throw new Error(data.error);
    return data;
  }

  /** Sends something. The header tells the server that it comes from the page. */
  private send<T>(path: string, content?: object): Promise<T> {
    const headers = { 'X-Aimport': '1' };
    const body = content && JSON.stringify(content);
    return this.ask(path, { method: 'POST', headers, body });
  }

  /** Lists all scenarios. */
  scenarios(): Promise<Line[]> {
    return this.ask('/api/scenarios');
  }

  /** Converts a scenario, or a copy of it with changes, and plays both versions. */
  play({ id, life, seed }: Wish, plan?: Plan): Promise<Pair> {
    const query = `id=${id}&time=${TIME}&life=${life}&seed=${seed}`;
    return plan ? this.send(`/api/build?${query}`, plan) : this.ask(`/api/play?${query}`);
  }

  /** Begins a run of a version. */
  start({ id, seed }: Wish, side: number, plan?: Plan): Promise<Begin> {
    return this.send(`/api/start?id=${id}&side=${side}&seed=${seed}`, plan);
  }

  /** Tells what the player of a run does, and returns what happens then. */
  turn(run: number, turn: object): Promise<Moment[]> {
    return this.send(`/api/turn?run=${run}`, turn);
  }

  /** Installs the conversion of a scenario. */
  install(id: number, replaces: boolean): Promise<Outcome> {
    return this.send(`/api/install?id=${id}&replace=${Number(replaces)}`);
  }

  /** Saves a copy, and its conversion if wanted. */
  save(id: number, plan: Plan, hasBoth: boolean, replaces: boolean): Promise<Outcome> {
    const query = `id=${id}&both=${Number(hasBoth)}&replace=${Number(replaces)}`;
    return this.send(`/api/save?${query}`, plan);
  }
}
