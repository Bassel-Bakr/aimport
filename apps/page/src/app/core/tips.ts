// Shows the names of icon buttons, and what settings do.

const GAP = 6;

/** Returns something to add to the tip of an element, or nothing. It can ask whether the tip is still there. */
type More = (place: HTMLElement, isThere: () => boolean) => Promise<HTMLElement | null>;

/** Shows the name or the tip of an element above it while the mouse or the keyboard is there, and then something more about it. */
export function showTips(more: More): void {
  const tip = document.createElement('div');
  tip.className =
    'pointer-events-none fixed inset-auto m-0 w-max max-w-72 overflow-visible whitespace-pre-line rounded-md border-0 bg-foreground px-2.5 py-1 text-xs text-background shadow-md';
  tip.popover = 'manual';
  document.body.append(tip);
  let shown: HTMLElement | null = null;
  let turn = 0;
  const hide = () => {
    turn++;
    shown = null;
    tip.hidePopover();
    tip.replaceChildren();
  };
  const add = async (place: HTMLElement): Promise<void> => {
    const own = turn;
    const added = await more(place, () => own === turn);
    if (!added || own !== turn) return;
    tip.append(added);
    put(tip, place.getBoundingClientRect());
  };
  const show = ({ target }: Event) => {
    const place = target instanceof Element ? target.closest<HTMLElement>('[data-tip]') : null;
    if (place && place === shown) return;
    hide();
    if (!place) return;
    shown = place;
    tip.textContent = place.dataset['tip'] || place.ariaLabel;
    tip.classList.toggle('first-line:font-semibold', !!place.dataset['tip']);
    tip.showPopover();
    put(tip, place.getBoundingClientRect());
    void add(place);
  };
  addEventListener('pointerover', show);
  addEventListener('focusin', (event) => {
    if (event.target instanceof Element && event.target.matches(':focus-visible')) show(event);
  });
  addEventListener('click', (event) => {
    if (event.target instanceof Element && event.target.role === 'note') show(event);
  });
  for (const kind of ['pointerdown', 'focusout', 'scroll']) {
    addEventListener(kind, hide, true);
  }
}

/** Puts something above a box, or below it if there is no room. */
function put(tip: HTMLElement, around: DOMRect): void {
  const own = tip.getBoundingClientRect();
  const left = around.left + (around.width - own.width) / 2;
  const top = around.top - own.height - GAP;
  tip.style.left = `${Math.max(GAP, Math.min(innerWidth - own.width - GAP, left))}px`;
  tip.style.top = `${top < GAP ? around.bottom + GAP : top}px`;
}
