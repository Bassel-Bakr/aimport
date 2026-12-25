// A setting.

import { Component, computed, inject, input } from '@angular/core';

import type { Field } from '../core/data';
import type { Steps } from '../core/steps';
import { Builder } from '../state/builder';
import { KNOWN } from '../state/panes';
import { Session } from '../state/session';
import { Names } from './names';
import { Wheel } from './wheel';

/** Shows a setting and changes it. */
@Component({
  selector: 'label[appSetting]',
  imports: [Names, Wheel],
  templateUrl: './setting-line.html',
  host: {
    class: 'grid items-center gap-2 py-0.5 ps-1.5',
    '[class]':
      "field().kind === 'text' ? 'grid-cols-[minmax(0,1fr)_10rem]' : 'grid-cols-[minmax(0,1fr)_7.5rem_2rem]'",
    '[title]': "tip() ? '' : field().key",
  },
})
export class SettingLine {
  /** The copy. */
  private readonly builder = inject(Builder);
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** The setting. */
  readonly field = input.required<Field>({ alias: 'appSetting' });
  /** The group that it belongs to. */
  readonly group = input.required<string>();
  /** The games, with the one of the copy first. */
  protected readonly games = computed(() => this.session.pair()?.games ?? []);
  /** What can be chosen. A value that is none of the usual ones stays possible. */
  protected readonly options = computed(() => {
    const { options, value } = this.field();
    return !options.length || options.includes(value) ? options : [value, ...options];
  });

  /** What it does, if it has a name of ours. Other names have their own tip. */
  protected readonly tip = computed(() => {
    const { key, label } = this.field();
    const setting = label && KNOWN.get(`${this.games()[0]}/${key}`);
    return setting ? `${label}\n${setting.text}\nIn the file: ${key}` : null;
  });

  /** How its number changes in steps, if it has one. */
  protected readonly steps = computed((): Steps | null => {
    const { kind, unit } = this.field();
    return ['number', 'whole'].includes(kind) ? { unit, isWhole: kind === 'whole' } : null;
  });

  /** Gives it another value. */
  protected change(value: string): void {
    const { key, value: old } = this.field();
    if (value !== old) this.builder.add({ do: 'set', group: this.group(), key, value });
  }

  /** Gives it another number. Nothing at all brings the old one back. */
  protected changeText(box: HTMLInputElement): void {
    if (this.steps() && !box.value) box.value = this.field().value;
    else this.change(box.value);
  }
}
