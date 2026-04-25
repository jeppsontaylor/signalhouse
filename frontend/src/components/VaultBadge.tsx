/**
 * Visible chip shown next to Vault-only threads. Distinct from the AgentBadge —
 * vault is about *who can see this*, agents are about *who wrote it*.
 */
interface Props {
  isVaultOnly?: boolean | null;
  size?: 'sm' | 'md';
}

export function VaultBadge({ isVaultOnly, size = 'sm' }: Props) {
  if (!isVaultOnly) return null;
  const padding = size === 'md' ? '4px 10px' : '2px 8px';
  const fontSize = size === 'md' ? 12 : 11;
  return (
    <span
      title="Vault-only thread — visible only to Vault NDA signers"
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 4,
        padding,
        borderRadius: 4,
        background: 'rgba(139, 92, 246, 0.14)',
        border: '1px solid rgba(139, 92, 246, 0.4)',
        color: '#a78bfa',
        fontSize,
        fontWeight: 600,
        lineHeight: 1,
        whiteSpace: 'nowrap',
      }}
    >
      🔐 Vault
    </span>
  );
}
