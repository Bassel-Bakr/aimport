// The names of settings in a text.

import { Directive, ElementRef, effect, inject, input } from '@angular/core';

import { pathOf } from '../core/address';
import { type Piece, addressOf, split, tipOf } from '../core/settings';
import { KNOWN } from '../state/panes';

/** Lets a long name continue on the next line between its words. */
const wordsOf = (name: string): (Node | string)[] =>
  name
    .split(/(?<=[a-z\d])(?=[A-Z])/)
    .flatMap((word, at) => (at ? [document.createElement('wbr'), word] : [word]));

/** Makes a link of the name of a setting. Other names from files only look like code. */
function nodeOf({ text, isCode, place }: Piece): Node | string {
  if (!isCode) return text;
  const setting = place && KNOWN.get(place);
  if (!setting) return Object.assign(document.createElement('code'), { textContent: text });
  const link = document.createElement('a');
  link.className = 'setting';
  link.href = pathOf(location.pathname, 'settings') + location.search + addressOf(place);
  link.dataset['tip'] = tipOf(setting);
  link.addEventListener('click', (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    history.pushState(null, '', link.href);
    dispatchEvent(new PopStateEvent('popstate'));
  });
  link.append(...wordsOf(text));
  return link;
}

/** Shows a text in which the names of settings have a tip and lead to the help. */
@Directive({ selector: '[appNames]' })
export class Names {
  /** The text. Names between backticks are from a file. */
  readonly text = input.required<string>({ alias: 'appNames' });
  /** The games that the settings can belong to, with the more likely one first. */
  readonly games = input.required<readonly string[]>();

  /** Fills the element whenever the text changes. */
  constructor() {
    const { nativeElement } = inject<ElementRef<HTMLElement>>(ElementRef);
    effect(() => {
      nativeElement.replaceChildren(...split(this.text(), this.games(), KNOWN).map(nodeOf));
    });
  }
}
