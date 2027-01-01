// The address of the form for a mistake on GitHub, filled in as far as the page knows (docs/app.md, "Reporting a mistake").

/** The form. The names of its fields are in `.github/ISSUE_TEMPLATE/bug.yml`. */
const FORM = 'https://github.com/Bassel-Bakr/aimport/issues/new';

/** The folders in front of a file, which can have the name of a person. */
const FOLDERS = /(?:[A-Za-z]:)?(?:[\\/][^\\/\n"'`]+)*[\\/](?=[^\\/\n"'`]+\.\w+)/g;

/** What the page knows about a mistake. */
export interface Known {
  /** The version of AimPort. */
  version: string;
  /** The game of the scenario and that of its conversion, or only the first one. */
  games: string[];
  /** What went wrong, or nothing. */
  error: string;
}

/** Returns the address of the form. */
export function issueLink({ version, games, error }: Known): string {
  const fields = new URLSearchParams({ template: 'bug.yml', version });
  if (games.length > 1) fields.set('direction', games.join(' to '));
  if (error) fields.set('actual', error.replaceAll(FOLDERS, ''));
  return `${FORM}?${fields}`;
}
