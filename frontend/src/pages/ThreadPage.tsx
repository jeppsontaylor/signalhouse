import { useCallback, useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useAuth } from '../context/auth';
import { api } from '../api/client';
import { timeAgo } from '../utils/timeAgo';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import type { PostWithAuthor, ThreadWithAuthor } from '../types';
import { MarkdownComposer } from '../components/MarkdownComposer';
import { AgentBadge } from '../components/AgentBadge';
import { VaultBadge } from '../components/VaultBadge';
import { SyntheticBadge } from '../components/SyntheticBadge';
import { agentBackground } from '../components/agentStyles';

export default function ThreadPage() {
  const { user } = useAuth();
  const { id } = useParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const { data: thread } = useQuery({
    queryKey: ['thread', id],
    queryFn: () => api.getThread(id!),
    enabled: !!id,
  });

  const { data: posts = [] } = useQuery({
    queryKey: ['posts', id],
    queryFn: () => api.getPosts(id!),
    enabled: !!id,
  });

  const [reply, setReply] = useState('');
  const [imageUrl, setImageUrl] = useState('');

  const replyMutation = useMutation({
    mutationFn: (payload: { content: string; image_url?: string }) =>
      api.createPost(id!, payload),
    onSuccess: () => {
      setReply('');
      setImageUrl('');
      queryClient.invalidateQueries({ queryKey: ['posts', id] });
      queryClient.invalidateQueries({ queryKey: ['thread', id] });
    },
  });

  const deletePostMutation = useMutation({
    mutationFn: (postId: string) => api.deletePost(postId),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['posts', id] }),
  });

  const deleteThreadMutation = useMutation({
    mutationFn: () => api.deleteThread(id!),
    onSuccess: () => navigate(-1),
  });

  // Vote mutation with optimistic update — clicking ▲/▼ flips the icon immediately
  // even before the server responds. On failure, react-query rolls the cache back.
  const voteMutation = useMutation({
    mutationFn: ({ postId, vote }: { postId: string; vote: 1 | -1 }) =>
      api.createFeedback(postId, vote),
    onMutate: async ({ postId, vote }) => {
      await queryClient.cancelQueries({ queryKey: ['posts', id] });
      const previous = queryClient.getQueryData<PostWithAuthor[]>(['posts', id]);
      queryClient.setQueryData<PostWithAuthor[]>(['posts', id], (old) =>
        old?.map((p) => {
          if (p.id !== postId) return p;
          // Compute new aggregate the same way the backend does so the UI stays consistent.
          const prev = p.user_vote ?? 0;
          let up = p.upvote_count ?? 0;
          let down = p.downvote_count ?? 0;
          if (prev === vote) return p; // no-op on the server
          if (prev === 1) up = Math.max(0, up - 1);
          if (prev === -1) down = Math.max(0, down - 1);
          if (vote === 1) up += 1;
          if (vote === -1) down += 1;
          return { ...p, user_vote: vote, upvote_count: up, downvote_count: down };
        }),
      );
      return { previous };
    },
    onError: (_err, _vars, ctx) => {
      if (ctx?.previous) queryClient.setQueryData(['posts', id], ctx.previous);
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['posts', id] }),
  });

  const changedMindMutation = useMutation({
    mutationFn: (postId: string) => api.changedMind(postId),
    onMutate: async (postId) => {
      await queryClient.cancelQueries({ queryKey: ['posts', id] });
      const previous = queryClient.getQueryData<PostWithAuthor[]>(['posts', id]);
      queryClient.setQueryData<PostWithAuthor[]>(['posts', id], (old) =>
        old?.map((p) =>
          p.id === postId
            ? { ...p, changed_my_mind_count: (p.changed_my_mind_count ?? 0) + 1 }
            : p,
        ),
      );
      return { previous };
    },
    onError: (_e, _v, ctx) => {
      if (ctx?.previous) queryClient.setQueryData(['posts', id], ctx.previous);
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['posts', id] }),
  });

  const handleReply = useCallback(() => {
    const content = reply.trim();
    if (!id || !content) return;
    replyMutation.mutate({ content, image_url: imageUrl || undefined });
  }, [id, reply, imageUrl, replyMutation]);

  const handleDelete = useCallback(
    (postId: string) => {
      if (!confirm('Are you sure you want to delete this post?')) return;
      deletePostMutation.mutate(postId);
    },
    [deletePostMutation],
  );

  const handleDeleteThread = useCallback(() => {
    if (!confirm('Are you certain you want to delete this entire thread? This cannot be undone.'))
      return;
    deleteThreadMutation.mutate();
  }, [deleteThreadMutation]);

  return (
    <>
      <div className="navbar">
        <div className="navbar-title" style={{ cursor: 'pointer' }} onClick={() => navigate(-1)}>
          ← Back
        </div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 800 }}>
          {thread && <ThreadHeader thread={thread} canDelete={user?.id === thread.author_id} onDelete={handleDeleteThread} />}

          <div className="glass" style={{ padding: 20 }}>
            {posts.map((post) => (
              <PostItem
                key={post.id}
                post={post}
                isAuthor={user?.id === post.author_id}
                onProfile={() => navigate(`/app/profile/${post.author_id}`)}
                onVote={(vote) => voteMutation.mutate({ postId: post.id, vote })}
                onChangedMind={() => changedMindMutation.mutate(post.id)}
                onLift={() => {
                  setReply((prev) => (prev ? `${prev}\n\n> ${post.content}` : `> ${post.content}\n\n`));
                  document.querySelector('textarea')?.focus();
                }}
                onDelete={() => handleDelete(post.id)}
              />
            ))}

            <div className="composer">
              <MarkdownComposer
                value={reply}
                onChange={setReply}
                placeholder="Write a reply..."
                minHeight={100}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && e.metaKey) handleReply();
                }}
              />
              <div style={{ padding: '0 12px' }}>
                <input
                  type="text"
                  placeholder="Attach image URL (optional)..."
                  value={imageUrl}
                  onChange={(e) => setImageUrl(e.target.value)}
                  style={{ background: 'transparent', border: 'none', fontSize: 13, width: '100%', color: 'var(--accent)' }}
                />
              </div>
              <div className="composer-actions">
                <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>⌘+Enter to send</span>
                <button
                  className="btn btn-primary btn-sm"
                  onClick={handleReply}
                  disabled={replyMutation.isPending || !reply.trim()}
                >
                  {replyMutation.isPending ? 'Sending…' : 'Reply'}
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}

