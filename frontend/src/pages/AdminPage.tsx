import { useState, useEffect } from 'react';
import { api } from '../api/client';
import { useAuth } from '../context/AuthContext';
import type { PublicUser } from '../types';

export default function AdminPage() {
  const { user } = useAuth();
  const [users, setUsers] = useState<PublicUser[]>([]);

  useEffect(() => {
    // Only fetch if they might be admin (hardcoded jepson001 check matching backend for now)
    if (user?.linkedin_id === 'jepson001') {
      api.adminListUsers().then(setUsers);
    }
  }, [user]);

  const handleSuspend = async (id: string) => {
    await api.adminSuspendUser(id);
    api.adminListUsers().then(setUsers);
  };

  const handleRestore = async (id: string) => {
    await api.adminRestoreUser(id);
    api.adminListUsers().then(setUsers);
  };

  if (user?.linkedin_id !== 'jepson001') {
    return <div className="page-content"><p>Access Denied. Sentinel privileges required.</p></div>;
  }

  return (
    <div className="page-content fade-in" style={{ padding: '0 20px' }}>
      <h2 style={{ fontSize: 24, fontWeight: 600, marginBottom: 20 }}>Sentinel Hub (Admin)</h2>
      <p style={{ color: 'var(--text-dim)', marginBottom: 20 }}>
        Manage platform integrity, review flagged accounts, and enforce House policies.
      </p>

      <div style={{ background: 'var(--bg-mid)', borderRadius: 12, border: '1px solid var(--border)' }}>
        {users.map(u => (
          <div key={u.id} style={{
            display: 'flex', alignItems: 'center', justifyContent: 'space-between',
            padding: 16, borderBottom: '1px solid var(--border)'
          }}>
            <div>
              <div style={{ fontWeight: 500 }}>{u.display_name} <span style={{ color: 'var(--text-dim)', fontSize: 13, marginLeft: 8 }}>({u.linkedin_id})</span></div>
              <div style={{ color: 'var(--text-dim)', fontSize: 13, marginTop: 4 }}>
                Status: <strong style={{ color: u.status === 'suspended' ? 'var(--error)' : 'var(--success)' }}>{u.status}</strong> · Reputation: <strong>{u.reputation_score}</strong>
              </div>
            </div>
            <div>
              {u.status === 'active' ? (
                <button 
                  onClick={() => handleSuspend(u.id)}
                  style={{ background: 'var(--bg-hover)', color: 'var(--error)', border: '1px solid var(--border)', padding: '6px 12px', borderRadius: 6, cursor: 'pointer' }}
                >
                  Suspend
                </button>
              ) : (
                <button 
                  onClick={() => handleRestore(u.id)}
                  style={{ background: 'var(--bg-hover)', color: 'var(--success)', border: '1px solid var(--border)', padding: '6px 12px', borderRadius: 6, cursor: 'pointer' }}
                >
                  Restore
                </button>
              )}
            </div>
          </div>
        ))}
        {users.length === 0 && (
          <div style={{ padding: 20, textAlign: 'center', color: 'var(--text-dim)' }}>
            No users found or loading...
          </div>
        )}
      </div>
    </div>
  );
}
