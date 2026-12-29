// How many points a run can give.

import { DecimalPipe, NgTemplateOutlet } from '@angular/common';
import { Component, computed, inject, signal } from '@angular/core';

import type { Fact } from '../core/data';
import { alike } from '../core/scoring';
import { Builder } from '../state/builder';
import { Session } from '../state/session';
import { Scoring } from './scoring';

/** The colour of the dot before each kind of sentence. */
const DOTS: Record<Fact['kind'], string> = {
  limit: 'bg-close',
  free: 'bg-same',
  rule: 'bg-searched',
  missing: 'bg-muted-foreground',
};

/** Tells whether a sentence is about the limit of the highest score. */
const isLimit = ({ kind }: Fact): boolean => kind === 'limit' || kind === 'free';

/** Shows the highest possible score of each version, what limits it, and what other runs give. */
@Component({
  selector: 'app-score',
  imports: [DecimalPipe, NgTemplateOutlet, Scoring],
  templateUrl: './score.html',
})
export class ScorePage {
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** The version that the rest is about. */
  private readonly side = signal(0);
  /** The points of each version, if they are known. */
  protected readonly versions = computed(() => {
    const scenes = this.session.pair()?.scenes ?? [];
    const [games, names] = [this.session.games(), this.session.names()];
    return scenes.map(({ score }, side) => ({
      game: games[side],
      name: names[side],
      score,
      side,
    }));
  });
  /** What a conversion with other points says about its scores. */
  protected readonly alike = computed(() => {
    const factor = this.session.pair()?.factor;
    const best = this.versions()[1]?.score?.best?.points ?? factor;
    return factor && best ? alike(factor, best, this.session.games()) : null;
  });
  /** Whether both versions are known and say different things. */
  protected readonly differs = computed(() => {
    const [first, second] = this.versions().map(({ score }) => score && [score.facts, score.table]);
    return !!first && !!second && JSON.stringify(first) !== JSON.stringify(second);
  });
  /** The version that the rest is about, or the only one that is known. */
  protected readonly shown = computed(() => {
    const known = this.versions().filter(({ score }) => score);
    return (this.differs() ? known[this.side()] : known[0]) ?? null;
  });
  /** What sets the limit, and what is worth knowing. */
  protected readonly facts = computed(() => {
    const facts = this.shown()?.score?.facts ?? [];
    return [facts.filter(isLimit), facts.filter((fact) => !isLimit(fact))];
  });
  /** Returns the colour of the dot before a sentence. */
  protected dot(kind: Fact['kind']): string {
    return DOTS[kind];
  }

  /** Shows another version. */
  protected show(side: number): void {
    this.side.set(side);
  }
}
