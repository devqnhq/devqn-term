// Selecting with a square drawn by the mouse, as in Explorer. On the picture and the name of a row, and anywhere in a
// row that is selected already, dragging moves the rows instead.
interface Options {
  /** What moves a row when it is dragged. A square cannot start there. */
  grip: string;
  /** A square begins. With `add` it adds to what is selected already. */
  begin: (add: boolean) => void;
  /** The square covers this height, measured from the start of the content. */
  over: (top: number, bottom: number) => void;
}
/** Whether dragging from here moves rows. With a key held, the rest of a selected row still starts a square. */
export const grips = (e: PointerEvent, grip: string) =>
  !!(e.target as Element).closest(e.ctrlKey || e.metaKey || e.shiftKey ? grip : `${grip}, [aria-selected="true"]`);
export const band =
  ({ grip, begin, over }: Options) =>
  (el: HTMLElement) => {
    /** Where the button went down. `y` is a place in the content, which can scroll meanwhile. */
    let from: { x: number; y: number; id: number } | null = null,
      at = { x: 0, y: 0 },
      square: HTMLElement | null = null,
      timer = 0,
      skip = false;

    const paint = () => {
      if (!from || !square) return;
      const r = el.getBoundingClientRect(),
        y = at.y - r.top + el.scrollTop,
        top = Math.min(from.y, y),
        bottom = Math.max(from.y, y);
      over(top, bottom);
      // Drawn only where the list is, although it can reach further
      const x1 = Math.max(r.left, Math.min(from.x, at.x)),
        x2 = Math.min(r.left + el.clientWidth, Math.max(from.x, at.x)),
        y1 = Math.max(0, top - el.scrollTop),
        y2 = Math.min(el.clientHeight, bottom - el.scrollTop);
      Object.assign(square.style, {
        left: x1 + 'px',
        top: r.top + y1 + 'px',
        width: Math.max(0, x2 - x1) + 'px',
        height: Math.max(0, y2 - y1) + 'px'
      });
    };
    /** At the edge the list goes on by itself, faster further out. */
    const roll = () => {
      const r = el.getBoundingClientRect(),
        out = at.y < r.top ? at.y - r.top : Math.max(0, at.y - r.top - el.clientHeight);
      if (out) el.scrollTop += Math.sign(out) * Math.min(40, 4 + Math.abs(out) / 4);
    };
    const end = () => {
      clearInterval(timer);
      square?.remove();
      from = square = null;
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', end);
      window.removeEventListener('pointercancel', end);
    };
    const move = (e: PointerEvent) => {
      // The button was released where the window could not see it
      if (!from || !e.buttons) return end();
      at = { x: e.clientX, y: e.clientY };
      if (!square) {
        const y = from.y - el.scrollTop + el.getBoundingClientRect().top;
        if (Math.hypot(at.x - from.x, at.y - y) < 6) return;
        window.dispatchEvent(new Event('click')); // Closes menus
        el.setPointerCapture(from.id);
        skip = true;
        square = document.createElement('div');
        square.className = 'band';
        document.body.append(square);
        timer = window.setInterval(roll, 30);
        begin(e.ctrlKey || e.metaKey || e.shiftKey);
      }
      paint();
    };
    const down = (e: PointerEvent) => {
      end();
      skip = false;
      const r = el.getBoundingClientRect();
      if (e.button || e.pointerType === 'touch' || (e.target as Element).closest('button') || grips(e, grip)) return;
      // The scroll bars
      if (e.clientX >= r.left + el.clientWidth || e.clientY >= r.top + el.clientHeight) return;
      from = { x: e.clientX, y: e.clientY - r.top + el.scrollTop, id: e.pointerId };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', end);
      window.addEventListener('pointercancel', end);
    };
    /** Releasing the button also clicks, which would select only the row there. */
    const click = (e: MouseEvent) => {
      if (skip) e.stopPropagation();
      skip = false;
    };
    el.addEventListener('pointerdown', down);
    el.addEventListener('scroll', paint);
    el.addEventListener('click', click, true);
    return () => {
      end();
      el.removeEventListener('pointerdown', down);
      el.removeEventListener('scroll', paint);
      el.removeEventListener('click', click, true);
    };
  };
