// Lets somebody show the installed KovaaKs to the browser version.

import { NgTemplateOutlet } from '@angular/common';
import { Component, computed, inject } from '@angular/core';

import { Game as Installed } from '../state/game';
import { Session } from '../state/session';

/** Offers the folder of the game, and says what comes from it. */
@Component({
  selector: 'app-game',
  imports: [NgTemplateOutlet],
  templateUrl: './game.html',
})
export class Game {
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** The game. */
  protected readonly game = inject(Installed);
  /** Whether nothing can be chosen now. */
  protected readonly isBusy = computed(() => this.game.isReading() || this.session.run() !== null);

  /** Takes what somebody has chosen, and lets the same be chosen again. */
  protected choose(chosen: HTMLInputElement): void {
    if (chosen.files?.length) void this.game.choose([...chosen.files]);
    chosen.value = '';
  }
}
