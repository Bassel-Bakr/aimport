// The installed game that somebody has shown to the browser version (docs/web.md, "The folder of KovaaKs").

import { Service, inject, signal } from '@angular/core';

import { among, inside, nameOf } from '../core/archive';
import { Server } from './server';
import { Session } from './session';

/** Finds the archive of the game by its path in the folder of Steam. */
type Search = (path: string) => File | null | Promise<File | null>;

/** Lets somebody show KovaaKs to the page, which reads the real shapes from it then. */
@Service()
export class Game {
  /** What reads the archive. */
  private readonly server = inject(Server);
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** Whether the shapes come from the game. */
  readonly isRead = signal(false);
  /** Whether the archive is being opened. */
  readonly isReading = signal(false);
  /** Why the last choice was of no use, if it was not. */
  readonly trouble = signal('');

  /** Takes the archive among the files that somebody has chosen, such as all files of a folder. */
  choose(files: Iterable<File>): Promise<void> {
    return this.take((path) => among(files, path));
  }

  /** Takes the archive in a folder that somebody has dropped on the page. */
  enter(folder: FileSystemDirectoryEntry): Promise<void> {
    return this.take((path) => inside(folder, path));
  }

  /** Looks for the archive and has it opened. What was opened before stays if that fails. */
  private async take(search: Search): Promise<void> {
    if (this.isReading() || this.session.run()) return;
    this.isReading.set(true);
    this.trouble.set('');
    try {
      const path = await this.server.archive();
      const file = await search(path);
      if (!file) throw new Error(`There is no “${nameOf(path)}” in it. Is it from KovaaKs?`);
      await this.server.show(file);
      this.isRead.set(true);
      this.session.reload();
    } catch (error) {
      this.trouble.set(error instanceof Error ? error.message : String(error));
    }
    this.isReading.set(false);
  }
}
