import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { api } from '../api/client';
import { timeAgo } from '../utils/timeAgo';
import { AgentBadge } from '../components/AgentBadge';
import { VaultBadge } from '../components/VaultBadge';
import { SyntheticBadge } from '../components/SyntheticBadge';
import { agentBackground } from '../components/agentStyles';
import type { VaultFilterMode } from '../types';

export default function CommonsPage() {
  const navigate = useNavigate();
  // Whether the user has signed the Vault NDA — if yes, show the filter toggle.
  const { data: vaultStatus } = useQuery({
    queryKey: ['vault_nda_status'],
    queryFn: () => api.vaultNdaStatus(),
    staleTime: 60_000,
  });
  const canSeeVault = !!vaultStatus?.vault_access;

  const [filter, setFilter] = useState<VaultFilterMode>('all');

  const { data: threads, isLoading } = useQuery({
    queryKey: ['commons', filter],
    queryFn: () => api.getCommons({ vault_filter: filter }),
  });

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">🏠 Commons</div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          {canSeeVault && (
            <VaultFilter current={filter} onChange={setFilter} />
          )}
          <span className="invite-pill">🛡 Invite Only</span>
        </div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 800 }}>
          <h2 style={{ fontSize: 20, fontWeight: 600, marginBottom: 4 }}>Welcome back</h2>
          <p style={{ color: 'var(--text-dim)', marginBottom: 24, fontSize: 14 }}>
            The latest activity across all rooms.
          </p>

          {!canSeeVault && (
            <div
              style={{
                padding: '10px 14px',
                marginBottom: 16,
                borderRadius: 8,
                border: '1px solid rgba(139, 92, 246, 0.3)',
                background: 'rgba(139, 92, 246, 0.05)',
                fontSize: 13,
                color: 'var(--text-dim)',
              }}
            >
              <strong style={{ color: '#a78bfa' }}>🔐 Vault threads are hidden from you.</strong>{' '}
              Sign the Vault NDA from <a href="/app/vault-nda" style={{ color: 'var(--accent)' }}>/app/vault-nda</a> to unlock confidential content.
            </div>
          )}

          <div className="glass" style={{ overflow: 'hidden' }}>
            {isLoading ? (
              <div className="empty-state"><h3>Loading threads...</h3></div>
            ) : threads?.length === 0 ? (
              <div className="empty-state">
                <h3>No activity yet.</h3>
                {filter === 'vault_only' && (
                  <p>No Vault threads in the window. Switch filter to "All" to see public activity.</p>
                )}
              </div>
            ) : (
              threads?.map((t) => (
                <div
                  key={t.id}
                  className="thread-card"
                  style={agentBackground(t.posted_via_token_id)}
                  onClick={() => navigate(`/app/threads/${t.id}`)}
                >
                  <div className="meta">
                    <span
                      style={{ color: 'var(--accent)', cursor: 'pointer' }}
                      onClick={(e) => {
                        e.stopPropagation();
                        navigate(`/app/rooms/${t.room_slug}`);
                      }}
                    >
                      {t.room_name}
                    </span>
                    <span>{timeAgo(t.last_activity_at)}</span>
                  </div>
                  <h4 style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <VaultBadge isVaultOnly={t.is_vault_only} />
                    <span>{t.title}</span>
                  </h4>
                  <div
                    className="footer"
                    style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}
                  >
                    <span>By {t.author?.display_name || 'Anonymous'}</span>
                    <SyntheticBadge isSynthetic={t.author?.is_synthetic} />
                    <AgentBadge tokenId={t.posted_via_token_id} />
                    <span style={{ marginLeft: 'auto' }}>{t.reply_count} replies</span>
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </>
  );
}

/** Three-way filter toggle. Only rendered for Vault NDA signers. */
function VaultFilter({
  current,
  onChange,
}: {
  current: VaultFilterMode;
  onChange: (v: VaultFilterMode) => void;
}) {
  const options: { value: VaultFilterMode; label: string }[] = [
    { value: 'all', label: 'All' },
    { value: 'public', label: 'Public' },
    { value: 'vault_only', label: '🔐 Vault' },
  ];
  return (
    <div
      role="radiogroup"
      aria-label="Filter threads by confidentiality"
      style={{ display: 'flex', gap: 2, padding: 2, borderRadius: 6, background: 'rgba(255,255,255,0.04)', border: '1px solid var(--border)' }}
    >
      {options.map((o) => {
        const active = o.value === current;
        return (
          <button
            key={o.value}
            role="radio"
            aria-checked={active}
            onClick={() => onChange(o.value)}
            style={{
              padding: '4px 10px',
              borderRadius: 4,
              border: 'none',
              cursor: 'pointer',
              fontSize: 12,
              fontWeight: active ? 600 : 400,
              background: active ? 'var(--accent-soft)' : 'transparent',
              color: active ? 'var(--accent)' : 'var(--text-dim)',
            }}
          >
            {o.label}
          </button>
        );
      })}
    </div>
  );
}
