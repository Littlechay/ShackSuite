/** Gathers items that arrive in bursts (WSJT-X sends a whole period's decodes at once) and
 *  hands them over together, at most once per animation frame, so a screen updates once per
 *  burst rather than once per item. Returns `push` and `stop` (which drops anything pending). */
export function batched<T>(apply: (items: T[]) => void): { push: (item: T) => void; stop: () => void } {
  let pending: T[] = [];
  let frame = 0;
  const flush = () => {
    frame = 0;
    const items = pending;
    pending = [];
    if (items.length) apply(items);
  };
  return {
    push(item: T) {
      pending.push(item);
      // A hidden window gets no animation frames; a timer keeps the list current there too.
      if (!frame) frame = document.hidden ? (setTimeout(flush, 250) as unknown as number) : requestAnimationFrame(flush);
    },
    stop() {
      if (frame) {
        cancelAnimationFrame(frame);
        clearTimeout(frame);
      }
      pending = [];
    },
  };
}
