// Finds the archive of an installed game in what somebody chooses or drops (docs/web.md, "The folder of KovaaKs").

/** Returns the name at the end of a path. */
export const nameOf = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

/** Finds the archive among files by its path in the folder of Steam. */
export function among(files: Iterable<File>, path: string): File | null {
  const wanted = nameOf(path).toLowerCase();
  for (const file of files) if (file.name.toLowerCase() === wanted) return file;
  return null;
}

/** Returns where the archive can be in a folder, which may be any of those that are on its path. */
export function placesOf(path: string): string[] {
  const parts = path.split('/');
  return parts.map((_, index) => parts.slice(index).join('/'));
}

/** Returns the file at a place in a dropped folder, if there is one. */
function fileAt(folder: FileSystemDirectoryEntry, place: string): Promise<File | null> {
  return new Promise((resolve) => {
    const none = () => resolve(null);
    const read = (entry: FileSystemEntry) => (entry as FileSystemFileEntry).file(resolve, none);
    folder.getFile(place, {}, read, none);
  });
}

/** Finds the archive in a dropped folder without a look at any other file. */
export async function inside(folder: FileSystemDirectoryEntry, path: string): Promise<File | null> {
  const found = await Promise.all(placesOf(path).map((place) => fileAt(folder, place)));
  return found.find(Boolean) ?? null;
}
