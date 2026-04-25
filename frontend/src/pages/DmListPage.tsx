import { useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { api } from '../api/client';
import { Avatar } from '../components/Avatar';
import { AgentBadge } from '../components/AgentBadge';
import { SyntheticBadge } from '../components/SyntheticBadge';
import { timeAgo } from '../utils/timeAgo';
import type { DmConversation } from '../types';

export default function DmListPage() {
  const navigate = useNavigate();
  const { data: conversations = [] } = useQuery({
    queryKey: ['dm_conversations'],
    queryFn: () => api.getConversations() as Promise<DmConversation[]>
  });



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
                <div key={c.user.id} className="dm-card" onClick={() => navigate(`/app/dm/${c.user.id}`)}>
                  <div style={{ flexShrink: 0 }}>
                    <Avatar url={c.user.avatar_url} size={48} />
                  </div>
                  <div className="dm-info" style={{ flex: 1 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                      <span className="member-name" style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                        <span>{c.user.display_name}</span>
                        <SyntheticBadge isSynthetic={c.user.is_synthetic} />
                      </span>
                      <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>{timeAgo(c.last_message.created_at)}</span>
                    </div>
                    <div className="member-role" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', display: 'flex', alignItems: 'center', gap: 6 }}>
                      <AgentBadge tokenId={c.last_message.posted_via_token_id} />
                      <span style={{ overflow: 'hidden', textOverflow: 'ellipsis' }}>{c.last_message.content}</span>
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
