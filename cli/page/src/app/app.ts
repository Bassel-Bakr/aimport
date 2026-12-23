// The page.

import { Component, inject } from '@angular/core';

import { showTips } from './core/tips';
import { Browse } from './parts/browse';
import { Controls } from './parts/controls';
import { Editor } from './parts/editor';
import { Results } from './parts/results';
import { Stage } from './parts/stage';
import { Builder } from './state/builder';
import { Catalog } from './state/catalog';
import { isWeb } from './state/link';
import { Notice } from './state/notice';
import { Session } from './state/session';

/** The list or the copy on the left, and the pictures with everything about them on the right. */
@Component({
  selector: 'app-root',
  imports: [Browse, Controls, Editor, Results, Stage],
  templateUrl: './app.html',
})
export class App {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** What it says. */
  protected readonly notice = inject(Notice);

  /** Whether files are opened and downloaded. */
  protected readonly isWeb = isWeb;

  /** Reads the list. */
  constructor() {
    showTips();
    void inject(Catalog).refresh();
  }
}
