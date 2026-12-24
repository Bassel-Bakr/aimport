// Everything under the pictures that changes how they are shown.

import { DecimalPipe } from '@angular/common';
import { Component, inject } from '@angular/core';

import { type Mode, Session } from '../state/session';

/** A button with an icon for a camera. */
interface Camera {
  /** From where the pictures are taken. */
  mode: Mode;
  /** Its name. */
  name: string;
  /** Its icon. */
  icon: string;
}

/** Changes the time, the camera, the bots and the seed. */
@Component({
  selector: 'app-controls',
  imports: [DecimalPipe],
  templateUrl: './controls.html',
})
export class Controls {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** How fast the time can go. */
  protected readonly speeds = [
    { value: 0.25, name: '¼×' },
    { value: 0.5, name: '½×' },
    { value: 1, name: '1×' },
    { value: 2, name: '2×' },
  ];
  /** The cameras. */
  protected readonly cameras: Camera[] = [
    { mode: 'eyes', name: 'Player', icon: 'icon-[lucide--eye]' },
    { mode: 'above', name: 'Above', icon: 'icon-[lucide--map]' },
    { mode: 'bot', name: 'Bot', icon: 'icon-[lucide--bot]' },
  ];
  /** When bots can die. */
  protected readonly lives = [
    { value: 0, name: 'Bots never die' },
    { value: 0.5, name: 'Die after 0.5 s' },
    { value: 1, name: 'Die after 1 s' },
    { value: 3, name: 'Die after 3 s' },
  ];
}