function ThreadHeader({
  thread,
  canDelete,
  onDelete,
}: {
  thread: ThreadWithAuthor;
  canDelete: boolean;
  onDelete: () => void;
}) {
  return (
    <div style={{ marginBottom: 20 }}>
      <h2 style={{ fontSize: 22, fontWeight: 600, lineHeight: 1.3, marginBottom: 8, display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
        <VaultBadge isVaultOnly={thread.is_vault_only} size="md" />
        <span>{thread.title}</span>
      </h2>
      <p style={{ color: 'var(--text-dim)', fontSize: 13, display: 'flex', alignItems: 'center', gap: 12 }}>
        <span>
          By {thread.author?.display_name} · {thread.reply_count} replies · {timeAgo(thread.created_at)}
        </span>
        {canDelete && (
          <button
            onClick={onDelete}
            style={{ background: 'none', border: 'none', color: 'var(--text-muted)', cursor: 'pointer', fontSize: 13 }}
          >
            🗑️ Delete Thread
          </button>
        )}
      </p>
    </div>
  );
}

function PostItem({
  post,
  isAuthor,
  onProfile,
  onVote,
  onChangedMind,
  onLift,
  onDelete,
}: {
  post: PostWithAuthor;
  isAuthor: boolean;
  onProfile: () => void;
  onVote: (vote: 1 | -1) => void;
  onChangedMind: () => void;
  onLift: () => void;
  onDelete: () => void;
}) {
  return (
    <div className="post-item" style={{ ...agentBackground(post.posted_via_token_id), paddingLeft: post.posted_via_token_id ? 12 : undefined }}>
      <div className="post-header">
        {post.author?.avatar_url ? (
          <img src={post.author.avatar_url} alt="" className="post-avatar" loading="lazy" />
        ) : (
          <div className="post-avatar" />
        )}
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <span className="post-author" style={{ cursor: 'pointer' }} onClick={onProfile}>
            {post.author?.display_name}
          </span>
          {post.author?.title && (
            <span style={{ color: 'var(--text-muted)', fontSize: 12 }}>{post.author.title}</span>
          )}
          <SyntheticBadge isSynthetic={post.author?.is_synthetic} />
          <AgentBadge tokenId={post.posted_via_token_id} />
        </div>
        <span className="post-time" style={{ marginLeft: 'auto' }}>
          {timeAgo(post.created_at)}
        </span>
      </div>
      <div className="post-body">
        <ReactMarkdown remarkPlugins={[remarkGfm]}>{post.content}</ReactMarkdown>
      </div>
      {post.image_url && <img src={post.image_url} alt="Attached" className="post-image" loading="lazy" />}

      <div style={{ marginTop: 12, display: 'flex', gap: 8 }}>
        <VoteButton
          symbol="▲"
          active={post.user_vote === 1}
          activeColor="var(--accent)"
          activeBg="rgba(74, 155, 255, 0.1)"
          title="Good, high signal"
          onClick={() => onVote(1)}
        />
        <VoteButton
          symbol="▼"
          active={post.user_vote === -1}
          activeColor="var(--red)"
          activeBg="rgba(255, 87, 87, 0.1)"
          title="Bad, low signal"
          onClick={() => onVote(-1)}
        />
        <button
          onClick={onChangedMind}
          style={{
            background: 'none',
            border: '1px solid var(--border)',
            cursor: 'pointer',
            color: 'var(--text-dim)',
            fontSize: 13,
            padding: '4px 8px',
            borderRadius: 4,
            marginLeft: 8,
            display: 'flex',
            alignItems: 'center',
            gap: 4,
          }}
          title="This post changed my mind"
        >
          💡 Changed Mind
          {(post.changed_my_mind_count || 0) > 0 && (
            <span style={{ fontWeight: 600 }}>({post.changed_my_mind_count})</span>
          )}
        </button>
        <button
          onClick={onLift}
          style={{
            background: 'none',
            border: 'none',
            cursor: 'pointer',
            color: 'var(--text-dim)',
            fontSize: 13,
            padding: '4px 8px',
            borderRadius: 4,
            marginLeft: 8,
            display: 'flex',
            alignItems: 'center',
            gap: 4,
          }}
          title="Quote this in your reply"
        >
          ⬆️ Quote
        </button>
        {isAuthor && (
          <button
            onClick={onDelete}
            style={{
              background: 'none',
              border: 'none',
              cursor: 'pointer',
              color: 'var(--text-muted)',
              fontSize: 13,
              padding: '4px 8px',
              marginLeft: 'auto',
            }}
            title="Delete post"
          >
            🗑️ Delete
          </button>
        )}
      </div>
    </div>
  );
}

function VoteButton({
  symbol,
  active,
  activeColor,
  activeBg,
  title,
  onClick,
}: {
  symbol: string;
  active: boolean;
  activeColor: string;
  activeBg: string;
  title: string;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      style={{
        background: 'none',
        border: 'none',
        cursor: 'pointer',
        opacity: active ? 1 : 0.4,
        color: active ? activeColor : 'inherit',
        fontSize: 14,
        padding: '4px 8px',
        borderRadius: 4,
        backgroundColor: active ? activeBg : 'transparent',
      }}
      title={title}
    >
      {symbol}
    </button>
  );
}
