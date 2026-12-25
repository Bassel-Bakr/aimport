// A panel with settings.

import { Component, computed, inject, input } from '@angular/core';

import type { PanelId } from '../core/panels';
import { Builder } from '../state/builder';
import { GroupBody } from './group-body';
import { GroupFold } from './group-fold';

/** Shows the settings of a kind, or those that the scenario does not use. */
@Component({
  selector: 'app-settings',
  imports: [GroupBody, GroupFold],
  template: `
    @if (only(); as group) {
      <app-group [group]="group" />
    } @else {
      @for (group of groups(); track group.id) {
        <details [appGroup]="group"></details>
      }
    }
  `,
  host: { class: '-mx-1.5 block' },
})
export class Settings {
  /** The copy. */
  private readonly builder = inject(Builder);
  /** The panel. */
  readonly panel = input.required<PanelId>();
  /** Its groups. */
  protected readonly groups = computed(() => {
    const groups = this.builder.sheet()?.groups ?? [];
    const isUnused = this.panel() === 'unused';
    return groups.filter((group) =>
      isUnused ? !group.is_used : group.is_used && group.kind === this.panel(),
    );
  });
  /** The only group, which needs no heading of its own. */
  protected readonly only = computed(() => {
    const groups = this.groups();
    return groups.length === 1 && this.panel() !== 'unused' ? groups[0] : null;
  });
}
