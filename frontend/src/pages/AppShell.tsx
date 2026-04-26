import { Routes, Route, NavLink, useNavigate, useLocation } from 'react-router-dom';
import { useAuth } from '../context/auth';
import { useTheme } from '../context/theme';
import { useEffect, useState, lazy, Suspense } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, connectEvents } from '../api/client';

const SPONSORS = [
  { name: 'Andreessen Horowitz', tagline: 'Where the next wave is built.', tier: 'platinum', url: 'https://a16z.com', initials: 'a16z' },
  { name: 'Sequoia Capital', tagline: 'Helping the daring build legendary companies.', tier: 'platinum', url: 'https://sequoiacap.com', initials: 'SEQ' },
  { name: 'Modal', tagline: 'Serverless GPUs in seconds.', tier: 'gold', url: 'https://modal.com', initials: 'MO' },
  { name: 'Fly.io', tagline: 'Run apps close to users, globally.', tier: 'gold', url: 'https://fly.io', initials: 'FLY' },
  { name: 'Neon', tagline: 'Serverless Postgres. Branch your data.', tier: 'silver', url: 'https://neon.tech', initials: 'NEO' },
  { name: 'Cursor', tagline: 'The AI-first code editor.', tier: 'silver', url: 'https://cursor.sh', initials: 'CUR' },
];

// Lazy-loaded route components for code splitting
const CommonsPage = lazy(() => import('./CommonsPage'));
const RoomPage = lazy(() => import('./RoomPage'));
const ThreadPage = lazy(() => import('./ThreadPage'));
const MembersPage = lazy(() => import('./MembersPage'));
const ProfilePage = lazy(() => import('./ProfilePage'));
const SettingsPage = lazy(() => import('./SettingsPage'));
const DmListPage = lazy(() => import('./DmListPage'));
const DmThreadPage = lazy(() => import('./DmThreadPage'));
const InvitesPage = lazy(() => import('./InvitesPage'));
const AdminPage = lazy(() => import('./AdminPage'));
const FeedbackPage = lazy(() => import('./FeedbackPage'));
const SocialScorePage = lazy(() => import('./SocialScorePage'));
const TokensPage = lazy(() => import('./TokensPage'));
const VaultNdaPage = lazy(() => import('./VaultNdaPage'));
import FeedbackWidget from './FeedbackWidget';
import { CommandPalette } from '../components/CommandPalette';

