// The button that opens files.

import { Component, inject, input } from '@angular/core';

import { Session } from '../state/session';

/** Lets somebody choose files in the browser version. */
@Component({
  selector: 'app-files',
  templateUrl: './files.html',
})
export class Files {
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** The class for how the button looks. */
  readonly look = input.required<string>();

  /** Opens files, and lets the same ones be chosen again. */
  protected open(chosen: HTMLInputElement): void {
    if (chosen.files?.length) void this.session.open([...chosen.files]);
    chosen.value = '';
  }
}
