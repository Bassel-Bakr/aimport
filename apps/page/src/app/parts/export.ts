// Asks how the movement of a bot should be saved, and saves it (docs/app.md).

import { DecimalPipe } from '@angular/common';
import {
  Component,
  type ElementRef,
  afterNextRender,
  computed,
  inject,
  linkedSignal,
  resource,
  signal,
  viewChild,
} from '@angular/core';

import { advice } from '../core/download';
import { type Stretch, TIME, present } from '../core/stretch';
import { Builder } from '../state/builder';
import { Notice } from '../state/notice';
import { Panes } from '../state/panes';
import { type Movement, Server } from '../state/server';
import { Session } from '../state/session';
import { Wheel } from './wheel';

const MOST = 1000;

/** How far in centimetres a bot can be beside its path before the dialog says so. */
const NOTICED = 25;

/** What a movement is saved as. */
type Kind = 'path' | 'keys' | 'places';

/** What the page knows about a kind of file. */
const FILES: Record<string, { one: string; many: string; text: string }> = {
  plbck: {
    one: 'recording',
    many: 'recordings',
    text: 'What the bot does. It belongs into the folder Playbacks.',
  },
  dodge: {
    one: 'movement profile',
    many: 'movement profiles',
    text: 'Plays the recording again and again. Add it to a bot in the editor.',
  },
  tds: {
    one: 'recorded movement',
    many: 'recorded movements',
    text: 'Choose it as the movement of a bot, with TDS as the kind.',
  },
};

/** Asks for the bot, the kind of movement and the game, and shows what somebody gets. */
@Component({
  selector: 'app-export',
  imports: [DecimalPipe, Wheel],
  templateUrl: './export.html',
})
export class Export {
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** What is open. */
  private readonly panes = inject(Panes);
  /** What saves the movement. */
  private readonly server = inject(Server);
  /** What says how it went. */
  private readonly notice = inject(Notice);
  /** The dialog. */
  private readonly box = viewChild.required<ElementRef<HTMLDialogElement>>('box');
  /** The kinds of movement. */
  protected readonly kinds: { kind: Kind; name: string; icon: string; text: string }[] = [
    {
      kind: 'path',
      name: 'Path',
      icon: 'icon-[lucide--route]',
      text: 'The bot follows the same way at one speed.',
    },
    {
      kind: 'keys',
      name: 'Keys',
      icon: 'icon-[lucide--keyboard]',
      text: 'The same key presses. The places can differ.',
    },
    {
      kind: 'places',
      name: 'Places',
      icon: 'icon-[lucide--map-pinned]',
      text: 'The same places at the same times. Only for KovaaKs.',
    },
  ];
  /** The ways back to the start. */
  protected readonly ways = [
    { turns: false, name: 'Straight to the start' },
    { turns: true, name: 'The same way back' },
  ];
  /** The stretch. The dialog is only there as long as there is one. */
  protected readonly stretch = computed((): Stretch => this.session.stretch() ?? [0, TIME]);
  /** The versions with their games. */
  protected readonly sides = computed(() => {
    const { games = [], scenes = [] } = this.session.pair() ?? {};
    const own = this.session.other() ? scenes.slice(0, 1) : scenes;
    return own.map((_, side) => ({
      side,
      name: side ? 'Conversion' : 'Original',
      game: games[side],
    }));
  });
  /** The version that somebody chose. */
  protected readonly origin = signal(0);
  /** The version of the bot. A path is always that of the scenario itself. */
  protected readonly side = computed(() => (this.isPath() ? 0 : this.origin()));
  /** The bots of that version that are there at any time of the stretch. */
  protected readonly bots = computed(() => {
    const scene = this.session.pair()?.scenes[this.side()];
    return scene ? present(scene, this.stretch()) : [];
  });
  /** The place of the chosen bot. */
  protected readonly slot = linkedSignal(() => this.bots().at(0)?.slot);
  /** What the movement is saved as. Only scenarios of KovaaKs can have paths so far. */
  protected readonly kind = linkedSignal((): Kind => (this.hasPaths() ? 'path' : 'keys'));
  /** Whether it becomes a path in a copy of the scenario. */
  protected readonly isPath = computed(() => this.kind() === 'path');
  /** The names of both games, the one of the scenario first. */
  protected readonly games = computed((): string[] => this.session.pair()?.games ?? []);
  /** Whether bots of the scenario can follow a path. */
  protected readonly hasPaths = computed(() => this.games()[0] === 'KovaaKs');
  /** The number of the game that somebody chose. */
  private readonly wanted = signal(0);
  /** The number of the game that gets the files. Only KovaaKs has recordings of places. */
  protected readonly game = computed(() =>
    this.kind() === 'places' ? this.games().indexOf('KovaaKs') : this.wanted(),
  );
  /** Whether the bot goes back the same way. */
  protected readonly turns = signal(false);
  /** How many movements are saved. */
  protected readonly count = signal(1);
  /** Whether the files are being written. */
  protected readonly isBusy = signal(false);
  /** Count of files that would be replaced. The next click does that. */
  protected readonly conflicts = linkedSignal({ source: () => this.wish(), computation: () => 0 });
  /** What went wrong when the files were written. */
  private readonly failure = linkedSignal({ source: () => this.wish(), computation: () => '' });
  /** The first movement that somebody wants, if there is a bot. */
  private readonly first = computed((): Movement | undefined => {
    const slot = this.slot();
    const [from, to] = this.stretch();
    return slot === undefined
      ? undefined
      : {
          from,
          to,
          slot,
          side: this.side(),
          game: this.game(),
          places: Number(this.kind() === 'places'),
          back: Number(this.turns()),
          count: 1,
        };
  });
  /** Everything that somebody wants, if there is a bot. */
  private readonly wish = computed((): Movement | undefined => {
    const first = this.first();
    return first && { ...first, count: this.count() };
  });
  /** What a single movement would be. More of them only have other names. */
  protected readonly preview = resource({
    params: () => (this.isPath() ? undefined : this.first()),
    loader: ({ params }) => this.server.movement(this.session.wish, params, this.session.plan),
  });
  /** The path that the bot can follow. */
  protected readonly path = resource({
    params: () => (this.isPath() ? this.first() : undefined),
    loader: ({ params }) => this.server.path(this.session.wish, params, this.session.plan),
  });
  /** What the path is like. */
  protected readonly course = computed(() => {
    const path = this.path.hasValue() ? this.path.value() : null;
    if (path?.change.do !== 'path') return null;
    const { bot, points, speed } = path.change;
    const count = this.bots().filter(({ name }) => name.startsWith(`${bot}, place `)).length;
    const beside = path.beside > NOTICED ? path.beside / 100 : 0;
    return {
      bot,
      turns: points.length,
      speed,
      count,
      beside,
      parts: path.parts,
      isOld: path.is_old,
    };
  });
  /** The files that somebody gets. */
  protected readonly files = computed(() => {
    const names = this.preview.hasValue() ? this.preview.value().files : [];
    const count = this.count();
    return names.map((name) => {
      const ending = name.slice(name.lastIndexOf('.') + 1);
      const { one, many, text } = FILES[ending] ?? { one: 'file', many: 'files', text: '' };
      return {
        name: count > 1 ? `${count} ${many}, .${ending}` : name,
        text: count > 1 ? text : `The ${one}. ${text}`,
      };
    });
  });
  /** What is different when a bot repeats the movement. */
  protected readonly losses = computed(() =>
    this.preview.hasValue() ? this.preview.value().losses : [],
  );
  /** What went wrong. */
  protected readonly problem = computed(() => {
    const error = this.isPath() ? this.path.error() : this.preview.error();
    return error ? error.message : this.failure();
  });

