import { useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { api } from '../api/client';
import { useAuth } from '../context/auth';
import { Avatar } from '../components/Avatar';
import { SyntheticBadge } from '../components/SyntheticBadge';
import type { User } from '../types';

export default function ProfilePage() {
  const { id } = useParams();
  const { user: me } = useAuth();
  const navigate = useNavigate();
  const [showFlag, setShowFlag] = useState(false);
  const [flagReason, setFlagReason] = useState('');

  const { data: user } = useQuery({
    queryKey: ['profile', id],
    queryFn: () => api.getUser(id!) as Promise<User>,
    enabled: !!id
  });

  const handleFlag = async () => {
    if (!id || !flagReason) return;
    await api.flagUser(id, flagReason);
    setShowFlag(false);
    setFlagReason('');
    alert('Report submitted. A steward will review.');
  };

  if (!user) return <div className="page-content"><p style={{ color: 'var(--text-dim)' }}>Loading...</p></div>;

  return (
    <>
      <div className="navbar">
        <div className="navbar-title" style={{ cursor: 'pointer' }} onClick={() => navigate(-1)}>← Profile</div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 600 }}>
          <div className="glass" style={{ padding: 32 }}>
            <div style={{ display: 'flex', gap: 24, alignItems: 'flex-start' }}>
              <Avatar url={user.avatar_url} size={80} />
              <div style={{ flex: 1 }}>
                <h2 style={{ fontSize: 22, fontWeight: 600, display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                  <span>{user.display_name}</span>
                  <SyntheticBadge isSynthetic={user.is_synthetic} size="md" />
                </h2>
                <p style={{ color: 'var(--text-dim)', fontSize: 14 }}>
                  {[user.title, user.company].filter(Boolean).join(' · ')}
                </p>
                {user.city && <p style={{ color: 'var(--text-muted)', fontSize: 13 }}>{user.city}</p>}
              </div>
            </div>

            {user.bio && (
              <div style={{ marginBottom: 24 }}>
                <h4 style={{ fontSize: 13, color: 'var(--text-muted)', marginBottom: 6 }}>About</h4>
                <p style={{ fontSize: 14, color: 'var(--text-dim)', lineHeight: 1.6 }}>{user.bio}</p>
              </div>
            )}

            <div style={{ display: 'flex', gap: 24, padding: '16px 20px', background: 'var(--bg-sidebar)', borderRadius: 8, border: '1px solid var(--border)' }}>
              <div>
                <div style={{ fontSize: 12, color: 'var(--text-muted)', textTransform: 'uppercase', letterSpacing: '0.5px', marginBottom: 4 }}>Reputation Score</div>
                <div style={{ fontSize: 24, fontWeight: 700, color: 'var(--text)' }}>
                  {user.reputation_score}
                </div>
              </div>
              <div style={{ width: 1, background: 'var(--border)' }} />
              <div>
                <div style={{ fontSize: 12, color: 'var(--text-muted)', textTransform: 'uppercase', letterSpacing: '0.5px', marginBottom: 4 }}>Community Power</div>
                <div style={{ fontSize: 24, fontWeight: 700, color: 'var(--primary)' }}>
                  {(user.reputation_score || 0) + 142} <span style={{ fontSize: 14, fontWeight: 400, color: 'var(--text-dim)' }}>yield</span>
                </div>
              </div>
            </div>

            <div style={{ display: 'flex', gap: 8 }}>
              {me?.id !== user.id && (
                <>
                  <button className="btn btn-primary btn-sm" onClick={() => navigate(`/app/dm/${user.id}`)}>
                    Message
                  </button>
                  <button className="btn btn-ghost btn-sm" onClick={() => setShowFlag(true)}>
                    🚩 Report
                  </button>
                </>
              )}
            </div>
          </div>

          {showFlag && (
            <div className="glass" style={{ padding: 20, marginTop: 16 }}>
              <h4 style={{ fontSize: 14, marginBottom: 12 }}>Report this member</h4>
              <select value={flagReason} onChange={e => setFlagReason(e.target.value)} style={{ marginBottom: 12 }}>
                <option value="">Select a reason...</option>
                <option value="spammy">Spammy / promotional content</option>
                <option value="rude">Rude or disrespectful</option>
                <option value="stealth_vendor">Stealth vendor / selling</option>
                <option value="low_signal">Consistently low-signal</option>
                <option value="leak_risk">Confidentiality risk</option>
                <option value="other">Other</option>
              </select>
              <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
                <button className="btn btn-ghost btn-sm" onClick={() => setShowFlag(false)}>Cancel</button>
                <button className="btn btn-danger btn-sm" onClick={handleFlag}>Submit Report</button>
              </div>
            </div>
          )}
        </div>
      </div>
    </>
  );
}
