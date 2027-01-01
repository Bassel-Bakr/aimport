// Asks the converter of the browser version about saved cases, and compares its answers with those of the program (docs/checks.md).
// Usage: bun scripts/checks/wasm.ts <aimport.wasm> <constants.json> <folder with the cases>

import { readdir } from 'node:fs/promises';
import { join } from 'node:path';

/** What the converter can do (`apps/web/src/lib.rs`). */
interface Converter {
  /** Its memory. */
  memory: WebAssembly.Memory;
  /** Makes room for a question. */
  room(size: number): number;
  /** Reads the numbers of the program. */
  load(): void;
  /** Answers the question, and returns the size of the answer. */
  ask(): number;
  /** Returns where the answer is. */
  answer(): number;
}

const [code = '', numbers = '', folder = ''] = process.argv.slice(2);
const module = await WebAssembly.compile(await Bun.file(code).arrayBuffer());

/** Writes bytes into the memory of a converter. */
function hand(to: Converter, bytes: Uint8Array): void {
  const room = to.room(bytes.length);
  new Uint8Array(to.memory.buffer).set(bytes, room);
}

/** Starts a converter that has no files yet. */
async function start(): Promise<Converter> {
  const { exports } = await WebAssembly.instantiate(module, { page: { read: () => 0 } });
  const fresh = exports as unknown as Converter;
  hand(fresh, new Uint8Array(await Bun.file(numbers).arrayBuffer()));
  fresh.load();
  return fresh;
}

/** Returns all answers about a case, one after the other. */
async function answers(place: string): Promise<Buffer> {
  const converter = await start();
  const questions = (await readdir(place)).filter((name) => name.endsWith('.question')).toSorted();
  const given = [];
  for (const name of questions) {
    hand(converter, new Uint8Array(await Bun.file(join(place, name)).arrayBuffer()));
    const size = converter.ask();
    const from = converter.answer();
    given.push(Buffer.from(converter.memory.buffer.slice(from, from + size)));
  }
  return Buffer.concat(given);
}

const cases = (await readdir(folder)).toSorted();
const wrong = [];
for (const name of cases) {
  const place = join(folder, name);
  const expected = Buffer.from(await Bun.file(join(place, 'answers')).arrayBuffer());
  const found = await answers(place).catch((error: unknown) => Buffer.from(String(error)));
  if (!found.equals(expected)) wrong.push(name);
}
console.log(`${cases.length} cases, ${wrong.length} with another answer`, ...wrong);
process.exit(wrong.length > 0 || cases.length === 0 ? 1 : 0);
