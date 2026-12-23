// Asks the program that shows the page. The browser version has `link.web.ts` instead (docs/web.md).

import type { Answer, Post } from '../core/data';

/** Whether there is no program, so that files are opened and downloaded. */
export const isWeb: boolean = false;

/** Asks for something, or sends something. The header tells the server that it comes from the page. */
export async function ask(path: string, post?: Post): Promise<Answer> {
  const headers = { 'X-Aimport': '1' };
  const answer = await fetch(path, post && { method: 'POST', headers, body: post.content });
  return { data: await answer.json() };
}
