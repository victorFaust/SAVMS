"use client";

import { forwardRef, useEffect, useId, useRef } from "react";
import { ApiError } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";

function cx(...classes: (string | false | null | undefined)[]) {
  return classes.filter(Boolean).join(" ");
}

// ---------------------------------------------------------------- Button

type ButtonVariant = "primary" | "secondary" | "danger" | "ghost";

const BUTTON_VARIANTS: Record<ButtonVariant, string> = {
  primary: "bg-brand-600 text-white hover:bg-brand-700 disabled:bg-brand-600/60",
  secondary: "bg-white text-ink border border-line hover:bg-surface-muted",
  danger: "bg-danger-600 text-white hover:bg-danger-700",
  ghost: "text-ink hover:bg-surface-muted",
};

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  loading?: boolean;
  loadingText?: string;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = "primary", loading, loadingText, disabled, className, children, type = "button", ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      className={cx(
        "inline-flex min-h-10 items-center justify-center gap-2 rounded-md px-4 text-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-70",
        BUTTON_VARIANTS[variant],
        className,
      )}
      {...rest}
    >
      {loading && <Spinner small />}
      {loading && loadingText ? loadingText : children}
    </button>
  );
});

// ---------------------------------------------------------------- Fields

interface FieldShellProps {
  id: string;
  label: string;
  hint?: string;
  error?: string;
  optional?: boolean;
  children: React.ReactNode;
}

function FieldShell({ id, label, hint, error, optional, children }: FieldShellProps) {
  const { t } = useI18n();
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="text-sm font-medium text-ink">
        {label}
        {optional && <span className="ml-1 font-normal text-ink-muted">({t("common.optional")})</span>}
      </label>
      {children}
      {hint && !error && (
        <p id={`${id}-hint`} className="text-sm text-ink-muted">
          {hint}
        </p>
      )}
      {error && (
        <p id={`${id}-error`} className="text-sm font-medium text-danger-700">
          {error}
        </p>
      )}
    </div>
  );
}

const INPUT_CLASSES =
  "min-h-10 w-full rounded-md border bg-white px-3 text-base text-ink placeholder:text-ink-muted aria-[invalid=true]:border-danger-600";

function describedBy(id: string, hint?: string, error?: string) {
  return [error ? `${id}-error` : null, hint && !error ? `${id}-hint` : null].filter(Boolean).join(" ") || undefined;
}

export interface TextFieldProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label: string;
  hint?: string;
  error?: string;
  optional?: boolean;
}

export const TextField = forwardRef<HTMLInputElement, TextFieldProps>(function TextField(
  { label, hint, error, optional, id: idProp, className, ...rest },
  ref,
) {
  const autoId = useId();
  const id = idProp ?? autoId;
  return (
    <FieldShell id={id} label={label} hint={hint} error={error} optional={optional}>
      <input
        ref={ref}
        id={id}
        aria-invalid={error ? true : undefined}
        aria-describedby={describedBy(id, hint, error)}
        className={cx(INPUT_CLASSES, "border-line", className)}
        {...rest}
      />
    </FieldShell>
  );
});

export interface SelectFieldProps extends React.SelectHTMLAttributes<HTMLSelectElement> {
  label: string;
  hint?: string;
  error?: string;
  optional?: boolean;
  options: { value: string; label: string }[];
}

export const SelectField = forwardRef<HTMLSelectElement, SelectFieldProps>(function SelectField(
  { label, hint, error, optional, options, id: idProp, className, ...rest },
  ref,
) {
  const autoId = useId();
  const id = idProp ?? autoId;
  return (
    <FieldShell id={id} label={label} hint={hint} error={error} optional={optional}>
      <select
        ref={ref}
        id={id}
        aria-invalid={error ? true : undefined}
        aria-describedby={describedBy(id, hint, error)}
        className={cx(INPUT_CLASSES, "border-line", className)}
        {...rest}
      >
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </FieldShell>
  );
});

// ---------------------------------------------------------------- Feedback

type Tone = "error" | "success" | "info" | "warning";

const TONES: Record<Tone, { box: string; icon: string }> = {
  error: { box: "border-danger-600/30 bg-danger-50 text-danger-800", icon: "!" },
  success: { box: "border-success-600/30 bg-success-50 text-success-800", icon: "✓" },
  info: { box: "border-brand-600/30 bg-brand-50 text-brand-800", icon: "i" },
  warning: { box: "border-warning-600/40 bg-warning-50 text-warning-800", icon: "!" },
};

