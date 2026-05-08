import { useEffect, useRef } from "react";

/**
 * Returns a ref you put on a scroll container. Whenever `dep` changes
 * (e.g. messages.length), the container is auto-scrolled to the bottom.
 */
export function useAutoScroll<T>(dep: T) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
  }, [dep]);
  return ref;
}
