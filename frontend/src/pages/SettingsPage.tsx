import { useState } from 'react';
import { useAuth } from '../context/AuthContext';
import { api } from '../api/client';

export default function SettingsPage() {
  const { user, refreshUser } = useAuth();
  const [form, setForm] = useState({
    display_name: user?.display_name || '',
    anonymous_name: (user as any)?.anonymous_name || '',
    is_anonymous: (user as any)?.is_anonymous || false,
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
        </div>
      </div>
    </>
  );
}
