let reduced: MediaQueryList | undefined;

/** Windows chiede di ridurre le animazioni. */
export const calm = () => (reduced ??= window.matchMedia("(prefers-reduced-motion: reduce)")).matches;
