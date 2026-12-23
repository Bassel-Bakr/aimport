// What the page says above the pictures.

import { Service, signal } from '@angular/core';

/** Says how things go. */
@Service()
export class Notice {
  /** What it says. */
  readonly text = signal(
    'It is converted in memory. Nothing is installed until you press Install.',
  );
  /** Whether something went wrong. */
  readonly isWrong = signal(false);

  /** Says something. */
  say(text: string): void {
    this.text.set(text);
    this.isWrong.set(false);
  }

  /** Says what went wrong. */
  complain(error: unknown): void {
    this.text.set(error instanceof Error ? error.message : String(error));
    this.isWrong.set(true);
  }
}
