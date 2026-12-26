// The licenses of the software in the app.

import { Component, signal } from '@angular/core';

/** The file with all of them. Only builds for others have it. */
const FILE = 'LICENSES.txt';

/** What stands there without that file. */
const NONE = 'This build has no file with the licenses.';

/** Shows all licenses once somebody opens them. */
@Component({
  selector: 'app-licenses',
  template: `<details class="mt-4" (toggle)="load()">
    <summary class="cursor-pointer font-medium">All licenses</summary>
    <pre class="text-soft mt-3 overflow-x-auto text-xs leading-relaxed">{{ text() }}</pre>
  </details>`,
})
export class Licenses {
  /** The text, or nothing until it is there. */
  protected readonly text = signal('');

  /** Gets the text, once. */
  protected async load(): Promise<void> {
    if (this.text()) return;
    const answer = await fetch(FILE).catch(() => null);
    this.text.set(answer?.ok ? await answer.text() : NONE);
  }
}
