import { useDeferredValue, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { api, type MemberSort } from '../api/client';
import { Avatar } from '../components/Avatar';
import { SyntheticBadge } from '../components/SyntheticBadge';

const SORT_OPTIONS: { value: MemberSort; label: string }[] = [
  { value: 'newest', label: 'Newest' },
  { value: 'reputation', label: 'Reputation' },
  { value: 'name', label: 'A-Z' },
];

export default function MembersPage() {
  const navigate = useNavigate();
  const [search, setSearch] = useState('');
  const [sort, setSort] = useState<MemberSort>('newest');
  // Defer the search value so typing stays smooth even as the filtered list re-renders.
  const deferredSearch = useDeferredValue(search);

  // Server-side sort: include in the queryKey so changing it triggers a fresh fetch.
  const { data: users = [], isLoading, isFetching } = useQuery({
    queryKey: ['users', sort],
    queryFn: () => api.getUsers({ limit: 200, sort }),
    staleTime: 60_000,
  });

  // Client-side filter on top of the server-sorted list.
  const filtered = useMemo(() => {
    const q = deferredSearch.trim().toLowerCase();
    if (!q) return users;
    return users.filter(
      (u) =>
        u.display_name.toLowerCase().includes(q) ||
        (u.title || '').toLowerCase().includes(q) ||
        (u.company || '').toLowerCase().includes(q),
    );
  }, [users, deferredSearch]);

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">👥 Members</div>
        <div style={{ flex: 1, maxWidth: 480, marginLeft: 24, display: 'flex', gap: 8 }}>
          <input
            placeholder="Search by name, role, company..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            style={{ fontSize: 13, flex: 1 }}
          />
          <select
            value={sort}
            onChange={(e) => setSort(e.target.value as MemberSort)}
            style={{ fontSize: 13, width: 130 }}
            aria-label="Sort members by"
          >
            {SORT_OPTIONS.map((o) => (
              <option key={o.value} value={o.value}>
                Sort: {o.label}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 700 }}>
          <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 16 }}>
            {isLoading ? 'Loading…' : `${users.length} members`}
            {isFetching && !isLoading && (
              <span style={{ marginLeft: 8, fontSize: 12, color: 'var(--text-muted)' }}>
                refreshing…
              </span>
            )}
          </p>
          <div className="glass" style={{ overflow: 'hidden' }}>
            {filtered.map((u) => (
              <div
                key={u.id}
                className="member-card"
                onClick={() => navigate(`/app/profile/${u.id}`)}
              >
                <div style={{ flexShrink: 0 }}>
                  <Avatar url={u.avatar_url} size={48} />
                </div>
                <div className="member-info">
                  <div className="member-name" style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <span>{u.display_name}</span>
                    <SyntheticBadge isSynthetic={u.is_synthetic} />
                  </div>
                  <div className="member-role">
                    {[u.title, u.company].filter(Boolean).join(' · ')}
                  </div>
                </div>
                {sort === 'reputation' && u.reputation_score !== undefined && (
                  <span
                    style={{ fontSize: 12, fontWeight: 600, color: 'var(--accent)' }}
                    title="Reputation score"
                  >
                    {u.reputation_score}
                  </span>
                )}
                {sort !== 'reputation' && u.city && (
                  <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>{u.city}</span>
                )}
              </div>
            ))}
            {!isLoading && filtered.length === 0 && (
              <div className="empty-state">
                <h3>No members match "{deferredSearch}"</h3>
              </div>
            )}
          </div>
        </div>
      </div>
    </>
  );
}
