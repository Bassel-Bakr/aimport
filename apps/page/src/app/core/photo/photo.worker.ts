// Works on a photo in the background, so that the page stays usable (docs/builder.md, "Photos").

/// <reference lib="webworker" />

import { type Results, type Task, Workbench } from './work';

/** The answer of a worker. */
export interface Reply {
  /** What came out. */
  result?: Results[Task['do']];
  /** What went wrong, if nothing did. */
  error?: string;
}

/** What does the work. */
const bench = new Workbench();

/** Does something, or tells why not. */
function answer(task: Task): Reply {
  try {
    return { result: bench.work(task) };
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) };
  }
}

addEventListener('message', ({ data }: MessageEvent<Task>) => postMessage(answer(data)));
