// The copy that somebody edits, in place of the list.

import { Component, computed, inject } from '@angular/core';

import type { GroupKind, Item } from '../core/data';
import { type Vec3, each } from '../core/vectors';
import { Builder } from '../state/builder';
import { Panes } from '../state/panes';
import { Session } from '../state/session';
import { GroupFold } from './group-fold';

const ORDER: GroupKind[] = ['scenario', 'player', 'weapon', 'bot', 'movement', 'other'];
const ICONS: Record<Item['kind'], string> = {
  block: 'icon-[lucide--box]',
  mark: 'icon-[lucide--circle-dot]',
  spawn: 'icon-[lucide--map-pin]',
  zone: 'icon-[lucide--zap]',
};
const SIDES = ['ahead', 'right', 'up'];
const NUMBERS = [
  { key: 'middle', name: 'Middle', unit: 'cm', axes: SIDES },
  { key: 'size', name: 'Size', unit: 'cm', axes: SIDES },
  { key: 'turn', name: 'Turn', unit: '°', axes: ['roll', 'pitch', 'yaw'] },
] as const;

/** Changes a copy: its name, its map and its settings. */
@Component({
  selector: 'app-editor',
  imports: [GroupFold],
  templateUrl: './editor.html',
})
export class Editor {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** The groups of settings that the scenario uses, and the others. */
  protected readonly groups = computed(() => {
    const all = this.builder.sheet()?.groups ?? [];
    const groups = ORDER.flatMap((kind) => all.filter((group) => group.kind === kind));
    return Object.groupBy(groups, ({ is_used: isUsed }) => (isUsed ? 'used' : 'unused'));
  });
  /** The icon of the chosen item. */
  protected readonly icon = computed(() => {
    const chosen = this.builder.chosen();
    return chosen ? ICONS[chosen.kind] : '';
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
