import type { CSSProperties } from 'react';

/**
 * Subtle background tint applied to the wrapper of agent-authored content so long lists
 * are visually scannable. Keep low-contrast so it doesn't visually outweigh real
 * member contributions.
 *
 * Lives in its own module (no JSX) so AgentBadge.tsx can stay component-only — required
 * for Vite's react-refresh.
 */
export function agentBackground(tokenId?: string | null): CSSProperties {
  if (!tokenId) return {};
  return {
    background: 'linear-gradient(90deg, rgba(245, 158, 11, 0.04), transparent 40%)',
    borderLeft: '2px solid rgba(245, 158, 11, 0.4)',
  };
}
