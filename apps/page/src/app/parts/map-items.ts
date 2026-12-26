// What is in the map of a copy.

import { DecimalPipe } from '@angular/common';
import { Component, computed, inject } from '@angular/core';

import type { Item } from '../core/data';
import { ringOf } from '../core/figure';
import { inFrontOf, sideOf } from '../core/forming';
import { isPhoto, titleOf } from '../core/source';
import { type Vec3, each } from '../core/vectors';
import { Builder, type Root } from '../state/builder';
import { Layout } from '../state/layout';
import { Panes } from '../state/panes';
import { Session } from '../state/session';
import { UpdateMap } from './update-map';
import { Wheel } from './wheel';

const ICONS: Record<Item['kind'], string> = {
  block: 'icon-[lucide--box]',
  mark: 'icon-[lucide--circle-dot]',
  spawn: 'icon-[lucide--map-pin]',
  zone: 'icon-[lucide--zap]',
};
const SIDES = ['ahead', 'right', 'up'];
const NUMBERS = [
  { key: 'middle', name: 'Middle', unit: 'cm', step: 10, axes: SIDES },
  { key: 'size', name: 'Size', unit: 'cm', step: 10, axes: SIDES },
  { key: 'turn', name: 'Turn', unit: '°', step: 5, axes: ['roll', 'pitch', 'yaw'] },
] as const;

/** Adds things to the map, and changes the chosen one. */
@Component({
  selector: 'app-map',
  imports: [DecimalPipe, UpdateMap, Wheel],
  templateUrl: './map-items.html',
  host: { class: 'flex flex-col gap-3' },
})
export class MapItems {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** Which panels are open. */
  private readonly layout = inject(Layout);
  /** The icon of the chosen item. */
  protected readonly icon = computed(() => {
    const chosen = this.builder.chosen();
    return chosen ? ICONS[chosen.kind] : '';
  });
  /** Whether the chosen item is a wall that a shape can replace. The floor and the ceiling are none. */
  protected readonly canReplace = computed(() => {
    const chosen = this.builder.chosen();
    const eyes = this.session.pair()?.scenes[0].eyes;
    if (!chosen?.can_hide || !eyes) return false;
    const side = sideOf(chosen, eyes);
    return !!side && side.wall[1] > Math.min(...chosen.size);
  });
  /** The numbers of the chosen item. */
  protected readonly numbers = computed(() => {
    const chosen = this.builder.chosen();
    if (!chosen) return [];
    const rows = NUMBERS.filter(({ key }) => key !== 'size' || chosen.can_size);
    return rows.map((row) => ({
      ...row,
      values: chosen[row.key].map((value) => Number(value.toFixed(2))),
    }));
  });

  /** Returns what somebody calls a mesh. */
  protected titled({ root }: { root: Root | null }): string {
    return (root && titleOf(root.source)) || 'Mesh';
  }

  /** Brings the chosen shape to where the upper picture looks. */
  protected bring(): void {
    const { source } = this.builder.root() ?? {};
    if (source && !isPhoto(source)) {
      this.panes.shape.set('bring');
      return;
    }
    const chosen = this.builder.chosen();
    const eyes = this.session.pair()?.scenes[0].eyes;
    const aim = chosen && eyes && this.builder.aim(eyes, this.session.showsClips(), chosen);
    if (aim) this.builder.place({ ...chosen, middle: inFrontOf(chosen, aim) });
  }

  /** Puts copies of the chosen item into a circle around it, and shows their settings. */
  protected surround(): void {
    const chosen = this.builder.chosen();
    if (!chosen || this.builder.isStale) return;
    this.builder.form(ringOf(chosen));
    this.layout.fold('points', true);
  }

  /** Opens the settings of a shape. */
  protected rework(id: string): void {
    this.builder.choose(id);
    this.panes.shape.set('edit');
  }

  /** Changes a number of the chosen item. */
  protected change(key: 'middle' | 'size' | 'turn', axis: number, input: HTMLInputElement): void {
    const chosen = this.builder.chosen();
    if (!chosen) return;
    if (!input.value) {
      input.value = String(Number(chosen[key][axis].toFixed(2)));
      return;
    }
    const wanted: Vec3 = each(chosen[key], (value, i) =>
      i === axis ? input.valueAsNumber : value,
    );
    this.builder.place({ ...chosen, [key]: wanted });
  }
}
