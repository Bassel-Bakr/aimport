// Tests for the addresses of the pages about AimPort.

import { expect, test } from 'bun:test';

import { NAMES, PAGES, pageOf, pathOf } from './address';

test('each page has an address that leads back to it, and from there to the app', () => {
  for (const [start, home] of [
    ['/', '/'],
    ['/aimport/', '/aimport/'],
    ['/aimport/about', '/aimport/'],
    ['/aimport/about.html', '/aimport/'],
  ]) {
    for (const page of PAGES) {
      expect(pageOf(pathOf(start, page))).toBe(page);
      expect(pathOf(pathOf(start, page), null)).toBe(home);
    }
  }
  expect(pathOf('/aimport/', 'settings')).toBe('/aimport/game-settings');
});

test('other addresses are the app', () => {
  for (const path of ['/', '/index.html', '/aimport/', '/about/', '/abouts', '/settings'])
    expect(pageOf(path)).toBeNull();
});

test('the programs that hand out the page know the same names', async () => {
  const root = `${import.meta.dir}/../../../../..`;
  const files = ['scripts/web.py', 'apps/desktop/src/app/page.rs'];
  const texts = await Promise.all(files.map((file) => Bun.file(`${root}/${file}`).text()));
  for (const name of Object.values(NAMES))
    for (const text of texts) expect(text).toMatch(new RegExp(`"/?${name}"`));
});
