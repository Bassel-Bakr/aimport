// What all scenarios look like.

import { Service, computed, inject, signal } from '@angular/core';

import type { Like, Line, Traits } from '../core/data';
import { type Aspect, type Likeness, USUAL, liken } from '../core/likeness';
import { Builder } from './builder';
import { Catalog } from './catalog';
import { Notice } from './notice';
import { Server } from './server';
import { Session } from './session';

/** A scenario that is like the open one. */
export type Match = Line &
  Likeness & {
    /** Its tags for a search. */
    tags: string[];
  };

/** Returns a name that no scenario of the other game has. */
const nameOf = ({ game, name }: Line): string => `${game} ${name}`;

/** Finds the scenarios that are like the open one. */
@Service()
export class Likes {
  /** What looks at them. */
  private readonly server = inject(Server);
  /** The list. */
  private readonly catalog = inject(Catalog);
  /** The open scenario. */
  private readonly session = inject(Session);
  /** The copy that somebody edits. */
  private readonly builder = inject(Builder);
  /** What says that something went wrong. */
  private readonly notice = inject(Notice);
  /** What each scenario looks like, by its number. */
  private readonly known = signal<ReadonlyMap<number, Like>>(new Map());
  /** What the copy looks like, if somebody sees a target in it. */
  private readonly copy = signal<Traits | null>(null);
  /** Counts the looks at the copy, so that late answers do not matter. */
  private asked = 0;
  /** How many answers are missing. */
  private readonly missing = signal(0);
  /** Whether the program looks at them. */
  readonly isBusy = computed(() => this.missing() > 0);
  /** What is compared. */
  readonly aspects = signal<ReadonlySet<Aspect>>(USUAL);
  /** What the open scenario or the copy looks like, if somebody sees a target in it. */
  private readonly mine = computed(() =>
    this.builder.isOn() ? this.copy() : this.known().get(this.session.id() ?? -1)?.traits,
  );
  /** All scenarios with the most alike first, or nothing if the open one cannot be compared. */
  readonly matches = computed((): Match[] | null => {
    const mine = this.mine();
    if (!mine) return null;
    const known = this.known();
    const open = this.builder.isOn() ? null : this.session.id();
    const names = new Set<string>();
    this.catalog.all().forEach((line) => line.id === open && names.add(nameOf(line)));
    const others = this.catalog.all().flatMap((line) => {
      const like = known.get(line.id);
      if (!like || names.has(nameOf(line))) return [];
      names.add(nameOf(line));
      return [{ ...line, tags: like.tags, ...liken(mine, like.traits, this.aspects()) }];
    });
    return others.toSorted((a, b) => b.closeness - a.closeness);
  });

  /** Has the program look at all scenarios. It remembers those that it has seen. */
  async load(): Promise<void> {
    const likes = await this.wait(this.server.likes());
    if (likes) this.known.set(new Map(likes.map((like) => [like.id, like])));
  }

  /** Has the program look at the copy, if somebody edits one, and returns what it looks like. */
  async look(): Promise<Traits | null | undefined> {
    const { plan, wish } = this.session;
    if (!plan) return undefined;
    const number = ++this.asked;
    const traits = await this.wait(this.server.look(wish.id, plan));
    if (traits !== undefined && number === this.asked) this.copy.set(traits);
    return traits;
  }

  /** Waits for an answer, and says so if there is none. */
  private async wait<T>(answer: Promise<T>): Promise<T | undefined> {
    this.missing.update((count) => count + 1);
    try {
      return await answer;
    } catch (error) {
      this.notice.complain(error);
      return undefined;
    } finally {
      this.missing.update((count) => count - 1);
    }
  }

  /** Compares something, or not. */
  toggle(aspect: Aspect): void {
    const aspects = new Set(this.aspects());
    if (!aspects.delete(aspect)) aspects.add(aspect);
    this.aspects.set(aspects);
  }
}
