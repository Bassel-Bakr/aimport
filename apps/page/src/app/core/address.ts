// The addresses of the pages about AimPort.

/** The pages with their names in an address. The programs that hand out the page know the same names. */
export const NAMES = {
  about: 'about',
  features: 'features',
  settings: 'game-settings',
  news: 'changelog',
  credits: 'credits',
} as const;

/** The website, whose links work for everybody. */
export const SITE = 'https://bassel-bakr.github.io/aimport/';

/** A page about AimPort. */
export type Page = keyof typeof NAMES;

/** All pages, in their order. */
export const PAGES = Object.keys(NAMES) as Page[];

/** Returns the path of the app itself. */
const homeOf = (path: string): string => path.replace(/[^/]*$/, '');

/** Returns the page that a path opens, or nothing if that is the app. */
export function pageOf(path: string): Page | null {
  const name = path.slice(homeOf(path).length).replace(/\.html$/, '');
  return PAGES.find((page) => NAMES[page] === name) ?? null;
}

/** Returns the path of a page, or that of the app for none. */
export const pathOf = (path: string, page: Page | null): string =>
  homeOf(path) + (page ? NAMES[page] : '');
