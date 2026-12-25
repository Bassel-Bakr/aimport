// The name of a copy, and what saves it.

import { Component, inject } from '@angular/core';

import { Builder } from '../state/builder';

/** Names and saves a copy. */
@Component({
  selector: 'app-saving',
  templateUrl: './saving.html',
  host: { class: 'flex flex-col gap-3' },
})
export class Saving {
  /** The copy. */
  protected readonly builder = inject(Builder);
}
