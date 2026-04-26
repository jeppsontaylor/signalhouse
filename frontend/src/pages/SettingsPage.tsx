import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { useAuth } from '../context/auth';
import { api } from '../api/client';

export default function SettingsPage() {
  const { user, refreshUser, logout } = useAuth();
  const navigate = useNavigate();
  const [form, setForm] = useState({
    display_name: user?.display_name || '',
    anonymous_name: user?.anonymous_name || '',
    is_anonymous: user?.is_anonymous || false,
    title: user?.title || '',
    company: user?.company || '',
    city: user?.city || '',
    bio: user?.bio || '',
    dm_permission: user?.dm_permission || 'anyone',
  });
  const [saved, setSaved] = useState(false);

  const handleSave = async () => {
    await api.updateProfile(form);
    await refreshUser();
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">⚙️ Settings</div>
        {saved && <span style={{ color: 'var(--green)', fontSize: 14 }}>✓ Saved</span>}
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 600 }}>
          <div className="glass" style={{ padding: 24 }}>
            <h3 style={{ fontSize: 16, marginBottom: 20 }}>Profile</h3>

            <div className="settings-grid">
              <div className="form-group">
                <label>Display Name</label>
                <input value={form.display_name} onChange={e => setForm({ ...form, display_name: e.target.value })} />
              </div>
              <div className="form-group">
                <label>Title</label>
                <input value={form.title} onChange={e => setForm({ ...form, title: e.target.value })} />
              </div>
              <div className="form-group">
                <label>Company</label>
                <input value={form.company} onChange={e => setForm({ ...form, company: e.target.value })} />
              </div>
              <div className="form-group">
                <label>City</label>
                <input value={form.city} onChange={e => setForm({ ...form, city: e.target.value })} />
              </div>
            </div>

            <div className="form-group">
              <label>Bio</label>
              <textarea value={form.bio} onChange={e => setForm({ ...form, bio: e.target.value })} />
            </div>

            <div style={{ padding: 16, marginTop: 16, background: 'rgba(255,255,255,0.03)', borderRadius: 8, border: '1px solid rgba(255,255,255,0.1)' }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <div>
                  <h4 style={{ fontSize: 16, margin: 0, display: 'flex', alignItems: 'center', gap: 6 }}>
                    Community Standing
                    {user?.reputation_score && user.reputation_score < 80 && (
                      <span style={{ color: 'var(--red)', fontSize: 12, border: '1px solid var(--red)', padding: '2px 6px', borderRadius: 12 }}>Warning</span>
                    )}
                  </h4>
                  <p style={{ color: 'var(--text-dim)', fontSize: 13, margin: '4px 0 0' }}>Your current trust score based on community feedback.</p>
                </div>
                <div style={{ fontSize: 24, fontWeight: 700, color: user?.reputation_score && user.reputation_score < 70 ? 'var(--red)' : 'var(--accent)' }}>
                  {user?.reputation_score ?? 100} / 100
                </div>
              </div>
            </div>

            <h3 style={{ fontSize: 16, margin: '24px 0 16px' }}>Privacy</h3>

            <div className="form-group">
              <label style={{ display: 'flex', alignItems: 'center', gap: 8, cursor: 'pointer' }}>
                <input type="checkbox" checked={form.is_anonymous}
                  onChange={e => setForm({ ...form, is_anonymous: e.target.checked })}
                  style={{ width: 'auto' }} />
                Go anonymous (show alias instead of real name)
              </label>
            </div>

            {form.is_anonymous && (
              <div className="form-group">
                <label>Anonymous Name</label>
                <input placeholder="e.g., ghost_architect" value={form.anonymous_name}
                  onChange={e => setForm({ ...form, anonymous_name: e.target.value })} />
              </div>
            )}

            <div className="form-group">
              <label>Who can message you directly?</label>
              <select value={form.dm_permission} onChange={e => setForm({ ...form, dm_permission: e.target.value })}>
                <option value="anyone">Anyone</option>
                <option value="members_only">Active members only</option>
                <option value="nobody">Nobody (disable DMs)</option>
              </select>
            </div>

            <button className="btn btn-primary" onClick={handleSave} style={{ marginTop: 8 }}>
              Save Changes
            </button>
          </div>

          {/* ── Vault NDA status ────────────────────────────────────────────── */}
          <VaultNdaPanel />

          {/* ── Change password ─────────────────────────────────────────────── */}
          <ChangePasswordPanel />

          {/* ── Sign out ────────────────────────────────────────────────────── */}
          <div className="glass" style={{ padding: 24, marginTop: 24 }}>
            <h3 style={{ fontSize: 16, marginBottom: 6 }}>Session</h3>
            <p style={{ color: 'var(--text-dim)', fontSize: 13, marginBottom: 16, lineHeight: 1.6 }}>
              Signed in as <strong>{user?.display_name}</strong> ({user?.linkedin_id}).
            </p>
            <button
              className="btn btn-ghost btn-sm"
              data-testid="settings-signout-btn"
              onClick={async () => { await logout(); navigate('/'); }}
            >
              🚪 Sign out
            </button>
          </div>

          {/* ── Privacy / GDPR ──────────────────────────────────────────────── */}
          <div className="glass" style={{ padding: 24, marginTop: 24 }}>
            <h3 style={{ fontSize: 16, marginBottom: 6 }}>Your data</h3>
            <p style={{ color: 'var(--text-dim)', fontSize: 13, marginBottom: 16, lineHeight: 1.6 }}>
              Export a copy of everything we have on you, or permanently delete your account.
              Deletion is immediate and cannot be undone — your posts, threads, DMs, flags,
              and API tokens are all removed.
            </p>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <button
                className="btn btn-ghost btn-sm"
                onClick={async () => {
                  try {
                    const data = await api.exportMyData();
                    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
                    const url = URL.createObjectURL(blob);
                    const a = document.createElement('a');
                    a.href = url;
                    a.download = `signalhouse-export-${new Date().toISOString().split('T')[0]}.json`;
                    a.click();
                    URL.revokeObjectURL(url);
                  } catch {
                    alert('Export failed. Please try again.');
                  }
                }}
              >
                📦 Download my data (JSON)
              </button>
              <button
                className="btn btn-ghost btn-sm"
                style={{ color: 'var(--red)', borderColor: 'var(--red-soft)' }}
                onClick={async () => {
                  const first = confirm(
                    'Permanently delete your account?\n\nThis cannot be undone. Every post, DM, and API token you own will be deleted.',
                  );
                  if (!first) return;
                  const typed = prompt('Type DELETE to confirm:');
                  if (typed !== 'DELETE') return;
                  try {
                    await api.deleteMyAccount();
                    await logout();
                    navigate('/');
                  } catch (e: unknown) {
                    const status = (e as { status?: number })?.status;
                    if (status === 409) {
                      alert('Stewards cannot self-delete. Hand off the steward role first.');
                    } else {
                      alert('Delete failed. Please try again.');
                    }
                  }
                }}
              >
                🗑 Delete my account
              </button>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}

