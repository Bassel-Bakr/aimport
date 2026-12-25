// How the mouse wheel and the arrow keys change a number (docs/builder.md).

/** What a number is. */
export interface Steps {
  /** Its step, or nothing if that follows from the number. */
  step?: number;
  /** Its unit, which decides about the step from 0. */
  unit?: string;
  /** Whether it has no point. */
  isWhole?: boolean;
  /** Whether it may fall below 0, although it is not there yet. */
  isSigned?: boolean;
  /** The smallest one. */
  min?: number;
  /** The largest one. */
  max?: number;
}

/** A turn of the wheel, or a press of a key. */
export interface Turn {
  /** How many steps it goes up. */
  by: number;
  /** Whether the steps are ten times as large. */
  isFast: boolean;
  /** Whether they are a tenth. */
  isFine: boolean;
}

const SMALLEST = 0.01;
const FASTER = 10;
const FROM_ZERO: Partial<Record<string, number>> = {
  'cm/s': 100,
  'cm/s²': 100,
  cm: 10,
  s: 0.1,
  '×': 0.1,
};

/** Returns how many digits a number has behind its point. */
function digits(value: number): number {
  const [head, power] = String(value).split('e');
  return Math.max(0, (head.split('.')[1]?.length ?? 0) - Number(power ?? 0));
}

/** Returns the step of a number: between a hundredth and a tenth of it. */
export function stepOf(value: number, { step, unit = '', isWhole }: Steps): number {
  if (step) return step;
  const size = Math.abs(value);
  const usual = size ? 10 ** (Math.floor(Math.log10(size)) - 1) : (FROM_ZERO[unit] ?? 1);
  return Math.max(usual, isWhole ? 1 : SMALLEST);
}

/** Returns a number after a turn, with the step that it had at first. */
export function turned(value: number, first: number, turn: Turn, kind: Steps): number {
  const { isWhole, isSigned, min = -Infinity, max = Infinity } = kind;
  const usual = stepOf(first, kind) * (turn.isFast ? FASTER : 1);
  const fine = Number((usual / FASTER).toPrecision(12));
  const step = turn.isFine ? Math.max(fine, isWhole ? 1 : 0) : usual;
  const low = isSigned || first < 0 ? min : Math.max(min, 0);
  const next = Math.max(low, Math.min(max, value + turn.by * step));
  return Number(next.toFixed(Math.min(20, Math.max(digits(step), digits(value)))));
}

/** Writes a number like the one before it, which keeps its point. */
export const writtenLike = (value: number, old: string): string =>
  old.includes('.') && Number.isInteger(value) ? value.toFixed(1) : String(value);
