import { useState } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import type { InviteResponse } from '../types';

export default function InvitesPage() {
  const queryClient = useQueryClient();
  const [newInvite, setNewInvite] = useState<InviteResponse | null>(null);
  const [copied, setCopied] = useState(false);

  const { data: invites = [] } = useQuery({
    queryKey: ['my_invites'],
    queryFn: () => api.myInvites()
  });

  const generateMutation = useMutation({
    mutationFn: () => api.generateInvite(),
    onSuccess: (res) => {
      setNewInvite(res);
      queryClient.invalidateQueries({ queryKey: ['my_invites'] });
    },
    onError: () => alert('You have reached your invite limit.')
  });

  const handleGenerate = () => {
    generateMutation.mutate();
  };

  const copyLink = (code: string) => {
    navigator.clipboard.writeText(`${window.location.origin}/invite/${code}`);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">🔗 Invites</div>
        <button className="btn btn-primary btn-sm" onClick={handleGenerate}>
          Generate Invite
        </button>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 600 }}>
          <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 8, lineHeight: 1.5 }}>
            Your invites define the network's immune system. Invite high-signal contributors and your own reputation score compounds. But choose carefully—if someone you sponsor degrades the Commons, your invite capacity evaporates.
          </p>
          <p style={{ color: 'var(--text-muted)', fontSize: 13, marginBottom: 20 }}>
            Every invite is a sponsor bond.
          </p>

          {newInvite && (
            <div className="glass" style={{ padding: 20, marginBottom: 20, border: '1px solid var(--accent)' }}>
              <h4 style={{ fontSize: 14, marginBottom: 8, color: 'var(--accent)' }}>✓ New Invite Created</h4>
              <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                <code style={{ flex: 1, padding: 8, background: 'rgba(0,0,0,0.3)', borderRadius: 6, fontSize: 13 }}>
                  {window.location.origin}/invite/{newInvite.code}
                </code>
                <button className="btn btn-ghost btn-sm" onClick={() => copyLink(newInvite.code)}>
                  {copied ? '✓ Copied' : 'Copy'}
                </button>
              </div>
            </div>
          )}

          <div className="glass" style={{ overflow: 'hidden' }}>
            <div className="panel-header">
              <h3>Your Invites</h3>
            </div>
            {invites.length === 0 ? (
              <div className="empty-state">
                <h3>No invites yet</h3>
                <p>Generate your first invite above.</p>
              </div>
            ) : invites.map(inv => (
              <div key={inv.id} style={{ padding: '12px 20px', borderBottom: '1px solid var(--border)', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <div>
                  <code style={{ fontSize: 13 }}>{inv.code}</code>
                  <span style={{
                    marginLeft: 10, fontSize: 12, padding: '2px 8px', borderRadius: 4,
                    background: inv.status === 'pending' ? 'var(--accent-soft)' : 'rgba(74,222,128,0.1)',
                    color: inv.status === 'pending' ? 'var(--accent)' : 'var(--green)',
                  }}>
                    {inv.status}
                  </span>
                </div>
                {inv.status === 'pending' && (
                  <button className="btn btn-ghost btn-sm" onClick={() => copyLink(inv.code)}>Copy</button>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>
    </>
  );
}
