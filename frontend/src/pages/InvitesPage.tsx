import { useState } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import type { InviteResponse } from '../types';

export default function InvitesPage() {
  const queryClient = useQueryClient();
  const [newInvite, setNewInvite] = useState<InviteResponse | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);

  const { data: invites = [] } = useQuery({
    queryKey: ['my_invites'],
    queryFn: () => api.myInvites(),
  });

  const generateMutation = useMutation({
    mutationFn: () => api.generateInvite(),
    onSuccess: (res) => {
      setNewInvite(res);
      queryClient.invalidateQueries({ queryKey: ['my_invites'] });
    },
    onError: () => alert('You have reached your invite limit.'),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => api.deleteInvite(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['my_invites'] });
      setDeletingId(null);
    },
    onError: () => {
      setDeletingId(null);
      alert('Could not delete invite. It may have already been claimed.');
    },
  });

  const copyLink = (code: string) => {
    navigator.clipboard.writeText(`${window.location.origin}/invite/${code}`);
    setCopied(code);
    setTimeout(() => setCopied(null), 2000);
  };

  const handleDelete = (id: string) => {
    setDeletingId(id);
  };

  const confirmDelete = (id: string) => {
    deleteMutation.mutate(id);
  };

  const pending = invites.filter(i => i.status === 'pending');
  const claimed = invites.filter(i => i.status !== 'pending');

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">🔗 Invites</div>
        <button
          className="btn btn-primary btn-sm"
          onClick={() => generateMutation.mutate()}
          disabled={generateMutation.isPending}
        >
          {generateMutation.isPending ? 'Generating…' : 'Generate Invite'}
        </button>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 600 }}>
          <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 8, lineHeight: 1.5 }}>
            Your invites define the network's immune system. Invite high-signal contributors
            and your own reputation score compounds. Choose carefully — if someone you sponsor
            degrades the Commons, your invite capacity evaporates.
          </p>
          <p style={{ color: 'var(--text-muted)', fontSize: 13, marginBottom: 24 }}>
            Every invite is a sponsor bond. Revoke unused links at any time.
          </p>

          {newInvite && (
            <div className="glass" style={{ padding: 20, marginBottom: 20, border: '1px solid var(--accent)' }}>
              <h4 style={{ fontSize: 14, marginBottom: 8, color: 'var(--accent)' }}>✓ New Invite Created</h4>
              <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                <code style={{ flex: 1, padding: 8, background: 'rgba(0,0,0,0.3)', borderRadius: 6, fontSize: 13, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {window.location.origin}/invite/{newInvite.code}
                </code>
                <button className="btn btn-ghost btn-sm" onClick={() => copyLink(newInvite.code)}>
                  {copied === newInvite.code ? '✓ Copied' : 'Copy'}
                </button>
              </div>
            </div>
          )}

          <div className="glass" style={{ overflow: 'hidden' }}>
            <div className="panel-header">
              <h3>Pending <span style={{ color: 'var(--text-muted)', fontWeight: 400 }}>({pending.length})</span></h3>
            </div>
            {pending.length === 0 ? (
              <div className="empty-state" style={{ padding: '32px 20px' }}>
                <p>No pending invites. Generate one above.</p>
              </div>
            ) : pending.map(inv => (
              <div key={inv.id} style={{
                padding: '12px 20px',
                borderBottom: '1px solid var(--border)',
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
                gap: 12,
              }}>
                <code style={{ fontSize: 13, color: 'var(--text-dim)', flex: 1, overflow: 'hidden', textOverflow: 'ellipsis' }}>
                  {inv.code}
                </code>

                {deletingId === inv.id ? (
                  <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexShrink: 0 }}>
                    <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>Revoke?</span>
                    <button
                      className="btn btn-sm"
                      style={{ background: 'var(--red)', color: '#fff', border: 'none' }}
                      onClick={() => confirmDelete(inv.id)}
                      disabled={deleteMutation.isPending}
                    >
                      {deleteMutation.isPending ? '…' : 'Yes, revoke'}
                    </button>
                    <button className="btn btn-ghost btn-sm" onClick={() => setDeletingId(null)}>
                      Cancel
                    </button>
                  </div>
                ) : (
                  <div style={{ display: 'flex', gap: 6, flexShrink: 0 }}>
                    <button className="btn btn-ghost btn-sm" onClick={() => copyLink(inv.code)}>
                      {copied === inv.code ? '✓ Copied' : 'Copy'}
                    </button>
                    <button
                      className="btn btn-ghost btn-sm"
                      style={{ color: 'var(--text-muted)' }}
                      onClick={() => handleDelete(inv.id)}
                      title="Revoke this invite"
                    >
                      Revoke
                    </button>
                  </div>
                )}
              </div>
            ))}
          </div>

          {claimed.length > 0 && (
            <div className="glass" style={{ overflow: 'hidden', marginTop: 16 }}>
              <div className="panel-header">
                <h3>Claimed <span style={{ color: 'var(--text-muted)', fontWeight: 400 }}>({claimed.length})</span></h3>
              </div>
              {claimed.map(inv => (
                <div key={inv.id} style={{
                  padding: '12px 20px',
                  borderBottom: '1px solid var(--border)',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 12,
                  opacity: 0.6,
                }}>
                  <code style={{ fontSize: 13, color: 'var(--text-dim)', flex: 1, overflow: 'hidden', textOverflow: 'ellipsis' }}>
                    {inv.code}
                  </code>
                  <span style={{ fontSize: 12, padding: '2px 8px', borderRadius: 4, background: 'rgba(74,222,128,0.1)', color: 'var(--green)', flexShrink: 0 }}>
                    claimed
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </>
  );
}
