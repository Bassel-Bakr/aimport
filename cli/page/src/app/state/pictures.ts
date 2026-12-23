// The pictures and their camera.

import { Service } from '@angular/core';

import type { Vec3 } from '../core/vectors';
import type { View } from '../core/view';

/** Holds what changes with each picture. Nothing here makes Angular draw something again. */
@Service()
export class Pictures {
  /** Both pictures: the scenario and its conversion. */
  views: View[] = [];
  /** The camera, measured from the eyes of the player. */
  readonly camera = {
    offset: [0, 0, 0] as Vec3,
    yaw: 0,
    pitch: 0,
    highest: null as number | null,
  };
  /** The keys that are held. */
  readonly keys = new Set<string>();
}