/**
 * Collapsible "Change password" panel. Lives here because it's self-contained and
 * only used from SettingsPage. Calls PUT /auth/change-password which verifies the
 * current password server-side, rotates the hash, and re-issues the cookie so the
 * current tab doesn't have to re-login.
 */
function ChangePasswordPanel() {
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [confirm, setConfirm] = useState('');
  const [msg, setMsg] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null);
  const [pending, setPending] = useState(false);

  const submit = async () => {
    setMsg(null);
    if (!current || !next) {
      setMsg({ kind: 'err', text: 'Fill in all fields.' });
      return;
    }
    if (next.length < 8) {
      setMsg({ kind: 'err', text: 'New password must be at least 8 characters.' });
      return;
    }
    if (next !== confirm) {
      setMsg({ kind: 'err', text: 'New passwords do not match.' });
      return;
    }
    setPending(true);
    try {
      await api.changePassword(current, next);
      setCurrent('');
      setNext('');
      setConfirm('');
      setMsg({ kind: 'ok', text: 'Password updated.' });
    } catch (e: unknown) {
      const status = (e as { status?: number })?.status;
      if (status === 401) setMsg({ kind: 'err', text: 'Current password is wrong.' });
      else if (status === 400) setMsg({ kind: 'err', text: 'New password did not meet policy.' });
      else if (status === 403) setMsg({ kind: 'err', text: 'Password change requires a browser session (not an API token).' });
      else setMsg({ kind: 'err', text: 'Change failed. Try again.' });
    } finally {
      setPending(false);
    }
  };

  return (
    <div className="glass" style={{ padding: 24, marginTop: 24 }}>
      <h3 style={{ fontSize: 16, marginBottom: 6 }}>Password</h3>
      <p style={{ color: 'var(--text-dim)', fontSize: 13, marginBottom: 16 }}>
        Change your password. You&apos;ll stay signed in on this device.
      </p>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr', gap: 10, maxWidth: 420 }}>
        <input
          type="password"
          placeholder="Current password"
          autoComplete="current-password"
          value={current}
          onChange={e => setCurrent(e.target.value)}
        />
        <input
          type="password"
          placeholder="New password (min 8 chars)"
          autoComplete="new-password"
          value={next}
          onChange={e => setNext(e.target.value)}
          maxLength={128}
        />
        <input
          type="password"
          placeholder="Confirm new password"
          autoComplete="new-password"
          value={confirm}
          onChange={e => setConfirm(e.target.value)}
          maxLength={128}
        />
        <div>
          <button className="btn btn-primary btn-sm" onClick={submit} disabled={pending}>
            {pending ? 'Updating…' : 'Change password'}
          </button>
        </div>
        {msg && (
          <p
            style={{
              fontSize: 13,
              color: msg.kind === 'ok' ? 'var(--green)' : 'var(--red)',
              marginTop: 4,
            }}
            role={msg.kind === 'err' ? 'alert' : 'status'}
          >
            {msg.kind === 'ok' ? '✓ ' : ''}{msg.text}
          </p>
        )}
      </div>
    </div>
  );
}

