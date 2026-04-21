import { useState, useEffect } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { api } from '../api/client';
import type { Room, Thread } from '../types';

export default function RoomPage() {
  const { slug } = useParams();
  const navigate = useNavigate();
  const [room, setRoom] = useState<Room | null>(null);
  const [threads, setThreads] = useState<Thread[]>([]);
  const [showCreate, setShowCreate] = useState(false);
  const [newTitle, setNewTitle] = useState('');
  const [newContent, setNewContent] = useState('');
  const [imageUrl, setImageUrl] = useState('');

  useEffect(() => {
    if (!slug) return;
    api.getRoom(slug).then(r => setRoom(r as Room));
    api.getThreads(slug).then(ts => setThreads(ts as Thread[]));
  }, [slug]);

  const timeAgo = (date?: string) => {
    if (!date) return '';
    const mins = Math.floor((Date.now() - new Date(date).getTime()) / 60000);
    if (mins < 60) return `${mins}m ago`;
    if (mins < 1440) return `${Math.floor(mins / 60)}h ago`;
    return `${Math.floor(mins / 1440)}d ago`;
  };

  const handleCreate = async () => {
    if (!slug || !newTitle.trim() || !newContent.trim()) return;
    await api.createThread(slug, { title: newTitle, content: newContent, image_url: imageUrl || undefined });
    setShowCreate(false);
    setNewTitle('');
    setNewContent('');
    setImageUrl('');
    api.getThreads(slug).then(ts => setThreads(ts as Thread[]));
  };

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">
          {room?.icon} {room?.name || 'Loading...'}
        </div>
        <button className="btn btn-primary btn-sm" onClick={() => setShowCreate(true)}>
          + New Thread
        </button>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 800 }}>
          {room?.description && (
            <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 20 }}>{room.description}</p>
          )}

          {showCreate && (
            <div className="glass" style={{ padding: 20, marginBottom: 20 }}>
              <h3 style={{ fontSize: 15, marginBottom: 12 }}>Start a Thread</h3>
              <div className="form-group">
                <input placeholder="Thread title" value={newTitle}
                  onChange={e => setNewTitle(e.target.value)} />
              </div>
              <div className="form-group">
                <textarea placeholder="What's on your mind? (Markdown supported)" value={newContent}
                  onChange={e => setNewContent(e.target.value)} />
              </div>
              <div className="form-group">
                <input placeholder="Attach image URL (optional)..." value={imageUrl}
                  onChange={e => setImageUrl(e.target.value)} />
              </div>
              <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
                <button className="btn btn-ghost btn-sm" onClick={() => setShowCreate(false)}>Cancel</button>
                <button className="btn btn-primary btn-sm" onClick={handleCreate}>Post</button>
              </div>
            </div>
          )}

          <div className="glass" style={{ overflow: 'hidden' }}>
            {threads.length === 0 ? (
              <div className="empty-state">
                <h3>No threads yet</h3>
                <p>Start the conversation.</p>
              </div>
            ) : threads.map(t => (
              <div key={t.id} className="thread-card" onClick={() => navigate(`/app/threads/${t.id}`)}>
                <div className="meta">
                  <span>By {t.author?.display_name}</span>
                  <span>{timeAgo(t.last_activity_at)}</span>
                </div>
                <h4>{t.title}</h4>
                <div className="footer">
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