export function Alert({ tone = "info", title, children }: { tone?: Tone; title?: string; children?: React.ReactNode }) {
  const live = tone === "error" ? "alert" : "status";
  return (
    <div role={live} className={cx("flex gap-3 rounded-md border p-3 text-sm", TONES[tone].box)}>
      <span aria-hidden className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border border-current text-xs font-bold">
        {TONES[tone].icon}
      </span>
      <div className="flex flex-col gap-1">
        {title && <p className="font-semibold">{title}</p>}
        {children}
      </div>
    </div>
  );
}

/** Error alert for a failed request, including the correlation ID support needs. */
export function ErrorAlert({ error, onRetry }: { error: unknown; onRetry?: () => void }) {
  const { t, errorMessage } = useI18n();
  const ref = error instanceof ApiError ? error.correlationId : null;
  return (
    <Alert tone="error">
      <p>{errorMessage(error)}</p>
      {ref && <p className="text-xs opacity-80">{t("errors.reference", { id: ref })}</p>}
      {onRetry && (
        <button type="button" onClick={onRetry} className="self-start font-semibold underline">
          {t("common.retry")}
        </button>
      )}
    </Alert>
  );
}

export function Spinner({ small, label }: { small?: boolean; label?: string }) {
  return (
    <span role={label ? "status" : undefined} className="inline-flex items-center gap-2">
      <span
        aria-hidden
        className={cx(
          "inline-block animate-spin rounded-full border-2 border-current border-r-transparent motion-reduce:animate-none",
          small ? "h-4 w-4" : "h-6 w-6",
        )}
      />
      {label && <span className="text-sm text-ink-muted">{label}</span>}
    </span>
  );
}

export function PageLoading() {
  const { t } = useI18n();
  return (
    <div className="flex min-h-[40vh] items-center justify-center">
      <Spinner label={t("common.loading")} />
    </div>
  );
}

export function EmptyState({ children }: { children: React.ReactNode }) {
  return <p className="rounded-md border border-dashed border-line p-8 text-center text-sm text-ink-muted">{children}</p>;
}

// ---------------------------------------------------------------- Status

type StatusTone = "neutral" | "good" | "warn" | "bad";

const STATUS_TONES: Record<StatusTone, string> = {
  neutral: "bg-surface-muted text-ink",
  good: "bg-success-50 text-success-800",
  warn: "bg-warning-50 text-warning-800",
  bad: "bg-danger-50 text-danger-800",
};

const STATUS_SHAPES: Record<StatusTone, string> = { neutral: "○", good: "●", warn: "▲", bad: "■" };

/** Status is always text + colour + shape, never colour alone. */
export function StatusBadge({ tone, children }: { tone: StatusTone; children: React.ReactNode }) {
  return (
    <span className={cx("inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium", STATUS_TONES[tone])}>
      <span aria-hidden>{STATUS_SHAPES[tone]}</span>
      {children}
    </span>
  );
}

// ---------------------------------------------------------------- Layout

export function Card({ children, className }: { children: React.ReactNode; className?: string }) {
  return <section className={cx("rounded-lg border border-line bg-white p-6 shadow-sm", className)}>{children}</section>;
}

export function PageHeader({ title, actions }: { title: string; actions?: React.ReactNode }) {
  return (
    <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
      <h1 className="text-2xl font-semibold text-ink">{title}</h1>
      {actions}
    </div>
  );
}

// ---------------------------------------------------------------- Modal

export function Modal({
  open,
  onClose,
  title,
  children,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  children: React.ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const { t } = useI18n();

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);

  return (
    <dialog
      ref={ref}
      aria-labelledby={titleId}
      onClose={onClose}
      className="m-auto w-[min(32rem,calc(100vw-2rem))] rounded-lg border border-line p-0 shadow-xl backdrop:bg-black/40"
    >
      {open && (
        <div className="flex flex-col gap-4 p-6">
          <div className="flex items-start justify-between gap-4">
            <h2 id={titleId} className="text-lg font-semibold text-ink">
              {title}
            </h2>
            <button type="button" onClick={onClose} className="rounded px-2 text-xl leading-none text-ink-muted" aria-label={t("common.close")}>
              ×
            </button>
          </div>
          {children}
        </div>
      )}
    </dialog>
  );
}

// ---------------------------------------------------------------- Table

export function Table({ caption, children }: { caption: string; children: React.ReactNode }) {
  return (
    <div className="overflow-x-auto rounded-lg border border-line bg-white">
      <table className="w-full text-left text-sm">
        <caption className="sr-only">{caption}</caption>
        {children}
      </table>
    </div>
  );
}

export function Th({ children }: { children?: React.ReactNode }) {
  return (
    <th scope="col" className="border-b border-line bg-surface-muted px-4 py-3 font-semibold text-ink">
      {children}
    </th>
  );
}

export function Td({ children, className }: { children?: React.ReactNode; className?: string }) {
  return <td className={cx("border-b border-line px-4 py-3 align-middle text-ink", className)}>{children}</td>;
}
