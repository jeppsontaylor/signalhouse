import { useNavigate } from 'react-router-dom';
import { motion } from 'framer-motion';
import { MessageSquare, ChevronUp, CheckCircle2, Factory } from 'lucide-react';
import type { Thread } from '../types';
import { Avatar } from './Avatar';
import { AgentBadge } from './AgentBadge';
import { VaultBadge } from './VaultBadge';
import { SyntheticBadge } from './SyntheticBadge';
import { timeAgo } from '../utils/timeAgo';

interface ThreadCardProps {
  thread: Thread & { 
    room_name?: string; 
    room_slug?: string;
    author?: { display_name: string; avatar_url?: string | null };
  };
  showVoteBlock?: boolean;
  isAdmin?: boolean;
  onExport?: () => void;
  onShipped?: () => void;
}

export function ThreadCard({ thread, showVoteBlock, isAdmin, onExport, onShipped }: ThreadCardProps) {
  const navigate = useNavigate();



  const getStatusInfo = (t: Thread) => {
    if (t.status === 'completed') return { label: 'Shipped', color: '#10b981', bg: 'rgba(16, 185, 129, 0.12)', Icon: CheckCircle2 };
    if (t.status === 'building') return { label: 'Agent Building', color: '#3b82f6', bg: 'rgba(59, 130, 246, 0.12)', Icon: Factory };
    if (t.reply_count > 10) return { label: 'Hot', color: '#f59e0b', bg: 'rgba(245, 158, 11, 0.12)', Icon: MessageSquare };
    return { label: 'Open', color: 'var(--text-muted)', bg: 'rgba(255,255,255,0.04)', Icon: MessageSquare };
  };

  const getTypeTag = (title: string) => {
    const t = title.toUpperCase();
    if (t.startsWith('BUG')) return { label: 'Bug', color: '#ef4444' };
    if (t.startsWith('FEATURE')) return { label: 'Feature', color: '#8b5cf6' };
    return { label: 'Discussion', color: 'var(--accent)' };
  };

  const cleanTitle = (title: string) =>
    title.replace(/^(FEATURE REQUEST:|FEATURE:|BUG:|BUG REPORT:)\s*/i, '');

  const status = getStatusInfo(thread);
  const type = showVoteBlock ? getTypeTag(thread.title) : null;

  return (
    <motion.div
      layout
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.95 }}
      whileHover={{ scale: 1.01, borderColor: 'var(--accent)' }}
      whileTap={{ scale: 0.99 }}
      className="glass"
      style={{
        padding: '18px 20px',
        cursor: 'pointer',
        borderLeft: showVoteBlock ? `3px solid ${status.color}` : '1px solid var(--border)',
        marginBottom: 12
      }}
      onClick={() => navigate(`/app/threads/${thread.id}`)}
    >
      <div style={{ display: 'flex', gap: 14, alignItems: 'flex-start' }}>
        {/* Optional Backlog Vote Block */}
        {showVoteBlock && (
          <div style={{
            display: 'flex', flexDirection: 'column', alignItems: 'center',
            minWidth: 44, padding: '6px', background: 'rgba(0,0,0,0.2)', borderRadius: 8,
          }}>
            <ChevronUp size={16} color="var(--accent)" />
            <span style={{ fontSize: 15, fontWeight: 700 }}>{thread.reply_count + 1}</span>
          </div>
        )}

        <div style={{ flex: 1, minWidth: 0 }}>
          {/* Top Meta */}
          {thread.room_name && !showVoteBlock && (
            <div className="meta" style={{ marginBottom: 8 }}>
              <span 
                style={{ color: 'var(--accent)' }}
                onClick={e => { e.stopPropagation(); navigate(`/app/rooms/${thread.room_slug}`); }}
              >
                {thread.room_name}
              </span>
              <span>{timeAgo(thread.last_activity_at)}</span>
            </div>
          )}

          {showVoteBlock && type && (
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap', marginBottom: 6 }}>
              <span style={{ fontSize: 11, fontWeight: 600, padding: '2px 8px', borderRadius: 4, background: `${type.color}22`, color: type.color }}>
                {type.label}
              </span>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4, fontSize: 11, fontWeight: 500, padding: '2px 8px', borderRadius: 4, background: status.bg, color: status.color }}>
                <status.Icon size={12} /> {status.label}
              </span>
            </div>
          )}

          <h3 style={{ fontSize: 15, fontWeight: 500, marginBottom: 6, lineHeight: 1.4 }}>
            {cleanTitle(thread.title)}
          </h3>

          <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12, color: 'var(--text-muted)', flexWrap: 'wrap' }}>
            <Avatar url={thread.author?.avatar_url} size={16} />
            <span style={{ color: 'var(--text-dim)', fontWeight: 500 }}>
              {thread.author?.display_name || 'Anonymous'}
            </span>
            <SyntheticBadge isSynthetic={thread.author?.is_synthetic} />
            <AgentBadge tokenId={thread.posted_via_token_id} />
            <VaultBadge isVaultOnly={thread.is_vault_only} />
            <span>•</span>
            <span>{timeAgo(thread.last_activity_at)}</span>
            {!showVoteBlock && (
              <>
                <span>•</span>
                <span style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
                  <MessageSquare size={12} /> {thread.reply_count}
                </span>
              </>
            )}
          </div>
        </div>

        {/* Admin Backlog Actions */}
        {isAdmin && showVoteBlock && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0 }}>
            {(!thread.status || thread.status === 'open') && (
              <button className="btn btn-primary btn-sm" style={{ fontSize: 11, padding: '4px 10px' }} onClick={(e) => {
                e.stopPropagation();
                if (onExport) onExport();
              }}>
                Export to Agent
              </button>
            )}
            {thread.status === 'building' && (
              <button className="btn btn-ghost btn-sm" style={{ fontSize: 11, padding: '4px 10px' }} onClick={(e) => {
                e.stopPropagation();
                if (onShipped) onShipped();
              }}>
                <CheckCircle2 size={12} /> Mark Shipped
              </button>
            )}
          </div>
        )}
      </div>
    </motion.div>
  );
}
