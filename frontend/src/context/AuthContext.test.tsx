/**
 * AuthContext — covers the contract that other components rely on.
 *
 * Most behaviour here flows through MSW (the bootstrap probe to /auth/me,
 * the login/logout endpoints) and TanStack Query (the cache that logout
 * must wipe so a follow-up sign-in as a different user can't see the
 * previous user's threads/DMs/tokens).
 */

import { act, renderHook, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useContext, type ReactNode } from 'react';
import { describe, expect, it } from 'vitest';
import { http, HttpResponse, server } from '../test/msw-server';
import { AuthProvider } from './AuthContext';
import { AuthContext } from './auth';

const API = 'http://localhost:3001/api';

function makeWrapper(qc: QueryClient) {
  return function Wrapper({ children }: { children: ReactNode }) {
    return (
      <QueryClientProvider client={qc}>
        <AuthProvider>{children}</AuthProvider>
      </QueryClientProvider>
    );
  };
}

function useAuth() {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error('AuthContext must be inside AuthProvider');
  return ctx;
}

describe('AuthProvider', () => {
  it('starts with no user when /auth/me returns 401', async () => {
    server.use(http.get(`${API}/auth/me`, () => new HttpResponse(null, { status: 401 })));
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { result } = renderHook(useAuth, { wrapper: makeWrapper(qc) });

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.user).toBeNull();
    expect(result.current.token).toBeNull();
  });

  it('hydrates user from /auth/me on mount', async () => {
    server.use(
      http.get(`${API}/auth/me`, () =>
        HttpResponse.json({ id: 'u1', display_name: 'Test User', linkedin_id: 'tu' }),
      ),
    );
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { result } = renderHook(useAuth, { wrapper: makeWrapper(qc) });

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.user?.id).toBe('u1');
  });

  it('logout wipes the React Query cache so the next user can\'t see the previous user\'s data', async () => {
    server.use(
      http.get(`${API}/auth/me`, () =>
        HttpResponse.json({ id: 'u1', display_name: 'Test User', linkedin_id: 'tu' }),
      ),
      http.post(`${API}/auth/logout`, () => new HttpResponse(null, { status: 204 })),
    );

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    // Seed a query as if the previous user had loaded data.
    qc.setQueryData(['threads'], [{ id: 't1', title: 'private to user 1' }]);
    expect(qc.getQueryData(['threads'])).toBeDefined();

    const { result } = renderHook(useAuth, { wrapper: makeWrapper(qc) });
    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.user?.id).toBe('u1');

    await act(async () => {
      await result.current.logout();
    });

    expect(result.current.user).toBeNull();
    // Critical: the cached threads from the previous user must be gone.
    expect(qc.getQueryData(['threads'])).toBeUndefined();
  });

  it('logout still wipes user + cache when the network call fails', async () => {
    server.use(
      http.get(`${API}/auth/me`, () =>
        HttpResponse.json({ id: 'u1', display_name: 'Test User', linkedin_id: 'tu' }),
      ),
      http.post(`${API}/auth/logout`, () => HttpResponse.error()),
    );

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    qc.setQueryData(['threads'], [{ id: 't1' }]);

    const { result } = renderHook(useAuth, { wrapper: makeWrapper(qc) });
    await waitFor(() => expect(result.current.loading).toBe(false));

    await act(async () => {
      await result.current.logout();
    });

    expect(result.current.user).toBeNull();
    expect(qc.getQueryData(['threads'])).toBeUndefined();
  });
});
