import { createContext, useContext } from 'react';
import type { User } from '../types';

export interface AuthContextValue {
  user: User | null;
  /** @deprecated Token now lives in an httpOnly cookie and is unreadable from JS. Always null. */
  token: string | null;
  login: (username: string, password: string) => Promise<void>;
  logout: () => Promise<void>;
  loading: boolean;
  refreshUser: () => Promise<void>;
}

export const AuthContext = createContext<AuthContextValue | null>(null);

/**
 * Access the current auth state. Throws if used outside <AuthProvider>.
 *
 * Lives in its own module so AuthContext.tsx can stay component-only —
 * required for Vite's react-refresh to hot-reload the provider without
 * dropping context state.
 */
export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error('useAuth must be used within AuthProvider');
  return ctx;
}
