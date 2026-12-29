// Holds the converter, so that the page stays usable while it works (docs/web.md).

/// <reference lib="webworker" />

const FILE = 'aimport.wasm';
const NUMBERS = 'constants.json';
const OPEN = '/api/open?';
const BAD = '{"error"';
const FAILED =
  'The converter failed at this scenario, and was started again. Please report which one it was.';

/** A question of the page. */
interface Question {
  /** Its number. */
  id: number;
  /** What it asks for. */
  path: string;
  /** What it sends. */
  content?: string | ArrayBuffer | File;
}

/** The answer to a question. */
export interface Reply {
  /** The number of the question. */
  id: number;
  /** A line, and maybe a file after it. */
  bytes?: Uint8Array<ArrayBuffer>;
  /** What went wrong, if there is no answer. */
  error?: string;
}

/** What the converter can do. */
interface Converter {
  /** Its memory. */
  memory: WebAssembly.Memory;
  /** Makes room for a question. */
  room(size: number): number;
  /** Reads the numbers of the program out of the first question. */
  load(): void;
  /** Answers it, and returns the size of the answer. */
  ask(): number;
  /** Returns where the answer is. */
  answer(): number;
}

/** What a converter can ask the page for (`apps/web/src/game.rs`). */
interface Page extends WebAssembly.ModuleImports {
  /** Writes a piece of the archive into its memory, and returns 1 if that worked. */
  read(place: number, size: number, piece: number): number;
}

/** The archive of the installed game that somebody has shown to the page. */
interface Shown {
  /** The file. The browser only reads the pieces that a converter asks for. */
  file: File;
  /** The question that gives it to a converter. */
  question: Uint8Array;
}

/** The questions that opened files, by their paths. A new converter gets them again. */
const opened = new Map<string, Uint8Array<ArrayBuffer>>();
/** The code of the converter, and its numbers (docs/constants.md). */
let code: Promise<[WebAssembly.Module, Uint8Array]> | null = null;
/** The converter, unless it has to be started. */
let converter: Converter | null = null;
/** The archive, if there is one. A new converter gets it again. */
let shown: Shown | null = null;

/** Loads a file. A new version of the page needs its own one, so the browser asks whether it has changed. */
async function get(name: string): Promise<Response> {
  const file = await fetch(new URL(name, location.href), { cache: 'no-cache' });
  if (!file.ok) throw new Error('The converter cannot be loaded. Please reload the page.');
  return file;
}

/** Loads the code and the numbers. */
async function load(): Promise<[WebAssembly.Module, Uint8Array]> {
  const [file, numbers] = await Promise.all([get(FILE), get(NUMBERS)]);
  return [await WebAssembly.compileStreaming(file), new Uint8Array(await numbers.arrayBuffer())];
}

/** Writes a question into the memory of a converter. */
function hand(to: Converter, question: Uint8Array): void {
  const room = to.room(question.length);
  new Uint8Array(to.memory.buffer).set(question, room);
}

/** Asks a converter. */
function put(to: Converter, question: Uint8Array): Uint8Array<ArrayBuffer> {
  hand(to, question);
  const size = to.ask();
  const place = to.answer();
  return new Uint8Array(to.memory.buffer).slice(place, place + size);
}

/** Lets a converter read pieces of the archive at once, which only a worker can do. */
function pageFor(file: File | undefined, memory: () => WebAssembly.Memory): Page {
  const reader = new FileReaderSync();
  return {
    read(place, size, piece) {
      if (!file) return 0;
      try {
        const bytes = reader.readAsArrayBuffer(file.slice(place, place + size));
        if (bytes.byteLength !== size) return 0;
        new Uint8Array(memory().buffer).set(new Uint8Array(bytes), piece);
        return 1;
      } catch {
        return 0;
      }
    },
  };
}

/** Returns a new converter with all opened files and an archive, and what it says about that. */
async function start(archive: Shown | null): Promise<[Converter, Uint8Array<ArrayBuffer> | null]> {
  code ??= load();
  try {
    const [module, numbers] = await code;
    const page = pageFor(archive?.file, () => fresh.memory);
    const { exports } = await WebAssembly.instantiate(module, { page });
    const fresh = exports as unknown as Converter;
    hand(fresh, numbers);
    fresh.load();
    opened.forEach((question) => put(fresh, question));
    return [fresh, archive && put(fresh, archive.question)];
  } catch (error) {
    code = null;
    throw error;
  }
}

/** Returns the content of a question. A file stays where it is. */
function bytesOf(content: Question['content']): Uint8Array {
  if (typeof content === 'string') return new TextEncoder().encode(content);
  return content instanceof ArrayBuffer ? new Uint8Array(content) : new Uint8Array();
}

/** Writes a question as a line with its content after it. */
function write({ path, content }: Question): Uint8Array<ArrayBuffer> {
  const line = new TextEncoder().encode(`${path}\n`);
  const more = bytesOf(content);
  const all = new Uint8Array(line.length + more.length);
  all.set(line);
  all.set(more, line.length);
  return all;
}

/** Gives an archive to a new converter, because one that has played already knows that there was none. If it cannot be read, the last one stays. */
async function show(file: File, question: Uint8Array): Promise<Uint8Array<ArrayBuffer>> {
  const archive = { file, question };
  const [fresh, bytes] = await start(archive);
  const text = new TextDecoder().decode(bytes ?? undefined);
  if (!text.startsWith(BAD)) [converter, shown] = [fresh, archive];
  return bytes ?? new Uint8Array();
}

/** Answers a question. */
async function answer(question: Question): Promise<Reply> {
  const { id, path, content } = question;
  try {
    if (content instanceof File) return { id, bytes: await show(content, write(question)) };
    if (!converter) [converter] = await start(shown);
    const written = write(question);
    const bytes = put(converter, written);
    if (path.startsWith(OPEN) && bytes[0] === '['.charCodeAt(0)) {
      opened.set(path.toLowerCase(), written);
    }
    return { id, bytes };
  } catch (error) {
    const isBroken = error instanceof WebAssembly.RuntimeError;
    if (isBroken) converter = null;
    const reason = error instanceof Error ? error.message : String(error);
    return { id, error: isBroken ? FAILED : reason };
  }
}

/** Answers a question after the ones before it. */
async function answerAfter(others: Promise<void>, question: Question): Promise<void> {
  await others;
  const reply = await answer(question);
  postMessage(reply, reply.bytes ? [reply.bytes.buffer] : []);
}

/** The questions so far. */
let last = Promise.resolve();

addEventListener('message', ({ data }: MessageEvent<Question>) => {
  last = answerAfter(last, data);
});
