import { useState, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { api } from '../api/client';
import type { User } from '../types';

export default function MembersPage() {
  const navigate = useNavigate();
  const [users, setUsers] = useState<User[]>([]);
  const [search, setSearch] = useState('');

  useEffect(() => {
    api.getUsers().then(u => setUsers(u as User[]));
  }, []);

  const filtered = users.filter(u =>
    u.display_name.toLowerCase().includes(search.toLowerCase()) ||
    (u.title || '').toLowerCase().includes(search.toLowerCase()) ||
    (u.company || '').toLowerCase().includes(search.toLowerCase())
  );

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">👥 Members</div>
        <div style={{ flex: 1, maxWidth: 300, marginLeft: 24 }}>
          <input placeholder="Search by name, role, company..." value={search}
            onChange={e => setSearch(e.target.value)} style={{ fontSize: 13 }} />
        </div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 700 }}>
          <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 16 }}>
            {users.length} members
          </p>
          <div className="glass" style={{ overflow: 'hidden' }}>
            {filtered.map(u => (
              <div key={u.id} className="member-card" onClick={() => navigate(`/app/profile/${u.id}`)}>
                {u.avatar_url ? (
                  <img src={u.avatar_url} alt="" className="member-avatar" />
                ) : (
                  <div className="member-avatar" style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', fontSize: 16, color: 'var(--text-dim)' }}>
                    {u.display_name.charAt(0)}
                  </div>
                )}
                <div className="member-info">
                  <div className="member-name">{u.display_name}</div>
                  <div className="member-role">{[u.title, u.company].filter(Boolean).join(' · ')}</div>
                </div>
                {u.city && <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>{u.city}</span>}
              </div>
            ))}
          </div>
        </div>
      </div>
    </>
  );
}
