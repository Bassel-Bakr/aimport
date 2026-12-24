// The colours of the page.

import { Service, signal } from '@angular/core';

const KEY = 'theme';
const LIGHT = 'light';
const DARK = 'dark';

/** Shows the page in dark or light colours, and remembers which. */
@Service()
export class Theme {
  /** Whether the colours are light. */
  readonly isLight = signal(localStorage.getItem(KEY) === LIGHT);

  /** Shows the colours of last time. */
  constructor() {
    this.show();
  }

  /** Changes to the other colours. */
  toggle(): void {
    this.isLight.update((isLight) => !isLight);
    localStorage.setItem(KEY, this.isLight() ? LIGHT : DARK);
    this.show();
  }

  /** Tells the browser which colours to use. */
  private show(): void {
    document.documentElement.style.colorScheme = this.isLight() ? LIGHT : DARK;
  }
}
