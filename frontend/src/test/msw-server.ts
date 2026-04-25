/**
 * MSW (Mock Service Worker) server used by Vitest tests.
 *
 * The default handlers are intentionally empty — every test that touches the
 * network adds its own with `server.use(http.get('/api/...', () => ...))`.
 * Unhandled requests log a warning (configured in `setup.ts`).
 *
 * If a handler is needed broadly enough that every test would want it, add it
 * here in `defaultHandlers`. The bar is high: most things should be per-test
 * so the test reads as a complete spec.
 */

import { setupServer } from 'msw/node';
import { http, HttpResponse } from 'msw';
import type { RequestHandler } from 'msw';

export const defaultHandlers: RequestHandler[] = [
  // Example (commented): a baseline /api/health handler.
  // http.get('/api/health', () => HttpResponse.text('ok')),
];

export const server = setupServer(...defaultHandlers);

// Re-export the most commonly needed bits so tests can write
// `import { http, HttpResponse, server } from '../test/msw-server'`.
export { http, HttpResponse };
