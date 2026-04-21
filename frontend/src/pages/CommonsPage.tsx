import { useState, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { api } from '../api/client';
import type { Thread, Room } from '../types';

export default function CommonsPage() {
  const navigate = useNavigate();
  const [rooms, setRooms] = useState<Room[]>([]);
  const [threads, setThreads] = useState<Thread[]>([]);

  useEffect(() => {
    api.getRooms().then(async (rs) => {
      const roomList = rs as Room[];
      setRooms(roomList);
      const allThreads: Thread[] = [];
      for (const room of roomList.slice(0, 4)) {
        const ts = await api.getThreads(room.slug) as Thread[];
        allThreads.push(...ts.map(t => ({ ...t, room_name: room.name } as Thread & { room_name: string })));
      }
      allThreads.sort((a, b) => new Date(b.last_activity_at || '').getTime() - new Date(a.last_activity_at || '').getTime());
      setThreads(allThreads.slice(0, 10));
    }).catch(() => {});
  }, []);

  const getRoomName = (roomId: string) => rooms.find(r => r.id === roomId)?.name || '';
  const getRoomSlug = (roomId: string) => rooms.find(r => r.id === roomId)?.slug || '';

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
        <div className="navbar-title">🏠 Commons</div>
        <span className="invite-pill">🛡 Invite Only</span>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 800 }}>
          <h2 style={{ fontSize: 20, fontWeight: 600, marginBottom: 4 }}>Welcome back</h2>
          <p style={{ color: 'var(--text-dim)', marginBottom: 24, fontSize: 14 }}>
            The latest activity across all rooms.
          </p>
          <div className="glass" style={{ overflow: 'hidden' }}>
            {threads.length === 0 ? (
              <div className="empty-state"><h3>Loading threads...</h3></div>
            ) : threads.map(t => (
              <div key={t.id} className="thread-card" onClick={() => navigate(`/app/threads/${t.id}`)}>
                <div className="meta">
                  <span style={{ color: 'var(--accent)', cursor: 'pointer' }}
                    onClick={e => { e.stopPropagation(); navigate(`/app/rooms/${getRoomSlug(t.room_id)}`); }}>
                    {getRoomName(t.room_id)}
                  </span>
                  <span>{timeAgo(t.last_activity_at)}</span>
                </div>
                <h4>{t.title}</h4>
                <div className="footer">
                  <span>By {t.author?.display_name}</span>
                  <span>{t.reply_count} replies</span>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </>
  );
}
