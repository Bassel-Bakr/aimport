// The help.

import {
  Component,
  type ElementRef,
  Injector,
  afterNextRender,
  computed,
  inject,
  output,
  signal,
  viewChild,
} from '@angular/core';

import { NAMES, type Page, SITE } from '../core/address';
import { type Result, count, find } from '../core/features';
import { LOOKS } from '../core/looks';
import { ABOUT, CREDITS, ENDS, GROUPS, INTRO, NOTE, RELEASES, SECTIONS } from '../core/pages.gen';
import { KINDS } from '../core/releases';
import { addressOf, seek } from '../core/settings';
import { isWeb } from '../state/link';
import { News } from '../state/news';
import { Panes } from '../state/panes';
import { Licenses } from './licenses';
import { Names } from './names';

/** For how long a copied link has a check mark, in milliseconds. */
const COPIED = 1500;

const RESULTS: Result[] = ['same', 'close', 'searched', 'left'];

/** Shows the text about the app, the features, the settings, the versions and the credits in place of everything else. */
@Component({
  selector: 'app-help',
  imports: [Licenses, Names],
  templateUrl: './help.html',
  host: {
    '(document:keydown.escape)': '$event.stopPropagation(); closed.emit()',
    '(window:popstate)': 'follow()',
  },
})
export class Help {
  /** Says that somebody wants to go back. */
  readonly closed = output();
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** Whether there is something new. */
  protected readonly news = inject(News);
  /** Everything that waits for the next picture. */
  private readonly injector = inject(Injector);
  /** The part that scrolls. */
  private readonly text = viewChild.required<ElementRef<HTMLElement>>('text');
  /** How far somebody had scrolled before a link led to a setting, or nothing if none did. */
  private top: number | null = null;
  /** The text about the app. */
  protected readonly about = ABOUT;
  /** The people who helped and the software in the app. */
  protected readonly credits = CREDITS;
  /** What stands above the tables. */
  protected readonly intro = INTRO;
  /** What stands above the settings. */
  protected readonly note = NOTE;
  /** What stands below the tables. */
  protected readonly ends = ENDS;
  /** All versions with their changes. */
  protected readonly releases = RELEASES;
  /** How kinds of changes look. */
  protected readonly kinds = KINDS;
  /** How results look. */
  protected readonly looks = LOOKS;
  /** The names of the games, in the order of the tables. */
  protected readonly games = ['KovaaKs', 'Aimbeast'];
  /** The games, with the one of the original first. */
  protected readonly order = computed(() => (this.from() ? this.games.toReversed() : this.games));
  /** The games that an original can come from. */
  protected readonly sides = [0, 1] as const;
  /** The page that is open. The address can lead to a setting. */
  protected readonly page = computed(() => (this.panes.setting() ? 'settings' : this.panes.page()));
  /** The game of the original. */
  protected readonly from = signal<0 | 1>(0);
  /** The only result that is shown, or nothing for all. */
  protected readonly only = signal<Result | null>(null);
  /** The setting whose link somebody has just copied, or nothing. */
  protected readonly copied = signal<string | null>(null);
  /** What somebody typed to find a feature. */
  protected readonly words = signal('');
  /** What somebody typed to find a setting. */
  protected readonly sought = signal('');
  /** The settings that somebody wants to see. */
  protected readonly groups = computed(() =>
    seek(GROUPS, this.sought()).filter(({ settings }) => settings.length),
  );
  /** Whether everything is shown. */
  protected readonly isAll = computed(() => !this.only() && !this.words().trim());
  /** The tables with the rows that somebody wants to see. */
  protected readonly sections = computed(() =>
    find(SECTIONS, { from: this.from(), only: this.only(), words: this.words() }),
  );
  /** Whether no row is left. */
  protected readonly isEmpty = computed(() =>
    this.sections().every(({ features }) => !features.length),
  );
  /** The results with their counts. */
  protected readonly results = computed(() => {
    const counts = count(SECTIONS, this.from());
    return RESULTS.map((result) => ({ result, look: LOOKS[result], count: counts[result] }));
  });

  /** Goes to the setting that the address names. */
  constructor() {
    const setting = this.panes.setting();
    if (setting) this.go(setting, 'center');
  }

  /** Opens a page at its top, or at one of its parts. */
  protected open(page: Page, part?: string): void {
    this.top = null;
    this.panes.show(page);
    if (page === 'news') this.news.see();
    this.go(part ?? 0);
  }

  /** Tells whether the address names a setting. It leaves out the question mark of a name, so it can name two. */
  protected isFound(place: string): boolean {
    const setting = this.panes.setting();
    return !!setting && addressOf(setting) === addressOf(place);
  }

  /** Copies the link to a setting. In the program it is that of the website, because nobody else gets to this computer. */
  protected async copy(place: string): Promise<void> {
    const base = isWeb ? location.origin : SITE;
    const path = isWeb ? this.panes.linkOf(place) : NAMES.settings + addressOf(place);
    await navigator.clipboard.writeText(new URL(path, base).href);
    this.copied.set(place);
    setTimeout(() => this.copied.update((it) => (it === place ? null : it)), COPIED);
  }

  /** Goes to the setting that the address names now, or back to where a link was. */
  protected follow(): void {
    const setting = this.panes.setting();
    if (setting) {
      this.top ??= this.text().nativeElement.scrollTop;
      this.sought.set('');
      this.go(setting, 'center');
    } else {
      this.go(this.top ?? 0);
      this.top = null;
    }
  }

  /** Scrolls to a part of the open page, or to a height, as soon as the page is there. */
  private go(to: string | number, block: ScrollLogicalPosition = 'start'): void {
    const scroll = () => {
      const { nativeElement } = this.text();
      const parts = [...nativeElement.querySelectorAll<HTMLElement>('[data-part]')];
      if (typeof to === 'number') nativeElement.scrollTop = to;
      else parts.find(({ dataset }) => dataset['part'] === to)?.scrollIntoView({ block });
    };
    afterNextRender(scroll, { injector: this.injector });
  }
}
