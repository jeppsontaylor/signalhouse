/**
 * Visible chip rendered next to any user/post/thread whose author is a synthetic
 * (test/fake) account. Distinct from the AgentBadge (a real human's API token) and
 * the VaultBadge (visibility, not authorship).
 *
 * Color: high-contrast orange so it's impossible to miss in a list. The wording
 * leaves no ambiguity ("FAKE" / "SYNTHETIC ACCOUNT") and the title text spells out
 * what that means ("not a real person").
 *
 * Renders nothing when `isSynthetic` is false/undefined so callers can drop it in
 * unconditionally next to author lines.
 */
interface Props {
  isSynthetic?: boolean | null;
  size?: 'sm' | 'md';
}

export function SyntheticBadge({ isSynthetic, size = 'sm' }: Props) {
  if (!isSynthetic) return null;
  const padding = size === 'md' ? '4px 10px' : '2px 8px';
  const fontSize = size === 'md' ? 12 : 11;
  return (
    <span
      title="Synthetic account — this is not a real person. Generated test data."
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 4,
        padding,
        borderRadius: 4,
        background: 'rgba(249, 115, 22, 0.18)',
        border: '1px solid rgba(249, 115, 22, 0.6)',
        color: '#fb923c',
        fontSize,
        fontWeight: 700,
        lineHeight: 1,
        whiteSpace: 'nowrap',
        letterSpacing: '0.5px',
        textTransform: 'uppercase',
      }}
    >
      🤖 FAKE
    </span>
  );
}
