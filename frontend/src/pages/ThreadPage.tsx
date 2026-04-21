import { useState, useEffect } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useAuth } from '../context/AuthContext';
import { api } from '../api/client';
import type { Thread, Post } from '../types';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';

export default function ThreadPage() {
  const { user } = useAuth();
  const { id } = useParams();
  const navigate = useNavigate();
  const [thread, setThread] = useState<Thread | null>(null);
  const [posts, setPosts] = useState<Post[]>([]);
  const [reply, setReply] = useState('');
  const [imageUrl, setImageUrl] = useState('');

  useEffect(() => {
    if (!id) return;
    api.getThread(id).then(t => setThread(t as Thread));
    api.getPosts(id).then(ps => setPosts(ps as Post[]));
  }, [id]);

  const handleReply = async () => {
    if (!id || !reply.trim()) return;
    await api.createPost(id, { content: reply, image_url: imageUrl || undefined });
    setReply('');
    setImageUrl('');
    api.getPosts(id).then(ps => setPosts(ps as Post[]));
  };

  const handleDelete = async (postId: string) => {
    if (!confirm('Are you sure you want to delete this post?')) return;
    await api.deletePost(postId);
    api.getPosts(id!).then(ps => setPosts(ps as Post[]));
  };

  const handleDeleteThread = async () => {
    if (!confirm('Are you certain you want to delete this entire thread? This cannot be undone.')) return;
    await api.deleteThread(id!);
    navigate(-1);
  };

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
        <div className="navbar-title" style={{ cursor: 'pointer' }} onClick={() => navigate(-1)}>
          ← Back
        </div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 800 }}>
          {thread && (
            <div style={{ marginBottom: 20 }}>
              <h2 style={{ fontSize: 22, fontWeight: 600, lineHeight: 1.3, marginBottom: 8 }}>
                {thread.title}
              </h2>
              <p style={{ color: 'var(--text-dim)', fontSize: 13, display: 'flex', alignItems: 'center', gap: 12 }}>
                <span>By {thread.author?.display_name} · {thread.reply_count} replies · {timeAgo(thread.created_at)}</span>
                {user?.id === thread.author_id && (
                  <button 
                    onClick={handleDeleteThread}
                    style={{ background: 'none', border: 'none', color: 'var(--text-muted)', cursor: 'pointer', fontSize: 13 }}
                  >
                    🗑️ Delete Thread
                  </button>
                )}
              </p>
            </div>
          )}

          <div className="glass" style={{ padding: 20 }}>
            {posts.map(post => (
              <div key={post.id} className="post-item">
                <div className="post-header">
                  {post.author?.avatar_url ? (
                    <img src={post.author.avatar_url} alt="" className="post-avatar" />
                  ) : (
                    <div className="post-avatar" />
                  )}
                  <div>
                    <span className="post-author"
                      style={{ cursor: 'pointer' }}
                      onClick={() => navigate(`/app/profile/${post.author_id}`)}>
                      {post.author?.display_name}
                    </span>
                    {post.author?.title && (
                      <span style={{ color: 'var(--text-muted)', fontSize: 12, marginLeft: 8 }}>
                        {post.author.title}
                      </span>
                    )}
                  </div>
                  <span className="post-time" style={{ marginLeft: 'auto' }}>{timeAgo(post.created_at)}</span>
                </div>
                <div className="post-body">
                  <ReactMarkdown remarkPlugins={[remarkGfm]}>{post.content}</ReactMarkdown>
                </div>
                {post.image_url && <img src={post.image_url} alt="Attached" className="post-image" />}
                
                {/* Anonymous Post Feedback */}
                <div style={{ marginTop: 12, display: 'flex', gap: 8 }}>
                  <button 
                    onClick={async () => {
                      await api.createFeedback(post.id, 1);
                      api.getPosts(id!).then(ps => setPosts(ps as Post[]));
                    }}
                    style={{ 
                      background: 'none', border: 'none', cursor: 'pointer', 
                      opacity: post.user_vote === 1 ? 1 : 0.4, 
                      color: post.user_vote === 1 ? 'var(--accent)' : 'inherit',
                      fontSize: 14, padding: '4px 8px', borderRadius: 4,
                      backgroundColor: post.user_vote === 1 ? 'rgba(74, 155, 255, 0.1)' : 'transparent'
                    }}
                    title="Good, high signal"
                  >
                    ▲
                  </button>
                  <button 
                    onClick={async () => {
                      await api.createFeedback(post.id, -1);
                      api.getPosts(id!).then(ps => setPosts(ps as Post[]));
                    }}
                    style={{ 
                      background: 'none', border: 'none', cursor: 'pointer', 
                      opacity: post.user_vote === -1 ? 1 : 0.4, 
                      color: post.user_vote === -1 ? 'var(--red)' : 'inherit',
                      fontSize: 14, padding: '4px 8px', borderRadius: 4,
                      backgroundColor: post.user_vote === -1 ? 'rgba(255, 87, 87, 0.1)' : 'transparent'
                    }}
                    title="Bad, low signal"
                  >
                    ▼
                  </button>
                  <button 
                    onClick={async () => {
                      await api.changedMind(post.id);
                      api.getPosts(id!).then(ps => setPosts(ps as Post[]));
                    }}
                    style={{ 
                      background: 'none', border: '1px solid var(--border)', cursor: 'pointer', 
                      color: 'var(--text-dim)', fontSize: 13, padding: '4px 8px', borderRadius: 4,
                      marginLeft: 8, display: 'flex', alignItems: 'center', gap: 4
                    }}
                    title="This post changed my mind"
                  >
                    💡 Changed Mind {post.changed_my_mind_count > 0 && <span style={{ fontWeight: 600 }}>({post.changed_my_mind_count})</span>}
                  </button>
                  <button 
                    onClick={() => {
                      setReply(post.content);
                      document.querySelector('textarea')?.focus();
                    }}
                    style={{ 
                      background: 'none', border: 'none', cursor: 'pointer', 
                      color: 'var(--text-dim)', fontSize: 13, padding: '4px 8px', borderRadius: 4,
                      marginLeft: 8, display: 'flex', alignItems: 'center', gap: 4
                    }}
                    title="Lift this to composer"
                  >
                    ⬆️ Lift
                  </button>
                  {user?.id === post.author_id && (
                    <button
                      onClick={() => handleDelete(post.id)}
                      style={{
                        background: 'none', border: 'none', cursor: 'pointer',
                        color: 'var(--text-muted)', fontSize: 13, padding: '4px 8px',
                        marginLeft: 'auto'
                      }}
                      title="Delete post"
                    >
                      🗑️ Delete
                    </button>
                  )}
                </div>
              </div>
            ))}

            <div className="composer">
              <textarea
                placeholder="Write a reply... (Markdown supported)"
                value={reply}
                onChange={e => setReply(e.target.value)}
                onKeyDown={e => { if (e.key === 'Enter' && e.metaKey) handleReply(); }}
              />
              <div style={{ padding: '0 12px', marginBottom: 12 }}>
                <input
                  type="text"
                  placeholder="Attach image URL (optional)..."
                  value={imageUrl}
                  onChange={e => setImageUrl(e.target.value)}
                  style={{ background: 'transparent', border: 'none', fontSize: 13, width: '100%', color: 'var(--accent)' }}
                />
              </div>
              <div className="composer-actions">
                <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>⌘+Enter to send</span>
                <button className="btn btn-primary btn-sm" onClick={handleReply}>Reply</button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
