// The settings of a group.

import { Component, computed, inject, input } from '@angular/core';

import type { Group } from '../core/data';
import { Builder } from '../state/builder';
import { ListFold } from './list-fold';
import { SettingLine } from './setting-line';

/** Shows the settings of a group, with the usual ones first, and its lists. */
@Component({
  selector: 'app-group',
  imports: [ListFold, SettingLine],
  templateUrl: './group-body.html',
  host: { class: 'block' },
})
export class GroupBody {
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** The group. */
  readonly group = input.required<Group>();
  /** The key of the other settings among what is open. */
  protected readonly rest = computed(() => `${this.group().id}/more`);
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
