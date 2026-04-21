import { useState, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { api } from '../api/client';
import type { DmConversation } from '../types';

export default function DmListPage() {
  const navigate = useNavigate();
  const [conversations, setConversations] = useState<DmConversation[]>([]);

  useEffect(() => {
    api.getConversations().then(c => setConversations(c as DmConversation[])).catch(() => {});
  }, []);

  const timeAgo = (date?: string) => {
    if (!date) return '';
    const mins = Math.floor((Date.now() - new Date(date).getTime()) / 60000);
    if (mins < 60) return `${mins}m ago`;
    if (mins < 1440) return `${Math.floor(mins / 60)}h ago`;
    return `${Math.floor(mins / 1440)}d ago`;
  };

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">💬 Messages</div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 600 }}>
          {conversations.length === 0 ? (
            <div className="glass empty-state">
              <h3>No conversations yet</h3>
              <p>Visit a member's profile to start a conversation.</p>
            </div>
          ) : (
            <div className="glass" style={{ overflow: 'hidden' }}>
              {conversations.map(c => (
                <div key={c.user.id} className="member-card" onClick={() => navigate(`/app/dm/${c.user.id}`)}>
                  {c.user.avatar_url ? (
                    <img src={c.user.avatar_url} alt="" className="member-avatar" />
                  ) : (
                    <div className="member-avatar" style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', fontSize: 16 }}>
                      {c.user.display_name.charAt(0)}
                    </div>
                  )}
                  <div className="member-info" style={{ flex: 1 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                      <span className="member-name">{c.user.display_name}</span>
                      <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>{timeAgo(c.last_message.created_at)}</span>
                    </div>
                    <div className="member-role" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {c.last_message.content}
                    </div>
                  </div>
                  {c.unread_count > 0 && (
                    <span style={{ background: 'var(--accent)', color: '#fff', borderRadius: 10, padding: '2px 8px', fontSize: 12, fontWeight: 600 }}>
                      {c.unread_count}
                    </span>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </>
  );
}
