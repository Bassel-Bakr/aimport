// Shows the names of icon buttons, and what settings do.

const GAP = 6;

/** Shows the name or the tip of an element above it while the mouse or the keyboard is there. */
export function showTips(): void {
  const tip = document.createElement('div');
  tip.className =
    'pointer-events-none fixed inset-auto m-0 w-max max-w-72 overflow-visible whitespace-pre-line rounded-md border-0 bg-foreground px-2.5 py-1 text-xs text-background shadow-md';
  tip.popover = 'manual';
  document.body.append(tip);
  const show = ({ target }: Event) => {
    const place = target instanceof Element ? target.closest<HTMLElement>('[data-tip]') : null;
    tip.hidePopover();
    if (!place) return;
    tip.textContent = place.dataset['tip'] || place.ariaLabel;
    tip.classList.toggle('first-line:font-semibold', !!place.dataset['tip']);
    tip.showPopover();
    put(tip, place.getBoundingClientRect());
  };
  addEventListener('pointerover', show);
  addEventListener('focusin', (event) => {
    if (event.target instanceof Element && event.target.matches(':focus-visible')) show(event);
  });
  addEventListener('click', (event) => {
    if (event.target instanceof Element && event.target.role === 'note') show(event);
  });
  for (const kind of ['pointerdown', 'focusout', 'scroll']) {
    addEventListener(kind, () => tip.hidePopover(), true);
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
