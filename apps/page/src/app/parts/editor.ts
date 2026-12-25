// The copy that somebody edits, in place of the list.

import { Component, inject } from '@angular/core';

import { Builder } from '../state/builder';
import { Layout } from '../state/layout';
import { Session } from '../state/session';
import { Panels } from './panels';

/** Changes a copy: its name, its map and its settings. */
@Component({
  selector: 'app-editor',
  imports: [Panels],
  templateUrl: './editor.html',
})
export class Editor {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** The arrangement of the sides. */
  protected readonly layout = inject(Layout);
}
