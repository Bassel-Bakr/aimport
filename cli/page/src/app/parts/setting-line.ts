// A setting.

import { Component, computed, inject, input } from '@angular/core';

import type { Field } from '../core/data';
import { Builder } from '../state/builder';

/** Shows a setting and changes it. */
@Component({
  selector: 'label[appSetting]',
  templateUrl: './setting-line.html',
  host: {
    class: 'grid items-center gap-2 py-0.5 ps-1.5',
    '[class]':
      "field().kind === 'text' ? 'grid-cols-[minmax(0,2fr)_minmax(0,3fr)]' : 'grid-cols-[minmax(0,1fr)_7.5rem_2rem]'",
    '[title]': 'field().key',
  },
})
export class SettingLine {
  /** The copy. */
  private readonly builder = inject(Builder);
  /** The setting. */
  readonly field = input.required<Field>({ alias: 'appSetting' });
  /** The group that it belongs to. */
  readonly group = input.required<string>();
  /** What can be chosen. A value that is none of the usual ones stays possible. */
  protected readonly options = computed(() => {
    const { options, value } = this.field();
    return !options.length || options.includes(value) ? options : [value, ...options];
  });

  /** Gives it another value. */
  protected change(value: string): void {
    const { key, value: old } = this.field();
    if (value !== old) this.builder.add({ do: 'set', group: this.group(), key, value });
  }

  /** Gives it another number. Nothing at all brings the old one back. */
  protected changeText(box: HTMLInputElement): void {
    const { kind, value } = this.field();
    if (kind === 'number' && !box.value) box.value = value;
    else this.change(box.value);
  }
}
