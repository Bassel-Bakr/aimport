// Everything under the pictures that changes how they are shown.

import { DecimalPipe } from '@angular/common';
import { Component, inject } from '@angular/core';

import { TIME, around, moved } from '../core/stretch';
import { Panes } from '../state/panes';
import { type Mode, Session } from '../state/session';
import { Wheel } from './wheel';

/** A button with an icon for a camera. */
interface Camera {
  /** From where the pictures are taken. */
  mode: Mode;
  /** Its name. */
  name: string;
  /** Its icon. */
  icon: string;
}

/** Half the width of the knob of a slider in pixels, by which its middle stays away from both ends. */
const KNOB = 8;

/** Changes the time, the camera, the bots and the seed. */
@Component({
  selector: 'app-controls',
  imports: [DecimalPipe, Wheel],
  templateUrl: './controls.html',
})
export class Controls {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** Both ends of a stretch. */
  protected readonly ends = [
    { side: 0, name: 'Start of the stretch' },
    { side: 1, name: 'End of the stretch' },
  ];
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

  /** Marks a stretch around the time in the pictures, or clears it. */
  protected mark(): void {
    const { stretch, time } = this.session;
    stretch.update((old) => (old ? null : around(time())));
  }

  /** Returns where a time is on the slider. */
  protected place(time: number): string {
    return `calc(${KNOB}px + ${time / TIME} * (100% - ${2 * KNOB}px))`;
  }

  /** Moves an end of the stretch, and shows the pictures there. */
  protected set(side: number, time: number): void {
    const old = this.session.stretch();
    if (!old || Number.isNaN(time)) return;
    const stretch = moved(old, side, time);
    this.session.stretch.set(stretch);
    this.session.time.set(side ? Math.max(stretch[0], stretch[1] - 1) : stretch[0]);
  }

  /** Changes an end of the stretch by its number. */
  protected type(side: number, input: HTMLInputElement): void {
    this.set(side, input.valueAsNumber);
    input.value = String(this.session.stretch()?.[side] ?? '');
  }

  /** Drags an end of the stretch along the slider. */
  protected drag(side: number, event: PointerEvent, slider: HTMLElement): void {
    if (!event.buttons || !(event.target instanceof Element)) return;
    event.target.setPointerCapture(event.pointerId);
    const { left, width } = slider.getBoundingClientRect();
    this.set(side, (TIME * (event.clientX - left - KNOB)) / (width - 2 * KNOB));
  }
}
