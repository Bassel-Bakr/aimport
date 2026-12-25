// Settings that belong together.

import { Component, computed, inject, input } from '@angular/core';

import type { Group } from '../core/data';
import { PANELS } from '../core/panels';
import { Builder } from '../state/builder';
import { GroupBody } from './group-body';

/** Opens and folds the settings of a group. */
@Component({
  selector: 'details[appGroup]',
  imports: [GroupBody],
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
  /** What it is about. */
  protected readonly kind = computed(() => PANELS[this.group().kind]);
}
