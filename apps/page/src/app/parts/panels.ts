// The panels of a side of the editor, in the order that somebody gave them (docs/builder.md).

import {
  Component,
  ElementRef,
  EnvironmentInjector,
  afterNextRender,
  inject,
  input,
} from '@angular/core';

import { PANELS, type PanelId, type Side } from '../core/panels';
import { Builder } from '../state/builder';
import { Layout } from '../state/layout';
import { Details } from './details';
import { MapItems } from './map-items';
import { Points } from './points';
import { Saving } from './saving';
import { Settings } from './settings';

const CLOSE = 48;
const SCROLL = 12;

/** Returns the panels of a side on the page, without the one that is dragged. */
const sectionsIn = (side: Element): HTMLElement[] => [
  ...side.querySelectorAll<HTMLElement>('[data-panel]:not([data-held])'),
];

/** Shows the panels of a side, and lets somebody fold and move them. */
@Component({
  selector: 'app-panels',
  imports: [Details, MapItems, Points, Saving, Settings],
  templateUrl: './panels.html',
  host: { class: 'flex flex-col gap-2.5 text-sm *:shrink-0', '[attr.data-side]': 'side()' },
})
export class Panels {
  /** The copy. */
  private readonly builder = inject(Builder);
  /** The arrangement of the sides. */
  protected readonly layout = inject(Layout);
  /** What waits for the next picture, even if the last panel leaves this side. */
  private readonly injector = inject(EnvironmentInjector);
  /** Its own element. */
  private readonly own = inject<ElementRef<HTMLElement>>(ElementRef).nativeElement;
  /** What the panels are called. */
  protected readonly panels = PANELS;
  /** The side. */
  readonly side = input.required<Side>();

  /** Returns what stands behind the name of a panel: the name of its only settings, or how many there are. */
  protected aside(id: PanelId): string {
    const groups = this.builder.sheet()?.groups ?? [];
    if (id === 'scenario') return '';
    if (id === 'points') return String(this.builder.figures().length || '');
    if (id === 'unused') return String(groups.filter((group) => !group.is_used).length);
    const own = groups.filter((group) => group.is_used && group.kind === id);
    return own.length > 1 ? String(own.length) : (own[0]?.name ?? '');
  }

  /** Takes a panel with the mouse. */
  protected hold(id: PanelId, event: PointerEvent): void {
    if (event.button !== 0 || !(event.currentTarget instanceof HTMLElement)) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const next = event.currentTarget.closest('[data-panel]')?.nextElementSibling;
    const before = next instanceof HTMLElement ? (next.dataset['panel'] as PanelId) : undefined;
    this.layout.drop.set({ id, side: this.side(), before: before ?? null });
  }

  /** Shows where the panel would go. */
  protected drag({ clientX, clientY }: PointerEvent): void {
    const drop = this.layout.drop();
    if (!drop) return;
    const sides = [...document.querySelectorAll<HTMLElement>('[data-side]')];
    const target = sides.find((side) => {
      const { left, right, width } = side.getBoundingClientRect();
      return width && clientX >= left && clientX <= right;
    });
    if (!target) return;
    this.scroll(target, clientY);
    const next = sectionsIn(target).find((section) => {
      const { top, height } = section.getBoundingClientRect();
      return clientY < top + height / 2;
    });
    const before = (next?.dataset['panel'] ?? null) as PanelId | null;
    this.layout.drop.set({ ...drop, side: target.dataset['side'] as Side, before });
  }

  /** Scrolls a side while the mouse is at its end. */
  private scroll(side: HTMLElement, y: number): void {
    const box = side.closest('.overflow-y-auto');
    if (!box) return;
    const { top, bottom } = box.getBoundingClientRect();
    if (y < top + CLOSE) box.scrollBy(0, -SCROLL);
    if (y > bottom - CLOSE) box.scrollBy(0, SCROLL);
  }

  /** Drops the panel. */
  protected letGo(): void {
    const drop = this.layout.drop();
    this.layout.drop.set(null);
    if (drop) this.layout.move(drop);
  }

  /** Moves a panel with the arrow keys. Its handle keeps the focus. */
  protected press(id: PanelId, event: KeyboardEvent): void {
    if (event.key === 'Escape') this.layout.drop.set(null);
    if (!this.layout.nudge(id, event.key)) return;
    event.preventDefault();
    const page = this.own.ownerDocument;
    const focus = () => page.querySelector<HTMLElement>(`[data-panel=${id}] button`)?.focus();
    afterNextRender({ read: focus }, { injector: this.injector });
  }
}
