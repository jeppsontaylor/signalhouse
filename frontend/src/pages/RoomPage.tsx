import { useCallback, useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import { timeAgo } from '../utils/timeAgo';
import { MarkdownComposer } from '../components/MarkdownComposer';
import { AgentBadge } from '../components/AgentBadge';
import { VaultBadge } from '../components/VaultBadge';
import { SyntheticBadge } from '../components/SyntheticBadge';
import { agentBackground } from '../components/agentStyles';
import type { VaultFilterMode } from '../types';

export default function RoomPage() {
  const { slug } = useParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const { data: room } = useQuery({
    queryKey: ['room', slug],
    queryFn: () => api.getRoom(slug!),
    enabled: !!slug,
    staleTime: 60_000,
  });

  const { data: vaultStatus } = useQuery({
    queryKey: ['vault_nda_status'],
    queryFn: () => api.vaultNdaStatus(),
    staleTime: 60_000,
  });
  const canSeeVault = !!vaultStatus?.vault_access;

  const [filter, setFilter] = useState<VaultFilterMode>('all');

  const { data: threads = [], isLoading } = useQuery({
    queryKey: ['threads', slug, filter],
    queryFn: () => api.getThreads(slug!, { vault_filter: filter }),
    enabled: !!slug,
  });

  const [showCreate, setShowCreate] = useState(false);
  const [newTitle, setNewTitle] = useState('');
  const [newContent, setNewContent] = useState('');
  const [imageUrl, setImageUrl] = useState('');
  const [isVaultOnly, setIsVaultOnly] = useState(false);

  const createMutation = useMutation({
    mutationFn: (payload: { title: string; content: string; image_url?: string; is_vault_only?: boolean }) =>
      api.createThread(slug!, payload),
    onSuccess: () => {
      setShowCreate(false);
      setNewTitle('');
      setNewContent('');
      setImageUrl('');
      setIsVaultOnly(false);
      queryClient.invalidateQueries({ queryKey: ['threads', slug] });
      queryClient.invalidateQueries({ queryKey: ['commons'] });
    },
  });

  const handleCreate = useCallback(() => {
    if (!slug || !newTitle.trim() || !newContent.trim()) return;
    createMutation.mutate({
      title: newTitle.trim(),
      content: newContent,
      image_url: imageUrl || undefined,
      is_vault_only: isVaultOnly,
    });
  }, [slug, newTitle, newContent, imageUrl, isVaultOnly, createMutation]);

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">
          {room?.icon} {room?.name || 'Loading...'}
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          {canSeeVault && <RoomFilter current={filter} onChange={setFilter} />}
          <button className="btn btn-primary btn-sm" onClick={() => setShowCreate(true)}>
            + New Thread
          </button>
        </div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 800 }}>
          {room?.description && (
            <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 20 }}>{room.description}</p>
          )}

          {showCreate && (
            <div className="glass" style={{ padding: 20, marginBottom: 20 }}>
              <h3 style={{ fontSize: 15, marginBottom: 12 }}>Start a Thread</h3>
              <div className="form-group">
                <input placeholder="Thread title" value={newTitle} onChange={(e) => setNewTitle(e.target.value)} />
              </div>
              <div className="form-group">
                <MarkdownComposer
                  value={newContent}
                  onChange={setNewContent}
                  placeholder="What's on your mind?"
                  minHeight={140}
                />
              </div>
              <div className="form-group">
                <input
                  placeholder="Attach image URL (optional)..."
                  value={imageUrl}
                  onChange={(e) => setImageUrl(e.target.value)}
                />
              </div>
              {canSeeVault && (
                <label
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 8,
                    padding: 10,
                    marginBottom: 12,
                    borderRadius: 6,
                    background: isVaultOnly ? 'rgba(139, 92, 246, 0.08)' : 'transparent',
                    border: '1px solid var(--border)',
                    cursor: 'pointer',
                  }}
                >
                  <input
                    type="checkbox"
                    checked={isVaultOnly}
                    onChange={(e) => setIsVaultOnly(e.target.checked)}
                    style={{ width: 'auto' }}
                  />
                  <span style={{ fontSize: 13 }}>
                    🔐 <strong>Vault-only</strong> — visible only to other Vault NDA signers. Replies from non-signers are blocked.
                  </span>
                </label>
              )}
              <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
                <button className="btn btn-ghost btn-sm" onClick={() => setShowCreate(false)}>
                  Cancel
                </button>
                <button
                  className="btn btn-primary btn-sm"
                  onClick={handleCreate}
                  disabled={createMutation.isPending || !newTitle.trim() || !newContent.trim()}
                >
                  {createMutation.isPending ? 'Posting…' : 'Post'}
                </button>
              </div>
            </div>
          )}

          <div className="glass" style={{ overflow: 'hidden' }}>
            {isLoading ? (
              <div className="empty-state"><h3>Loading threads...</h3></div>
            ) : threads.length === 0 ? (
              <div className="empty-state">
                <h3>No threads yet</h3>
                <p>Start the conversation.</p>
              </div>
            ) : (
              threads.map((t) => (
                <div
                  key={t.id}
                  className="thread-card"
                  style={agentBackground(t.posted_via_token_id)}
                  onClick={() => navigate(`/app/threads/${t.id}`)}
                >
                  <div className="meta" style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <span>By {t.author?.display_name}</span>
                    <SyntheticBadge isSynthetic={t.author?.is_synthetic} />
                    <AgentBadge tokenId={t.posted_via_token_id} />
                    <VaultBadge isVaultOnly={t.is_vault_only} />
                    <span style={{ marginLeft: 'auto' }}>{timeAgo(t.last_activity_at)}</span>
                  </div>
                  <h4>{t.title}</h4>
                  <div className="footer">
                    <span>{t.reply_count} replies</span>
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

function RoomFilter({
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
