// Everything under the pictures that changes how they are shown.

import { DecimalPipe } from '@angular/common';
import { Component, inject } from '@angular/core';

import type { Mouse } from '../core/run';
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

/** A setting of the mouse. */
interface Setting {
  /** Its key. */
  key: keyof Mouse;
  /** Its name. */
  name: string;
  /** Its lowest value. */
  min: number;
  /** Its highest value. */
  max: number;
  /** Its smallest step. */
  step: number;
}

/** Changes the time, the camera, the bots, the seed and the mouse. */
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
    { mode: 'eyes', name: "Player's view", icon: 'icon-[lucide--eye]' },
    { mode: 'above', name: 'From above', icon: 'icon-[lucide--map]' },
    { mode: 'bot', name: 'Follow a bot', icon: 'icon-[lucide--bot]' },
  ];
  /** The settings of the mouse. */
  protected readonly settings: Setting[] = [
    { key: 'dpi', name: 'DPI', min: 50, max: 50000, step: 50 },
    { key: 'cm', name: 'cm/360', min: 1, max: 500, step: 0.1 },
    { key: 'field', name: 'FOV', min: 40, max: 150, step: 1 },
  ];
  /** When bots can die. */
  protected readonly lives = [
    { value: 0, name: 'Bots never die' },
    { value: 0.5, name: 'Bots die after 0.5 s' },
    { value: 1, name: 'Bots die after 1 s' },
    { value: 3, name: 'Bots die after 3 s' },
  ];
}
