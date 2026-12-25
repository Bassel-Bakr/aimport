// The scoring helper.

import { DecimalPipe } from '@angular/common';
import { Component, computed, inject, linkedSignal } from '@angular/core';

import { type Knob, gains, knobs, presets, scale, turn, verdict } from '../core/scoring';
import { Builder } from '../state/builder';
import { Session } from '../state/session';
import { Wheel } from './wheel';

/** Changes how a copy gives points, and shows whom that favours. */
@Component({
  selector: 'app-scoring',
  imports: [DecimalPipe, Wheel],
  templateUrl: './scoring.html',
  host: { class: 'flex flex-col gap-6' },
})
export class Scoring {
  /** The copy. */
  private readonly builder = inject(Builder);
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** All settings of the points that the copy has. */
  private readonly knobs = computed(() => {
    const sheet = this.builder.sheet();
    return sheet ? knobs(sheet) : [];
  });
  /** The two players. */
  protected readonly duel = computed(() => this.session.pair()?.scenes[0]?.score?.duel ?? null);
  /** What gives points. */
  protected readonly gains = computed(() => gains(this.knobs()));
  /** What a miss costs, if that is a setting. */
  protected readonly miss = computed(() => this.find('miss'));
  /** Whether the accuracy multiplies the score, if that is a setting. */
  protected readonly accuracy = computed(() => this.find('accuracy'));
  /** What a miss costs on the slider, also while somebody drags it. */
  protected readonly cost = linkedSignal(() => this.miss()?.value ?? 0);
  /** The ready-made ways to give points. */
  protected readonly presets = computed(() => {
    const all = this.duel() && this.miss() ? presets(this.duel()?.balanced ?? null) : [];
    const isPlain = !this.accuracy()?.value;
    return all.map((it) => ({ ...it, isOn: isPlain && it.miss === this.miss()?.value }));
  });
  /** Whether the copy gives points in a way of its own. */
  protected readonly isOwn = computed(() => !this.presets().some(({ isOn }) => isOn));
  /** How far the slider goes. */
  protected readonly scale = computed(() =>
    scale(this.knobs(), Math.max(...this.presets().map(({ miss }) => miss), this.cost())),
  );
  /** Both players, with bars. */
  protected readonly rivals = computed(() => {
    const duel = this.duel();
    if (!duel) return [];
    const most = Math.max(duel.fast.points, duel.careful.points);
    const share = (points: number) => (most > 0 ? Math.max(0, (100 * points) / most) : 0);
    return [
      { ...duel.fast, name: 'Fast', colour: 'bg-searched', share: share(duel.fast.points) },
      { ...duel.careful, name: 'Careful', colour: 'bg-same', share: share(duel.careful.points) },
    ];
  });
  /** Who wins. */
  protected readonly verdict = computed(() => {
    const duel = this.duel();
    return duel ? verdict(duel, this.miss()?.value ?? 0) : '';
  });
  /** What a miss could cost so that nobody wins, if it does not cost that yet. */
  protected readonly fair = computed(() => {
    const level = this.duel()?.level ?? null;
    return this.miss() && level !== this.miss()?.value ? level : null;
  });

  /** Gives a setting another number. Nothing at all brings the old one back. */
  protected type(knob: Knob, box: HTMLInputElement): void {
    if (Number.isNaN(box.valueAsNumber)) box.value = String(knob.value);
    else this.set(knob, box.valueAsNumber);
  }

  /** Gives a setting another value. */
  protected set(knob: Knob, value: number): void {
    if (value !== knob.value) this.builder.add(turn(knob, value));
  }

  /** Lets a miss cost something and the accuracy multiply nothing, as one step. */
  protected use(cost: number): void {
    const all = [
      { knob: this.miss(), value: cost },
      { knob: this.accuracy(), value: 0 },
    ];
    const changes = all.flatMap(({ knob, value }) =>
      knob && knob.value !== value ? [turn(knob, value)] : [],
    );
    if (changes.length) this.builder.join(changes);
  }

  /** Finds a setting. */
  private find(what: Knob['what']): Knob | null {
    return this.knobs().find((knob) => knob.what === what) ?? null;
  }
}
