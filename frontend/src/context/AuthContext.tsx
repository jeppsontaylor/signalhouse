import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { api, ApiError } from '../api/client';
import type { User } from '../types';
import { AuthContext, type AuthContextValue } from './auth';

/**
 * Auth source of truth: the backend's httpOnly `signalhouse_session` cookie.
 *
 * The frontend never touches the JWT — that's why the cookie is HttpOnly. We bootstrap
 * the in-memory `user` state by calling `/auth/me`; if it 401s we know there's no valid
 * session. There's no token state to mirror.
 */
export function AuthProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient();
  const [user, setUser] = useState<User | null>(null);
  // We always run the bootstrap probe once on mount; until it resolves the route guard
  // shows a "Loading…" rather than redirecting to / on a transient cold load.
  const [loading, setLoading] = useState<boolean>(true);
  const bootstrappedRef = useRef(false);

  const refreshUser = useCallback(async () => {
    try {
      const u = await api.me();
      setUser(u);
    } catch (e) {
      // 401 is the expected "no valid session" response; anything else we log but treat
      // the same way — no user.
      if (!(e instanceof ApiError) || e.status !== 401) {
        console.warn('[auth] /auth/me probe failed:', e);
      }
      setUser(null);
    }
  }, []);

  useEffect(() => {
    if (bootstrappedRef.current) return;
    bootstrappedRef.current = true;
    let cancelled = false;
    queueMicrotask(() => {
      if (cancelled) return;
      refreshUser().finally(() => {
        if (!cancelled) setLoading(false);
      });
    });
    return () => {
      cancelled = true;
    };
  }, [refreshUser]);

  const login = useCallback(async (username: string, password: string) => {
    // The backend Set-Cookie header lands automatically thanks to credentials: 'include'.
    const res = await api.login(username, password);
    setUser(res.user);
  }, []);

  const logout = useCallback(async () => {
    // Best-effort cookie clear. Even if the network call fails the server will reject
    // any subsequent /auth/me; the local UI state is wiped immediately either way.
    try {
      await api.logout();
    } catch {
      /* swallow — UI proceeds */
    }
    setUser(null);
    // Wipe the React Query cache so a follow-up sign-in (different user) can't see
    // the previous user's threads / DMs / tokens.
    queryClient.clear();
  }, [queryClient]);

  const value: AuthContextValue = {
    user,
    // `token` is no longer in scope; kept on the type for compatibility but always null.
    token: null,
    login,
    logout,
    loading,
    refreshUser,
  };
  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}
