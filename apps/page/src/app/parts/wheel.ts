// Changes a number with the mouse wheel and the arrow keys (docs/builder.md).

import { DestroyRef, Directive, ElementRef, inject, input, signal } from '@angular/core';

import { type Steps, turned, writtenLike } from '../core/steps';

const REST = 200;
const PAUSE = 300;
const KEYS: Partial<Record<string, number>> = { ArrowUp: 1, ArrowDown: -1 };

/** Returns the number in an attribute, if there is one. */
const numberIn = (text: string): number | undefined =>
  text && Number.isFinite(Number(text)) ? Number(text) : undefined;

/**
 * Lets the wheel change a number after the mouse has rested on it. The field says that it has changed when the wheel has
 * stopped.
 */
@Directive({
  selector: 'input[appWheel]',
  host: {
    '[attr.data-armed]': 'isArmed() || null',
    '(pointerenter)': 'enter($event)',
    '(pointermove)': 'rest($event)',
    '(pointerleave)': 'leave()',
    '(blur)': 'commit()',
    '(input)': 'forget()',
    '(wheel)': 'roll($event)',
    '(keydown)': 'press($event)',
  },
})
export class Wheel {
  /** The field. */
  private readonly box = inject<ElementRef<HTMLInputElement>>(ElementRef).nativeElement;
  /** What the number is. The attributes of the field say the rest. */
  readonly steps = input(null, {
    alias: 'appWheel',
    transform: (steps: Steps | null | ''): Steps | null => steps || null,
  });
  /** Whether the wheel changes it now. */
  protected readonly isArmed = signal(false);
  /** Where the mouse was when it came. */
  private from: [number, number] = [0, 0];
  /** Ends the rest of the mouse. */
  private resting: ReturnType<typeof setTimeout> | undefined;
  /** Ends the pause of the wheel. */
  private pausing: ReturnType<typeof setTimeout> | undefined;
  /** The number from which the steps began, or nothing. */
  private first: number | null = null;
  /** The number that the field gets after the pause, or nothing. */
  private wanted: number | null = null;

  /** Ends all waiting with the field. */
  constructor() {
    inject(DestroyRef).onDestroy(() => {
      clearTimeout(this.resting);
      clearTimeout(this.pausing);
    });
  }

  /** Remembers where the mouse comes in. */
  protected enter(event: PointerEvent): void {
    this.from = [event.clientX, event.clientY];
  }

  /** Waits until the mouse rests. A field that has only scrolled under it does not count. */
  protected rest(event: PointerEvent): void {
    const [x, y] = this.from;
    if (this.isArmed() || (event.clientX === x && event.clientY === y)) return;
    clearTimeout(this.resting);
    this.resting = setTimeout(() => this.isArmed.set(this.isNumber()), REST);
  }

  /** Lets go of the field. */
  protected leave(): void {
    clearTimeout(this.resting);
    this.isArmed.set(false);
    this.commit();
    this.first = null;
  }

  /** Forgets the steps, because somebody types. */
  protected forget(): void {
    clearTimeout(this.pausing);
    this.first = this.wanted = null;
  }

  /** Tells whether the field takes a number. */
  private isNumber(): boolean {
    return this.box.type === 'number' && !this.box.disabled;
  }

  /** Turns the number with the wheel, or lets the page scroll. A browser would turn a number that has the focus itself. */
  protected roll(event: WheelEvent): void {
    if (!this.isArmed()) {
      clearTimeout(this.resting);
      this.from = [event.clientX, event.clientY];
      if (this.isNumber()) this.box.blur();
      return;
    }
    if (event.ctrlKey) return;
    const way = event.deltaY || event.deltaX;
    this.turn(event, -Math.sign(way));
  }

  /** Turns the number with a key. */
  protected press(event: KeyboardEvent): void {
    const by = KEYS[event.key];
    if (by && this.isNumber()) this.turn(event, by);
  }

  /** Turns the number, and waits for more. */
  private turn(event: WheelEvent | KeyboardEvent, by: number): void {
    event.preventDefault();
    const { box } = this;
    const now = this.wanted ?? (box.valueAsNumber || 0);
    this.first ??= now;
    const kind = {
      step: numberIn(box.step),
      min: numberIn(box.min),
      max: numberIn(box.max),
      ...this.steps(),
    };
    this.wanted = turned(
      now,
      this.first,
      { by, isFast: event.shiftKey, isFine: event.altKey },
      kind,
    );
    box.value = writtenLike(this.wanted, box.value);
    clearTimeout(this.pausing);
    this.pausing = setTimeout(() => this.commit(), PAUSE);
  }

  /** Says that the number has changed. */
  protected commit(): void {
    clearTimeout(this.pausing);
    const { box, wanted } = this;
    if (wanted === null) return;
    this.wanted = null;
    box.value = writtenLike(wanted, box.value);
    box.dispatchEvent(new Event('change', { bubbles: true }));
  }
}
