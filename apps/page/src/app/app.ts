// The page.

import { DecimalPipe } from '@angular/common';
import {
  Component,
  type ElementRef,
  afterRenderEffect,
  computed,
  inject,
  viewChild,
} from '@angular/core';

import { showTips } from './core/tips';
import { Browse } from './parts/browse';
import { Controls } from './parts/controls';
import { Editor } from './parts/editor';
import { Export } from './parts/export';
import { Files } from './parts/files';
import { Help } from './parts/help';
import { Import } from './parts/import';
import { Numbers } from './parts/numbers';
import { ScorePage } from './parts/score';
import { Similar } from './parts/similar';
import { Playing } from './parts/playing';
import { Report } from './parts/report';
import { Stage } from './parts/stage';
import { Builder } from './state/builder';
import { Catalog } from './state/catalog';
import { isWeb } from './state/link';
import { News } from './state/news';
import { Notice } from './state/notice';
import { Panes, type Place, type Tab } from './state/panes';
import { Session } from './state/session';
import { Theme } from './state/theme';

/** The list or the copy on the left, the pictures in the middle, and everything about them on the right. */
@Component({
  selector: 'app-root',
  imports: [
    Browse,
    Controls,
    DecimalPipe,
    Editor,
    Export,
    Import,
    Files,
    Help,
    Numbers,
    ScorePage,
    Similar,
    Playing,
    Report,
    Stage,
  ],
  templateUrl: './app.html',
  host: {
    class: 'flex h-dvh flex-col',
    '(dragover)': 'allow($event)',
    '(drop)': 'drop($event)',
    '(window:hashchange)': 'panes.follow()',
  },
})
export class App {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** What it says. */
  protected readonly notice = inject(Notice);
  /** Whether there is something new. */
  protected readonly news = inject(News);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** The colours. */
  protected readonly theme = inject(Theme);
  /** Whether files are opened and downloaded. */
  protected readonly isWeb = isWeb;
  /** The panel about the scenario. */
  private readonly about = viewChild.required<ElementRef<HTMLElement>>('about');
  /** The halves of the page, for phones. */
  protected readonly places = computed((): { place: Place; name: string }[] => [
    { place: 'list', name: this.builder.isOn() ? 'Your copy' : 'Scenarios' },
    { place: 'stage', name: this.session.showsConversion() ? 'Conversion' : 'Watch' },
  ]);
  /** The pages of the panel on the right. Only a conversion has a report, and only the program knows other scenarios. */
  protected readonly tabs = computed((): { tab: Tab; name: string }[] => [
    ...(this.session.showsConversion() ? [{ tab: 'report', name: 'Report' } as const] : []),
    { tab: 'numbers', name: 'Numbers' },
    { tab: 'playing', name: 'Playing' },
    { tab: 'score', name: 'Score' },
    ...(isWeb ? [] : [{ tab: 'similar', name: 'Similar' } as const]),
  ]);
  /** The open page of the panel, or the first one if that is not there. */
  protected readonly tab = computed(() => {
    const [first, ...others] = this.tabs().map(({ tab }) => tab);
    return others.find((tab) => tab === this.panes.tab()) ?? first;
  });

  /** Reads the list, opens what the address names, and scrolls to the results of runs. */
  constructor() {
    showTips();
    this.panes.follow();
    void inject(Catalog).refresh();
    afterRenderEffect(() => {
      if (this.panes.runs()) this.about().nativeElement.scrollIntoView();
    });
  }

  /** Goes back from the help to the button that opened it. */
  protected closeHelp(button: HTMLElement): void {
    this.panes.showHelp(false);
    button.focus();
  }

  /** Lets files be dropped on the page. */
  protected allow(event: DragEvent): void {
    if (isWeb) event.preventDefault();
  }

  /** Opens dropped files. */
  protected drop(event: DragEvent): void {
    this.allow(event);
    const files = event.dataTransfer?.files;
    if (isWeb && files?.length) void this.session.open([...files]);
  }
}