export default function AppShell() {
  const { user, logout } = useAuth();
  const { theme, toggleTheme } = useTheme();
  const navigate = useNavigate();
  const location = useLocation();
  const queryClient = useQueryClient();
  const { data: rooms = [] } = useQuery({
    queryKey: ['rooms'],
    queryFn: () => api.getRooms()
  });
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

  const currentSlug = location.pathname.match(/\/app\/rooms\/([^/]+)/)?.[1];

  useEffect(() => {
    if (!user?.id) return;
    return connectEvents((event) => {
      if (event.kind === 'dm.message') {
        queryClient.invalidateQueries({ queryKey: ['dm_conversations'] });
        queryClient.invalidateQueries({ queryKey: ['messages'] });
      }
      if (event.kind === 'thread.reply') {
        queryClient.invalidateQueries({ queryKey: ['commons'] });
        queryClient.invalidateQueries({ queryKey: ['threads'] });
        queryClient.invalidateQueries({ queryKey: ['posts'] });
        queryClient.invalidateQueries({ queryKey: ['feedback_threads'] });
      }
      if (event.kind === 'moderation.flag' || event.kind === 'sync.required') {
        queryClient.invalidateQueries();
      }
    });
  }, [queryClient, user?.id]);

  return (
    <div className="app-shell">
      {/* Mobile nav overlay */}
      {mobileMenuOpen && <div className="mobile-overlay" onClick={() => setMobileMenuOpen(false)} />}

      {/* Sidebar */}
      <aside className={`sidebar ${mobileMenuOpen ? 'open' : ''}`}>
        <div className="sidebar-brand">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <span className="logo">✦</span>
              <h1>Signal House</h1>
            </div>
            <button className="mobile-only btn-icon" onClick={() => setMobileMenuOpen(false)}>×</button>
          </div>
        </div>

        <div className="sidebar-section">
          <NavLink to="/app" end className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">🏠</span> Commons
          </NavLink>
          <NavLink to="/app/dm" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">💬</span> Messages
          </NavLink>
          <NavLink to="/app/members" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">👥</span> Members
          </NavLink>
          <NavLink to="/app/social-score" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">🏆</span> Reputation
          </NavLink>
          <NavLink to="/app/invites" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">🔗</span> Invites
          </NavLink>
          <NavLink to="/app/tokens" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">🔑</span> API & Agents
          </NavLink>
          <NavLink to="/app/vault-nda" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">🔐</span> Vault NDA
          </NavLink>
          <NavLink to="/app/roadmap" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">🚀</span> Product
          </NavLink>
        </div>

        <div className="sidebar-section">
          <div className="sidebar-section-title">Rooms</div>
          {rooms.map(room => (
            <NavLink key={room.id} to={`/app/rooms/${room.slug}`}
              className={`sidebar-item ${currentSlug === room.slug ? 'active' : ''}`}>
              <span className="icon">{room.icon || '💬'}</span>
              {room.name}
            </NavLink>
          ))}
        </div>

        {user?.role === 'steward' && (
          <div className="sidebar-section">
            <div className="sidebar-section-title">Sentinel</div>
            <NavLink to="/app/admin" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
              <span className="icon">🛡️</span> Hub
            </NavLink>
          </div>
        )}

        <div className="sidebar-bottom">
          <NavLink to="/app/settings" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">⚙️</span> Settings
          </NavLink>
          <div className="sidebar-item" onClick={async () => { await logout(); navigate('/'); }}>
            <span className="icon">🚪</span> Sign Out
          </div>
          <div className="sidebar-item" onClick={toggleTheme} style={{ color: 'var(--text-muted)' }}>
            <span className="icon">{theme === 'dark' ? '☀️' : '🌙'}</span> 
            {theme === 'dark' ? 'Light Mode' : 'Dark Mode'}
          </div>
          <div style={{ padding: '8px 12px', fontSize: 12, color: 'var(--text-muted)', marginTop: 4 }}>
            Signed in as {user?.display_name}
          </div>
        </div>
      </aside>

      <main className="main-content">
        <div className="mobile-topbar mobile-only">
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span className="logo" style={{ color: 'var(--accent)' }}>✦</span>
            <h1 style={{ fontSize: 16, fontWeight: 600 }}>Signal House</h1>
          </div>
          <button className="btn-icon" onClick={() => setMobileMenuOpen(true)}>☰</button>
        </div>
        <div style={{ flex: 1, overflowY: 'auto' }}>
          <Suspense fallback={
            <div className="page-content">
              <div style={{ maxWidth: 800 }}>
                {[1,2,3].map(i => (
                  <div key={i} className="skeleton-card">
                    <div className="skeleton skeleton-text" style={{ width: '40%' }} />
                    <div className="skeleton skeleton-text" style={{ width: '80%' }} />
                    <div className="skeleton skeleton-text" style={{ width: '60%' }} />
                  </div>
                ))}
              </div>
            </div>
          }>
            <Routes>
              <Route index element={<CommonsPage />} />
              <Route path="rooms/:slug" element={<RoomPage />} />
              <Route path="threads/:id" element={<ThreadPage />} />
              <Route path="members" element={<MembersPage />} />
              <Route path="profile/:id" element={<ProfilePage />} />
              <Route path="settings" element={<SettingsPage />} />
              <Route path="dm" element={<DmListPage />} />
              <Route path="dm/:userId" element={<DmThreadPage />} />
              <Route path="invites" element={<InvitesPage />} />
              <Route path="admin" element={<AdminPage />} />
              <Route path="roadmap" element={<FeedbackPage />} />
              <Route path="social-score" element={<SocialScorePage />} />
              <Route path="tokens" element={<TokensPage />} />
              <Route path="vault-nda" element={<VaultNdaPage />} />
            </Routes>
          </Suspense>
        </div>
      </main>

      <aside className="sponsors-pane desktop-only">
        <div className="sponsors-header">Community Partners</div>
        {SPONSORS.map(s => (
          <a key={s.name} href={s.url} target="_blank" rel="noopener noreferrer" className={`sponsor-card sponsor-tier-${s.tier}`}>
            <div className="sponsor-initials">{s.initials}</div>
            <div className="sponsor-info">
              <div className="sponsor-name">{s.name}</div>
              <div className="sponsor-tagline">{s.tagline}</div>
            </div>
          </a>
        ))}
        <div className="sponsor-cta">
          <a href="mailto:partners@signalhouse.io">Become a partner →</a>
        </div>
      </aside>

      <FeedbackWidget />
      <CommandPalette />
    </div>
  );
}
