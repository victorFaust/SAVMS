"use client";

import { useCallback, useRef } from "react";

/**
 * One key per user intent. The key is kept until `reset()` is called after a definitive
 * server answer, so a retry after a timeout reuses it and the server never acts twice.
 */
export function useIdempotencyKey() {
  const key = useRef<string | null>(null);
  const get = useCallback(() => {
    key.current ??= crypto.randomUUID();
    return key.current;
  }, []);
  const reset = useCallback(() => {
    key.current = null;
  }, []);
  return { get, reset };
}
