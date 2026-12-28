// The names of buttons, shown by the app itself. Those of the system come late, and on some computers not at all.
// Every `title` gets this without doing anything. While the pointer is on it, the title is kept in `data-tip`, or the
// system would show it too.
export function tips() {
  const tip = document.createElement('div');
  tip.className = 'tip';
  tip.popover = 'manual'; // Above open dialogs, which cover everything else
  document.body.append(tip);
  let at: HTMLElement | null = null,
    timer = 0;

  const close = () => {
    clearTimeout(timer);
    if (tip.matches(':popover-open')) tip.hidePopover();
  };
  const leave = () => {
    close();
    // A title that is there again was changed meanwhile, and is the newer one, even when it is empty
    if (at?.dataset.tip && !at.hasAttribute('title')) at.title = at.dataset.tip;
    at?.removeAttribute('data-tip');
    at = null;
  };
  const show = (x: number) => {
    const text = at?.getAttribute('title') ?? at?.dataset.tip;
    if (!at?.isConnected || !text) return;
    tip.textContent = text;
    tip.showPopover();
    const r = at.getBoundingClientRect(),
      { offsetWidth: w, offsetHeight: h } = tip;
    // Under the button, but close to the pointer when it is as wide as a row
    const left = Math.max(r.left, x - 20),
      below = r.bottom + 6;
    tip.style.left = Math.max(6, Math.min(left, innerWidth - w - 6)) + 'px';
    tip.style.top = (below + h > innerHeight - 6 ? Math.max(6, r.top - h - 6) : below) + 'px';
  };
  window.addEventListener('pointerover', e => {
    const target = e.target as Element,
      el = target.closest<HTMLElement>('[title]');
    if (at?.contains(target) && !(el && el !== at && at.contains(el))) return;
    leave();
    if (!el?.title || e.buttons) return;
    at = el;
    el.dataset.tip = el.title;
    el.removeAttribute('title');
    timer = window.setTimeout(show, 350, e.clientX);
  });
  document.documentElement.addEventListener('pointerleave', leave);
  for (const event of ['pointerdown', 'keydown', 'wheel', 'blur'])
    window.addEventListener(event, close, { capture: true, passive: true });
}
