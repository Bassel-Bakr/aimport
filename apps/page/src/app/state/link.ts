// Asks the program that shows the page. The browser version has `link.web.ts` instead (docs/web.md).

import type { Answer, Post } from '../core/data';

/** Whether there is no program, so that files are opened and downloaded. */
export const isWeb: boolean = false;

/** Most bytes that the program takes at once. */
const MOST = 64 << 20;

/** Says why the program has not answered. It ends the connection if it gets too much. */
function reason(error: unknown, content: Post['content'] = ''): unknown {
  if (content instanceof File) return error;
  const size = typeof content === 'string' ? content.length : content.byteLength;
  if (size <= MOST) return error;
  const [all, most] = [size, MOST].map((bytes) => Math.ceil(bytes / 2 ** 20));
  return new Error(
    `This is ${all} MB, but the program takes at most ${most} MB at once. Fewer vertices or text labels make a copy smaller.`,
  );
}

/** Asks for something, or sends something. The header tells the server that it comes from the page. */
export async function ask(path: string, post?: Post): Promise<Answer> {
  const headers = { 'X-Aimport': '1' };
  try {
    const answer = await fetch(path, post && { method: 'POST', headers, body: post.content });
    return { data: await answer.json() };
  } catch (error) {
    throw reason(error, post?.content);
  }
}
