// Gives a copy with an old map the format that has room for everything.

import { Component, inject } from '@angular/core';

import { Builder } from '../state/builder';

/** Says what an old map cannot have, and updates it when somebody wants that. */
@Component({
  selector: 'app-update-map',
  template: `
    <p class="text-muted-foreground text-xs leading-relaxed">
      This map is in the old format of KovaaKs, which has no room for props, photos, text labels and
      waypoints. An update keeps all blocks, spawn points and paths. Only what KovaaKs ignores goes
      away, such as the sky and the materials. The file gets larger.
    </p>
    <button class="btn btn-outline btn-sm" type="button" (click)="update()">
      <span class="icon icon-[lucide--arrow-up-from-line]"></span>Update this map
    </button>
  `,
  host: { class: 'flex flex-col gap-2 rounded-lg border p-3' },
})
export class UpdateMap {
  /** The copy. */
  private readonly builder = inject(Builder);

  /** Updates the map. */
  protected update(): void {
    this.builder.rebuild([{ do: 'update' }]);
  }
}
