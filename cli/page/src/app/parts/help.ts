// The help.

import { Component, signal } from '@angular/core';

import { PAGES } from '../core/pages.gen';

/** Opens the pages of the help over everything else. */
@Component({
  selector: 'app-help',
  templateUrl: './help.html',
})
export class Help {
  /** All pages. */
  protected readonly pages = PAGES;
  /** The page that is shown. */
  protected readonly page = signal(PAGES[0]);
}
