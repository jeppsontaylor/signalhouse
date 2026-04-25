/**
 * Vitest setup, run once before every test file.
 *
 * - Wires `@testing-library/jest-dom` so DOM matchers (`toBeInTheDocument`,
 *   `toHaveAttribute`, etc.) are available everywhere.
 * - Establishes the MSW server lifecycle: start before all tests, reset
 *   handlers between tests, close at end. Individual tests use
 *   `server.use(http.get(...))` to override per-test.
 *
 * If you need to skip MSW in a single file, pass `--no-isolate` is NOT the
 * answer — instead, narrow the file's overrides via `server.resetHandlers()`.
 */

import '@testing-library/jest-dom/vitest';
import { afterAll, afterEach, beforeAll } from 'vitest';
import { server } from './msw-server';

beforeAll(() => server.listen({ onUnhandledRequest: 'warn' }));
afterEach(() => server.resetHandlers());
afterAll(() => server.close());
