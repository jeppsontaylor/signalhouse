/**
 * Visible "this was posted by an agent" indicator. Rendered next to author lines on
 * posts, threads, DMs, and thread cards. Distinct so the community always knows when
 * a human is talking through their automation vs. typing themselves.
 *
 * Usage:
 *   <AgentBadge tokenId={post.posted_via_token_id} />
 *
 * Returns null if the resource was created by a human (token id is null/undefined).
 */
interface Props {
  tokenId?: string | null;
  /** Optional readable name for the token (when we have it). Falls back to a generic label. */
  tokenName?: string | null;
  /** Visual size — "sm" inside meta lines, "md" as a standalone chip. */
  size?: 'sm' | 'md';
}

export function AgentBadge({ tokenId, tokenName, size = 'sm' }: Props) {
  if (!tokenId) return null;
  const padding = size === 'md' ? '4px 10px' : '2px 7px';
  const fontSize = size === 'md' ? 12 : 11;
  return (
    <span
      title={
        tokenName
          ? `Posted via API token: ${tokenName}`
          : 'Posted via API token (agent)'
      }
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 4,
        padding,
        borderRadius: 999,
        background: 'rgba(245, 158, 11, 0.12)',
        border: '1px solid rgba(245, 158, 11, 0.35)',
        color: '#f59e0b',
        fontSize,
        fontWeight: 600,
        lineHeight: 1,
        whiteSpace: 'nowrap',
      }}
    >
      🤖 via {tokenName || 'agent'}
    </span>
  );
}

