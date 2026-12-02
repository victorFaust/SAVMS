import { z } from "zod";
import type { MessageKey } from "@/lib/i18n";

// Zod messages are translation keys; forms translate them when rendering.
// Rules mirror api/src/modules/validate.rs (the server re-validates everything).

export const MIN_PASSWORD = 12;

export const emailSchema = z.string().trim().min(1, "errors.required").email("errors.invalid_email");
export const passwordSchema = z.string().min(MIN_PASSWORD, "errors.weak_password");
export const requiredText = z.string().trim().min(1, "errors.required").max(200);

/** Translate a zod error message (a MessageKey) if there is one. */
export function fieldError(t: (k: MessageKey) => string, message?: string): string | undefined {
  return message ? t(message as MessageKey) : undefined;
}
