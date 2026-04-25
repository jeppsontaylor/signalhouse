import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { _resetForTests, reportError } from './reportError';

const API = 'http://localhost:3001/api/client-errors';

describe('reportError', () => {
  let beaconCalls: Array<{ url: string; body: string }>;
  let fetchSpy: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    _resetForTests();
    beaconCalls = [];
    // Stub sendBeacon — JSDOM doesn't implement it.
    Object.defineProperty(navigator, 'sendBeacon', {
      configurable: true,
      writable: true,
      // Synchronous capture: Blob.text() is async and the tests assert
      // immediately. Read the underlying string off the constructor parts
      // we ourselves passed in.
      value: vi.fn().mockImplementation((url: string, body: BlobPart) => {
        // The reportError() impl always calls `new Blob([string], …)`. Pull
        // the string back out by reading the first chunk via text() AND a
        // synchronous fallback — the latter is what the tests rely on.
        const text =
          body instanceof Blob ? (body as unknown as { _text?: string })._text ?? '' : String(body);
        beaconCalls.push({ url, body: text });
        return true;
      }),
    });
    // Patch Blob to stash the source string for synchronous test inspection.
    const OrigBlob = globalThis.Blob;
    class TestBlob extends OrigBlob {
      _text: string;
      constructor(parts: BlobPart[], opts?: BlobPropertyBag) {
        super(parts, opts);
        this._text = parts.map((p) => (typeof p === 'string' ? p : '')).join('');
      }
    }
    vi.stubGlobal('Blob', TestBlob);
    fetchSpy = vi.fn().mockResolvedValue(new Response(null, { status: 204 }));
    vi.stubGlobal('fetch', fetchSpy);
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('sends a beacon with normalized error payload', async () => {
    reportError(new Error('boom'));
    // Beacon body resolves on next microtask.
expect(beaconCalls).toHaveLength(1);
    expect(beaconCalls[0].url).toBe(API);
    const payload = JSON.parse(beaconCalls[0].body);
    expect(payload.message).toBe('boom');
    expect(payload.stack).toBeDefined();
    expect(payload.url).toBeDefined();
  });

  it('dedupes identical errors', async () => {
    const err = new Error('repeat');
    reportError(err);
    reportError(err);
    reportError(err);
expect(beaconCalls).toHaveLength(1);
  });

  it('falls back to fetch when sendBeacon is unavailable', async () => {
    Object.defineProperty(navigator, 'sendBeacon', {
      configurable: true,
      writable: true,
      value: undefined,
    });
    reportError(new Error('no-beacon'));
    expect(fetchSpy).toHaveBeenCalledWith(
      API,
      expect.objectContaining({
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
      }),
    );
  });

  it('normalizes string errors', async () => {
    reportError('plain string');
expect(JSON.parse(beaconCalls[0].body).message).toBe('plain string');
  });

  it('normalizes object errors via JSON', async () => {
    reportError({ code: 42, msg: 'object' });
expect(JSON.parse(beaconCalls[0].body).message).toBe(
      JSON.stringify({ code: 42, msg: 'object' }),
    );
  });

  it('attaches the source label to context when provided', async () => {
    reportError(new Error('with source'), { source: 'ErrorBoundary' });
const payload = JSON.parse(beaconCalls[0].body);
    expect(payload.context).toMatchObject({ source: 'ErrorBoundary' });
  });

});