  /** Opens the dialog above everything else. */
  constructor() {
    afterNextRender(() => this.box().nativeElement.showModal());
  }

  /** Changes how many movements are saved. */
  protected setCount(input: HTMLInputElement): void {
    const count = Math.floor(input.valueAsNumber);
    if (count >= 1 && count <= MOST) this.count.set(count);
    input.value = String(this.count());
  }

  /** Chooses the game that gets the files. */
  protected choose(game: number): void {
    this.wanted.set(game);
  }

  /** Closes the dialog. */
  protected close(): void {
    this.box().nativeElement.close();
  }

  /** Forgets the dialog after it was closed. */
  protected leave(): void {
    this.panes.isExport.set(false);
  }

  /** Opens a copy with the path, or adds it to the one that is open. */
  protected follow(): void {
    const path = this.path.value();
    if (!path) return;
    this.session.change([...(path.is_old ? [{ do: 'update' } as const] : []), path.change]);
    this.close();
  }

  /** Saves the files. Those that would be replaced need a second click. */
  protected async save(): Promise<void> {
    const wish = this.wish();
    if (!wish) return;
    this.isBusy.set(true);
    try {
      const replaces = this.conflicts() > 0;
      const { session } = this;
      const done = await this.server.exportMovement(session.wish, wish, replaces, session.plan);
      if ('folder' in done) this.finish(advice(done));
      else if (done.existing.length) this.conflicts.set(done.existing.length);
      else {
        const old = done.backup ? ` The old ones are in ${done.backup}.` : '';
        this.finish(`Saved ${done.written.length} files for ${this.games()[wish.game]}.${old}`);
      }
    } catch (error) {
      this.failure.set(error instanceof Error ? error.message : String(error));
    }
    this.isBusy.set(false);
  }

  /** Says how it went, and closes the dialog. */
  private finish(text: string): void {
    this.notice.say(text);
    this.close();
  }
}
