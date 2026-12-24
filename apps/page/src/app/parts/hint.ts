// Explains a setting.

import { Component, input } from '@angular/core';

/** Shows a question mark, and an explanation while somebody points at it or taps it. */
@Component({
  selector: 'app-hint',
  host: { class: 'inline-flex align-middle' },
  template: `
    <span
      class="icon icon-[lucide--circle-help] text-muted-foreground hover:text-foreground cursor-help text-sm"
      role="note"
      tabindex="0"
      [attr.aria-label]="text()"
      [attr.data-tip]="
        name() +
        '
' +
        text()
      "
      (click)="$event.preventDefault()"
    ></span>
  `,
})
export class Hint {
  /** The name of the setting. */
  readonly name = input.required<string>();
  /** What it does. */
  readonly text = input.required<string>();
}
