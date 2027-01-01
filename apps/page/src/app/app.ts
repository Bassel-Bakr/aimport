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

import { issueLink } from './core/issue';
import { RELEASES } from './core/pages.gen';
import type { Side } from './core/panels';
import { showTips } from './core/tips';
import { Browse } from './parts/browse';
import { Controls } from './parts/controls';
import { Editor } from './parts/editor';
import { Export } from './parts/export';
import { Files } from './parts/files';
import { Help } from './parts/help';
import { Edge } from './parts/edge';
import { Import } from './parts/import';
import { Numbers } from './parts/numbers';
import { ScorePage } from './parts/score';
import { Panels } from './parts/panels';
import { Rail, type TabLook } from './parts/rail';
import { Similar } from './parts/similar';
import { Playing } from './parts/playing';
import { Report } from './parts/report';
import { Stage } from './parts/stage';
import { Builder } from './state/builder';
import { Catalog } from './state/catalog';
import { Layout } from './state/layout';
import { Game } from './state/game';
import { isWeb } from './state/link';
import { Motion } from './state/motion';
import { News } from './state/news';
import { Notice } from './state/notice';
import { Panes, type Place, type Tab } from './state/panes';
import { Session } from './state/session';
import { Theme } from './state/theme';

const TABS: TabLook[] = [
  { tab: 'report', name: 'Report', icon: 'icon-[lucide--clipboard-list]' },
  { tab: 'numbers', name: 'Numbers', icon: 'icon-[lucide--chart-no-axes-column]' },
  { tab: 'playing', name: 'Playing', icon: 'icon-[lucide--gamepad-2]' },
  { tab: 'score', name: 'Score', icon: 'icon-[lucide--trophy]' },
  { tab: 'similar', name: 'Similar', icon: 'icon-[lucide--scan-search]' },
];
const CLOSED = '3rem';
const ARCHIVE = /\.pak$/iu;
const MOST: Record<Side, string> = { left: 'max(22rem, 36vw)', right: 'max(25rem, 36vw)' };

/** The list or the copy on the left, the pictures in the middle, and everything about them on the right. */
@Component({
  selector: 'app-root',
  imports: [
    Browse,
    Controls,
    DecimalPipe,
    Edge,
    Editor,
    Export,
    Import,
    Files,
    Help,
    Numbers,
    ScorePage,
    Similar,
    Panels,
    Playing,
    Rail,
    Report,
    Stage,
  ],
  templateUrl: './app.html',
  host: {
    class: 'flex h-dvh flex-col',
    '(dragover)': 'allow($event)',
    '(drop)': 'drop($event)',
    '(window:popstate)': 'panes.follow()',
  },
})
export class App {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** What it says. */
  protected readonly notice = inject(Notice);
  /** The installed game, which somebody can drop on the page. */
  private readonly game = inject(Game);
  /** Whether there is something new. */
  protected readonly news = inject(News);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** The arrangement of the sides. */
  protected readonly layout = inject(Layout);
  /** What animates the tips of settings. */
  private readonly motion = inject(Motion);
  /** The colours. */
  protected readonly theme = inject(Theme);
  /** Whether files are opened and downloaded. */
  protected readonly isWeb = isWeb;
  /** The address of the form for a mistake. */
  protected readonly issue = computed(() =>
    issueLink({
      version: RELEASES[0].version,
      games: this.session.showsConversion() ? this.session.games() : [],
      error: this.notice.isWrong() ? this.notice.text() : '',
    }),
  );
  /** The panel about the scenario. */
  private readonly about = viewChild.required<ElementRef<HTMLElement>>('about');
  /** The halves of the page, for phones. */
  protected readonly places = computed((): { place: Place; name: string }[] => [
    { place: 'list', name: this.builder.isOn() ? 'Your copy' : 'Scenarios' },
    { place: 'stage', name: this.session.showsConversion() ? 'Conversion' : 'Watch' },
  ]);
  /** The pages of the panel on the right. Only a conversion has a report, and only the program knows other scenarios. */
  protected readonly tabs = computed((): TabLook[] =>
    TABS.filter(
      ({ tab }) =>
        (tab !== 'report' || this.session.showsConversion()) && (tab !== 'similar' || !isWeb),
    ),
  );
  /** The open page of the panel, or the first one if that is not there. */
  protected readonly tab = computed(() => {
    const [first, ...others] = this.tabs().map(({ tab }) => tab);
    return others.find((tab) => tab === this.panes.tab()) ?? first;
  });

  /** Reads the list, opens what the address names, and scrolls to the results of runs. */
  constructor() {
    showTips((place, isThere) => this.motion.picture(place, isThere));
    this.panes.follow();
    void inject(Catalog).refresh();
    afterRenderEffect(() => {
      if (this.panes.runs()) this.about().nativeElement.scrollIntoView();
    });
  }

  /** Returns the width of a side. The pictures always keep some room. */
  protected column(side: Side): string {
    if (this.layout.isClosed(side)) return CLOSED;
    return `min(${this.layout.widths()[side]}px, ${MOST[side]})`;
  }

  /** Opens a page of the panel on the right. */
  protected show(tab: Tab): void {
    this.panes.tab.set(tab);
    this.layout.close('right', false);
  }

  /** Goes back from the help to the button that opened it. */
  protected closeHelp(button: HTMLElement): void {
    this.panes.show(null);
    button.focus();
  }

  /** Lets files be dropped on the page. */
  protected allow(event: DragEvent): void {
    if (isWeb) event.preventDefault();
  }

  /** Opens dropped files, or looks for the installed game in a dropped folder. */
  protected drop(event: DragEvent): void {
    this.allow(event);
    const { files, items } = event.dataTransfer ?? {};
    if (!isWeb || !files?.length) return;
    const entries = [...(items ?? [])].map((item) => item.webkitGetAsEntry());
    const folder = entries.find((entry) => entry?.isDirectory);
    const all = [...files];
    if (folder) void this.game.enter(folder as FileSystemDirectoryEntry);
    else if (all.some(({ name }) => ARCHIVE.test(name))) void this.game.choose(all);
    else void this.session.open(all);
  }
}
