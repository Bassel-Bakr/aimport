// Settings that belong together.

import { Component, computed, inject, input } from '@angular/core';

import type { Group, GroupKind } from '../core/data';
import { Builder } from '../state/builder';
import { ListFold } from './list-fold';
import { SettingLine } from './setting-line';

const KINDS: Record<GroupKind, { name: string; icon: string }> = {
  scenario: { name: 'Scenario', icon: 'icon-[lucide--sliders-horizontal]' },
  player: { name: 'Player', icon: 'icon-[lucide--user]' },
  weapon: { name: 'Weapon', icon: 'icon-[lucide--crosshair]' },
  bot: { name: 'Bot', icon: 'icon-[lucide--bot]' },
  movement: { name: 'Movement', icon: 'icon-[lucide--move]' },
  other: { name: 'Other', icon: 'icon-[lucide--file-text]' },
};

/** Shows the settings of a group, with the usual ones first, and its lists. */
@Component({
  selector: 'details[appGroup]',
  imports: [ListFold, SettingLine],
  templateUrl: './group-fold.html',
  host: {
    class: 'fold',
    '[open]': 'isOpen()',
    '(toggle)': 'builder.fold(group().id, $any($event.target).open)',
  },
})
export class GroupFold {
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** The group. */
  readonly group = input.required<Group>({ alias: 'appGroup' });
  /** Whether it is open. */
  protected readonly isOpen = computed(() => this.builder.open().has(this.group().id));
  /** The key of the other settings among what is open. */
  protected readonly rest = computed(() => `${this.group().id}/more`);
  /** What it is about. */
  protected readonly kind = computed(() => KINDS[this.group().kind]);
  /** The settings that people usually change. If there are none, all are shown at once. */
  protected readonly usual = computed(() => {
    const { fields } = this.group();
    const usual = fields.filter(({ label }) => label);
    return usual.length ? usual : fields;
  });
  /** The others. */
  protected readonly more = computed(() => {
    const { fields } = this.group();
    return fields.length === this.usual().length ? [] : fields.filter(({ label }) => !label);
  });
}
