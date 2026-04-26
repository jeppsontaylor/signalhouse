import { Routes, Route, NavLink, useNavigate, useLocation } from 'react-router-dom';
import { useAuth } from '../context/auth';
import { useTheme } from '../context/theme';
import { useEffect, useState, lazy, Suspense, useCallback } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, connectEvents } from '../api/client';
import { useLayout } from '../context/LayoutContext';
import DragHandle from '../components/DragHandle';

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
const RoomPetitionsPage = lazy(() => import('./RoomPetitionsPage'));
import FeedbackWidget from './FeedbackWidget';
import { CommandPalette } from '../components/CommandPalette';

export default function AppShell() {
  const { user, logout } = useAuth();
  const { theme, toggleTheme } = useTheme();
  const navigate = useNavigate();
  const location = useLocation();
  const queryClient = useQueryClient();
  const {
    sidebarWidth, rightPaneWidth,
    sidebarHidden, rightPaneHidden,
    setSidebarWidth, setRightPaneWidth,
    toggleSidebar, toggleRightPane,
  } = useLayout();

  const { data: rooms = [] } = useQuery({
    queryKey: ['rooms'],
    queryFn: () => api.getRooms(),
  });
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

  const currentSlug = location.pathname.match(/\/app\/rooms\/([^/]+)/)?.[1];

  // [ and ] keyboard shortcuts to toggle panels
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement).tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || (e.target as HTMLElement).isContentEditable) return;
      if (e.key === '[') toggleSidebar();
      if (e.key === ']') toggleRightPane();
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [toggleSidebar, toggleRightPane]);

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

  const sidebarStyle = sidebarHidden
    ? { width: 0, overflow: 'hidden', borderRight: 'none', flexShrink: 0 }
    : { width: sidebarWidth, flexShrink: 0, transition: 'width 0.15s ease' };

  const rightPaneStyle = rightPaneHidden
    ? { width: 0, overflow: 'hidden', borderLeft: 'none', flexShrink: 0 }
    : { width: rightPaneWidth, flexShrink: 0, transition: 'width 0.15s ease' };

  // Separate vault and cxo rooms from public for visual grouping
  const publicRooms = rooms.filter(r => r.access_level === 'public');
  const vaultRooms = rooms.filter(r => r.access_level === 'vault');
  const cxoRooms = rooms.filter(r => r.access_level === 'cxo');

  const handleSidebarDelta = useCallback((dx: number) => {
    setSidebarWidth(sidebarWidth + dx);
  }, [sidebarWidth, setSidebarWidth]);

  const handleRightDelta = useCallback((dx: number) => {
    setRightPaneWidth(rightPaneWidth + dx);
  }, [rightPaneWidth, setRightPaneWidth]);

  return (
    <div className="app-shell">
      {/* Mobile nav overlay */}
      {mobileMenuOpen && <div className="mobile-overlay" onClick={() => setMobileMenuOpen(false)} />}

      {/* Sidebar */}
      <aside className={`sidebar ${mobileMenuOpen ? 'open' : ''}`} style={sidebarStyle}>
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
          {publicRooms.map(room => (
            <NavLink key={room.id} to={`/app/rooms/${room.slug}`}
              className={`sidebar-item ${currentSlug === room.slug ? 'active' : ''}`}>
              <span className="icon">{room.icon || '💬'}</span>
              {room.name}
            </NavLink>
          ))}
          {vaultRooms.length > 0 && (
            <>
              <div className="sidebar-section-title" style={{ marginTop: 8 }}>Vault</div>
              {vaultRooms.map(room => (
                <NavLink key={room.id} to={`/app/rooms/${room.slug}`}
                  className={`sidebar-item ${currentSlug === room.slug ? 'active' : ''}`}>
                  <span className="icon">{room.icon || '🔐'}</span>
                  {room.name}
                </NavLink>
              ))}
            </>
          )}
          {cxoRooms.length > 0 && (
            <>
              <div className="sidebar-section-title" style={{ marginTop: 8 }}>CxO</div>
              {cxoRooms.map(room => (
                <NavLink key={room.id} to={`/app/rooms/${room.slug}`}
                  className={`sidebar-item ${currentSlug === room.slug ? 'active' : ''}`}>
                  <span className="icon">{room.icon || '👑'}</span>
                  {room.name}
                </NavLink>
              ))}
            </>
          )}
          <NavLink to="/app/petitions" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}
            style={{ marginTop: 8, color: 'var(--text-muted)', fontSize: 12 }}>
            <span className="icon">✚</span> Propose a Room
          </NavLink>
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
          <div className="sidebar-item" data-testid="sidebar-signout-btn" onClick={async () => { await logout(); navigate('/'); }}>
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

      {/* Left drag handle */}
      {!sidebarHidden && (
        <DragHandle
          side="left"
          onDelta={handleSidebarDelta}
          onCollapse={toggleSidebar}
        />
      )}

      {/* Restore sidebar button when hidden */}
      {sidebarHidden && (
        <button className="panel-restore-btn panel-restore-left" onClick={toggleSidebar} title="Show sidebar ([)">
          ›
        </button>
      )}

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
              <Route path="petitions" element={<RoomPetitionsPage />} />
            </Routes>
          </Suspense>
        </div>
      </main>

      {/* Right drag handle */}
      {!rightPaneHidden && (
        <DragHandle
          side="right"
          onDelta={handleRightDelta}
          onCollapse={toggleRightPane}
        />
      )}

      {/* Restore right pane button when hidden */}
      {rightPaneHidden && (
        <button className="panel-restore-btn panel-restore-right" onClick={toggleRightPane} title="Show panel (])">
          ‹
        </button>
      )}

      {/* Right pane — partners placeholder */}
      <aside className="sponsors-pane desktop-only" style={rightPaneStyle}>
        <div className="sponsors-header">Community Partners</div>
        <div className="sponsor-placeholder">
          <p>Signal House is building its partner program for 2025.</p>
          <p>We're looking for tools, infrastructure, and funds that genuinely move the needle for technical founders.</p>
          <a href="mailto:partners@signalhouse.io" className="sponsor-partner-link">
            → Become a founding partner
          </a>
        </div>
        <div style={{ padding: '16px 12px', borderTop: '1px solid var(--border)', marginTop: 'auto' }}>
          <div style={{ fontSize: 11, color: 'var(--text-muted)', lineHeight: 1.6 }}>
            <div style={{ marginBottom: 4, fontWeight: 500, color: 'var(--text-dim)' }}>Panel shortcuts</div>
            <div><kbd>[</kbd> toggle sidebar</div>
            <div><kbd>]</kbd> toggle this panel</div>
          </div>
        </div>
      </aside>

      <FeedbackWidget />
      <CommandPalette />
    </div>
  );
}
