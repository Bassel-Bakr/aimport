// The scenarios that are like the open one.

import { DecimalPipe, PercentPipe } from '@angular/common';
import { Component, computed, effect, inject, linkedSignal, untracked } from '@angular/core';

import { ASPECTS } from '../core/likeness';
import { Catalog } from '../state/catalog';
import { Likes } from '../state/likes';
import { Session } from '../state/session';

/** How many are listed at first, and how many more each time. */
const COUNT = 10;

/** Lists the scenarios that are like the open one. */
@Component({
  selector: 'app-similar',
  imports: [DecimalPipe, PercentPipe],
  templateUrl: './similar.html',
})
export class Similar {
  /** The list of all scenarios. */
  protected readonly catalog = inject(Catalog);
  /** The open scenario. */
  protected readonly session = inject(Session);
  /** What finds them. */
  protected readonly likes = inject(Likes);
  /** What can be compared. */
  protected readonly aspects = ASPECTS;
  /** How many are listed. Another scenario starts anew. */
  protected readonly count = linkedSignal({ source: this.session.id, computation: () => COUNT });
  /** Those that are listed. */
  protected readonly matches = computed(() => this.likes.matches()?.slice(0, this.count()) ?? []);
  /** Whether there are more. */
  protected readonly hasMore = computed(() => (this.likes.matches()?.length ?? 0) > this.count());

  /** Looks at all scenarios, and again when the list or the copy changes. */
  constructor() {
    effect(() => {
      if (this.session.pair()) untracked(() => void this.likes.look());
    });
    effect(() => {
      if (this.catalog.all().length) untracked(() => void this.likes.load());
    });
  }

  /** Lists more. */
  protected more(): void {
    this.count.update((count) => count + COUNT);
  }
}
