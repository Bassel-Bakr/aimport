// Files that the browser version hands out.

/** What is known about a file to download. */
export interface Download {
  /** Its name. */
  name: string;
  /** The folder where it belongs, or where it must be unpacked, seen from the `steamapps` folder. */
  folder: string;
  /** The games that its files are for. */
  games: string[];
  /** How many files are in it. */
  count: number;
}

/** Says what to do with a file. */
export function advice({ name, folder, games, count }: Download): string {
  const place = `the “steamapps” folder of the Steam library with ${games.join(' and ')}`;
  return count > 1
    ? `Downloaded “${name}” with ${count} files. Unpack it in ${place}.`
    : `Downloaded “${name}”. Put it into “${folder}” in ${place}.`;
}

/** Has the browser save a file. */
export function save(name: string, content: Uint8Array<ArrayBuffer>): void {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([content]));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}
