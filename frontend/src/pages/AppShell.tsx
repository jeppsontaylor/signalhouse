import { Routes, Route, NavLink, useNavigate, useLocation } from 'react-router-dom';
import { useAuth } from '../context/AuthContext';
import { useTheme } from '../context/ThemeContext';
import { useState, useEffect } from 'react';
import { api } from '../api/client';
import type { Room } from '../types';
import CommonsPage from './CommonsPage';
import RoomPage from './RoomPage';
import ThreadPage from './ThreadPage';
import MembersPage from './MembersPage';
import ProfilePage from './ProfilePage';
import SettingsPage from './SettingsPage';
import DmListPage from './DmListPage';
import DmThreadPage from './DmThreadPage';
import InvitesPage from './InvitesPage';
import AdminPage from './AdminPage';

export default function AppShell() {
  const { user, logout } = useAuth();
  const { theme, toggleTheme } = useTheme();
  const navigate = useNavigate();
  const location = useLocation();
  const [rooms, setRooms] = useState<Room[]>([]);

  useEffect(() => {
    api.getRooms().then(r => setRooms(r as Room[])).catch(() => {});
  }, []);

  const currentSlug = location.pathname.match(/\/app\/rooms\/([^/]+)/)?.[1];

  return (
    <div className="app-shell">
      {/* Sidebar */}
      <aside className="sidebar">
        <div className="sidebar-brand">
          <span className="logo">✦</span>
          <h1>Signal House</h1>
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
          <NavLink to="/app/invites" className={({ isActive }) => `sidebar-item ${isActive ? 'active' : ''}`}>
            <span className="icon">🔗</span> Invites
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

        {user?.linkedin_id === 'jepson001' && (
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
          <div className="sidebar-item" onClick={() => { logout(); navigate('/'); }}>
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

      {/* Main Content */}
      <div className="main-content">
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
        </Routes>
      </div>
    </div>
  );
}