/**
 * Settings card surfacing the user's Vault NDA status. Non-signers get a prominent
 * call-to-action; signers get their signed-on date plus a link to the printable
 * document for their records.
 */
function VaultNdaPanel() {
  const navigate = useNavigate();
  const { data: status, isLoading } = useQuery({
    queryKey: ['vault_nda_status'],
    queryFn: () => api.vaultNdaStatus(),
    staleTime: 60_000,
  });
  if (isLoading) return null;

  if (status?.vault_access) {
    const signedAt = status.signature && new Date(status.signature.signed_at);
    return (
      <div className="glass" style={{ padding: 20, marginTop: 24, borderLeft: '4px solid var(--green)' }}>
        <h3 style={{ fontSize: 15, marginBottom: 6 }}>🔐 Vault NDA — Signed</h3>
        <p style={{ color: 'var(--text-dim)', fontSize: 13, marginBottom: 12 }}>
          You signed v{status.signature?.nda_version} on{' '}
          <strong>{signedAt?.toLocaleString()}</strong>. Vault threads are visible to you;
          threads you create can be marked Vault-only.
        </p>
        <a
          href={api.vaultNdaMyDocumentUrl()}
          target="_blank"
          rel="noopener noreferrer"
          className="btn btn-ghost btn-sm"
        >
          📄 View / print my signed document
        </a>
      </div>
    );
  }

  // Signed an old version — must re-sign — OR has never signed.
  const needsUpgrade = !!status?.signed;
  return (
    <div
      className="glass"
      style={{
        padding: 20,
        marginTop: 24,
        borderLeft: '4px solid var(--red)',
        background: 'rgba(240, 96, 96, 0.04)',
      }}
    >
      <h3 style={{ fontSize: 15, marginBottom: 6 }}>🔐 Vault NDA — {needsUpgrade ? 'Action Required' : 'Not Signed'}</h3>
      <p style={{ color: 'var(--text-dim)', fontSize: 13, marginBottom: 12, lineHeight: 1.6 }}>
        {needsUpgrade ? (
          <>The Vault NDA text has been updated. Sign the current version to restore access to Vault threads.</>
        ) : (
          <>
            Vault threads — the most confidential content in Signal House — are hidden from you.
            Sign the Vault NDA to unlock them.
          </>
        )}
      </p>
      <button className="btn btn-primary btn-sm" onClick={() => navigate('/app/vault-nda')}>
        {needsUpgrade ? 'Review and re-sign' : 'Read and sign the Vault NDA'}
      </button>
    </div>
  );
}
