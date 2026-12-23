// Asks the converter in the browser, which works in the background (docs/web.md).

import type { Reply } from '../core/converter.worker';
import type { Answer, Post } from '../core/data';

const NEW_LINE = 10;

/** Whether there is no program, so that files are opened and downloaded. */
export const isWeb: boolean = true;

/** What holds the converter. */
const worker = new Worker(new URL('../core/converter.worker', import.meta.url), { type: 'module' });
/** Who waits for an answer, by the numbers of the questions. */
const waiting = new Map<number, (reply: Reply) => void>();
/** How many questions there were. */
let count = 0;

worker.addEventListener('message', ({ data }: MessageEvent<Reply>) => {
  waiting.get(data.id)?.(data);
  waiting.delete(data.id);
});

/** Splits an answer into its line and the file after it. */
function read(bytes: Uint8Array<ArrayBuffer>): Answer {
  const end = bytes.indexOf(NEW_LINE);
  const line = end < 0 ? bytes : bytes.subarray(0, end);
  const data: unknown = JSON.parse(new TextDecoder().decode(line));
  return end < 0 ? { data } : { data, file: bytes.subarray(end + 1) };
}

/** Asks for something, or sends something. */
export async function ask(path: string, post?: Post): Promise<Answer> {
  const id = ++count;
  const reply = await new Promise<Reply>((resolve) => {
    waiting.set(id, resolve);
    const content = post?.content;
    worker.postMessage({ id, path, content }, content instanceof ArrayBuffer ? [content] : []);
  });
  return reply.bytes ? read(reply.bytes) : { data: { error: reply.error } };
}
