// What stays of a side that is closed: a bar with an icon for everything in it (docs/builder.md).

import { Component, Injector, afterNextRender, inject, input } from '@angular/core';

import { PANELS, type PanelId, type Side } from '../core/panels';
import { Builder } from '../state/builder';
import { Layout } from '../state/layout';
import { Panes, type Tab } from '../state/panes';

/** A page of the panel on the right, as somebody sees it. */
export interface TabLook {
  /** The page. */
  tab: Tab;
  /** Its name. */
  name: string;
  /** Its icon. */
  icon: string;
}

/** Opens a side again, with a panel or a page of it. */
@Component({
  selector: 'app-rail',
  templateUrl: './rail.html',
  host: { class: 'text-muted-foreground flex-col items-center gap-0.5 overflow-y-auto py-2' },
})
export class Rail {
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** The arrangement of the sides. */
  protected readonly layout = inject(Layout);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** What waits for the next picture. */
  private readonly injector = inject(Injector);
  /** What the panels are called. */
  protected readonly panels = PANELS;
  /** The side. */
  readonly side = input.required<Side>();
  /** The pages that it has besides the panels. */
  readonly tabs = input<TabLook[]>([]);

  /** Opens the side with a panel. */
  protected show(id: PanelId): void {
    this.layout.close(this.side(), false);
    this.layout.fold(id, true);
    const look = () => document.querySelector(`[data-panel=${id}]`)?.scrollIntoView();
    afterNextRender({ read: look }, { injector: this.injector });
  }
}
