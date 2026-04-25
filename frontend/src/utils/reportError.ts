/**
 * Send a client-side error to the backend `/api/client-errors` endpoint.
 *
 * Best-effort fire-and-forget — if the report itself fails (network, 4xx,
 * 5xx) we swallow it. We do NOT throw a second error from the reporter,
 * because that would crash a context that's already in a bad state and
 * (worst case) loop the ErrorBoundary forever.
 *
 * The endpoint is rate-limited per-IP on the backend; in addition we
 * dedupe by message+stack here so a render-loop doesn't fire 60 reports
 * per second from one tab.
 */

const SEEN = new Set<string>();
const MAX_SEEN = 500;

export interface ReportErrorOptions {
  /** Optional caller-supplied tag, e.g. 'window.onerror' or 'unhandledrejection'. */
  source?: string;
  /** Free-form context bundled into the report. Strings only — values get truncated server-side. */
  context?: Record<string, string>;
}

const API_BASE =
  (import.meta.env.VITE_API_URL as string | undefined) ?? 'http://localhost:3001/api';

const APP_VERSION = (import.meta.env.VITE_APP_VERSION as string | undefined) ?? 'dev';

export function reportError(error: unknown, opts: ReportErrorOptions = {}): void {
  if (typeof window === 'undefined') return;

  const { message, stack } = normalize(error);
  const fingerprint = `${message}␟${stack ?? ''}`;
  if (SEEN.has(fingerprint)) return;
  if (SEEN.size >= MAX_SEEN) SEEN.clear();
  SEEN.add(fingerprint);

  const body = JSON.stringify({
    message,
    stack,
    url: typeof window !== 'undefined' ? window.location.href : undefined,
    user_agent: typeof navigator !== 'undefined' ? navigator.userAgent : undefined,
    app_version: APP_VERSION,
    context: opts.source ? { source: opts.source, ...(opts.context ?? {}) } : opts.context,
  });

  // navigator.sendBeacon survives page unload; fall back to fetch if unavailable.
  try {
    if (typeof navigator !== 'undefined' && typeof navigator.sendBeacon === 'function') {
      const blob = new Blob([body], { type: 'application/json' });
      navigator.sendBeacon(`${API_BASE}/client-errors`, blob);
      return;
    }
  } catch {
    /* fall through to fetch */
  }
  void fetch(`${API_BASE}/client-errors`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body,
    credentials: 'include',
    keepalive: true,
  }).catch(() => {
    /* swallow — see file docstring */
  });
}

/** Install window-level handlers for uncaught errors and unhandled rejections. Idempotent. */
let installed = false;
export function installGlobalErrorReporters(): void {
  if (installed || typeof window === 'undefined') return;
  installed = true;
  window.addEventListener('error', (event) => {
    reportError(event.error ?? new Error(event.message), { source: 'window.onerror' });
  });
  window.addEventListener('unhandledrejection', (event) => {
    reportError(event.reason, { source: 'unhandledrejection' });
  });
}

function normalize(value: unknown): { message: string; stack: string | undefined } {
  if (value instanceof Error) {
    return { message: value.message || value.name || 'Error', stack: value.stack };
  }
  if (typeof value === 'string') return { message: value, stack: undefined };
  try {
    return { message: JSON.stringify(value), stack: undefined };
  } catch {
    return { message: String(value), stack: undefined };
  }
}

// For tests.
export function _resetForTests(): void {
  SEEN.clear();
  installed = false;
}
