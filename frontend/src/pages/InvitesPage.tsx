import { useState, useEffect } from 'react';
import { api } from '../api/client';
import type { Invitation } from '../types';

export default function InvitesPage() {
  const [invites, setInvites] = useState<Invitation[]>([]);
  const [newInvite, setNewInvite] = useState<{ code: string; url: string } | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    api.myInvites().then(i => setInvites(i as Invitation[])).catch(() => {});
  }, []);

  const handleGenerate = async () => {
    try {
      const res = await api.generateInvite() as { code: string; url: string };
      setNewInvite(res);
      api.myInvites().then(i => setInvites(i as Invitation[]));
    } catch {
      alert('You have reached your invite limit.');
    }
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
          <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 8 }}>
            Your invites are your reputation. If someone you invite gets flagged, your invite capacity decreases.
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
