// A list of things with settings, such as the bots of a scenario.

import { Component, computed, inject, input } from '@angular/core';

import type { List } from '../core/data';
import { Builder } from '../state/builder';
import { SettingLine } from './setting-line';

const ICONS: Partial<Record<string, string>> = {
  Bots: 'icon-[lucide--users]',
  Events: 'icon-[lucide--zap]',
  RecoilPattern: 'icon-[lucide--spline]',
};

/** Shows a list. Its entries can have lists too. */
@Component({
  selector: 'details[appList]',
  imports: [SettingLine],
  templateUrl: './list-fold.html',
  host: {
    class: 'fold',
    '[open]': 'isOpen()',
    '(toggle)': 'builder.fold(own(), $any($event.target).open)',
  },
})
export class ListFold {
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** The list. */
  readonly list = input.required<List>({ alias: 'appList' });
  /** The group that it belongs to. */
  readonly group = input.required<string>();
  /** The way to it, because an entry can have lists of the same name. */
  readonly path = input.required<string>();
  /** Its key among what is open. */
  protected readonly own = computed(() => `${this.path()}/${this.list().key}`);
  /** Whether it is open. */
  protected readonly isOpen = computed(() => this.builder.open().has(this.own()));
  /** Its icon. */
  protected readonly icon = computed(() => ICONS[this.list().key] ?? 'icon-[lucide--list]');

  /** Adds an entry, which is open at once. */
  protected grow(): void {
    this.builder.fold(`${this.own()}/${this.list().entries.length}`, true);
    this.builder.resize({ do: 'grow', group: this.group(), list: this.list().key });
  }

  /** Removes an entry. */
  protected shrink(index: number): void {
    this.builder.resize({ do: 'shrink', group: this.group(), list: this.list().key, index });
  }
}
