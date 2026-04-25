import { useState } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { motion, AnimatePresence } from 'framer-motion';
import { ClipboardList, Sparkles, Bug, Factory, CheckCircle2 } from 'lucide-react';
import { api } from '../api/client';
import { useAuth } from '../context/auth';
import { ThreadCard } from '../components/ThreadCard';
import type { Thread } from '../types';

type TabType = 'all' | 'features' | 'bugs' | 'building' | 'shipped';

export default function FeedbackPage() {
  const { user } = useAuth();
  const queryClient = useQueryClient();
  const isAdmin = user?.role === 'steward';

  const { data: threads = [] } = useQuery({
    queryKey: ['feedback_threads'],
    queryFn: async () => {
      const ts = await api.getThreads('house-meta');
      return (ts as Thread[]).sort((a, b) => b.reply_count - a.reply_count);
    }
  });

  const [tab, setTab] = useState<TabType>('all');
  const [showCreate, setShowCreate] = useState(false);
  const [createType, setCreateType] = useState<'feature' | 'bug'>('feature');
  const [newTitle, setNewTitle] = useState('');
  const [newContent, setNewContent] = useState('');

  const createMutation = useMutation({
    mutationFn: async ({ title, content }: { title: string, content: string }) => {
      return api.createThread('house-meta', { title, content });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['feedback_threads'] });
      setShowCreate(false);
      setNewTitle('');
      setNewContent('');
    }
  });

  const handleCreate = () => {
    if (!newTitle.trim() || !newContent.trim()) return;
    const prefix = createType === 'bug' ? 'BUG: ' : 'FEATURE: ';
    const title = newTitle.startsWith(prefix) ? newTitle : prefix + newTitle;
    createMutation.mutate({ title, content: newContent });
  };

  const exportMutation = useMutation({
    mutationFn: (id: string) => api.exportThread(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['feedback_threads'] })
  });

  const completeMutation = useMutation({
    mutationFn: (id: string) => api.completeThread(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['feedback_threads'] })
  });

  const filteredThreads = threads.filter(t => {
    const title = t.title.toUpperCase();
    switch (tab) {
      case 'features': return title.startsWith('FEATURE');
      case 'bugs': return title.startsWith('BUG');
      case 'building': return t.status === 'building';
      case 'shipped': return t.status === 'completed';
      default: return true;
    }
  });

  const counts = {
    all: threads.length,
    features: threads.filter(t => t.title.toUpperCase().startsWith('FEATURE')).length,
    bugs: threads.filter(t => t.title.toUpperCase().startsWith('BUG')).length,
    building: threads.filter(t => t.status === 'building').length,
    shipped: threads.filter(t => t.status === 'completed').length,
  };

  const tabs: { key: TabType; label: string; Icon: React.ElementType }[] = [
    { key: 'all', label: 'All', Icon: ClipboardList },
    { key: 'features', label: 'Features', Icon: Sparkles },
    { key: 'bugs', label: 'Bugs', Icon: Bug },
    { key: 'building', label: 'Building', Icon: Factory },
    { key: 'shipped', label: 'Shipped', Icon: CheckCircle2 },
  ];

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">🚀 Product Backlog</div>
        <div style={{ display: 'flex', gap: 8 }}>
          <button className="btn btn-primary btn-sm" onClick={() => { setCreateType('feature'); setShowCreate(true); }}>
            <Sparkles size={14} style={{ marginRight: 6 }} /> Propose Feature
          </button>
          <button className="btn btn-ghost btn-sm" onClick={() => { setCreateType('bug'); setShowCreate(true); }}>
            <Bug size={14} style={{ marginRight: 6 }} /> Report Bug
          </button>
        </div>
      </div>

      <div className="page-content fade-in">
        <div style={{ maxWidth: 860 }}>
          {/* Hero explainer */}
          <div className="glass" style={{ padding: 24, marginBottom: 24, borderLeft: '4px solid var(--accent)' }}>
            <h3 style={{ fontSize: 17, marginBottom: 6, color: 'var(--accent)' }}>
              Signal House is Community-Owned
            </h3>
            <p style={{ color: 'var(--text-dim)', fontSize: 14, lineHeight: 1.7, marginBottom: 16 }}>
              Every feature below was proposed by a member. The community discusses and upvotes, 
              then admins export approved ideas to autonomous agents who build them. 
              You can watch features move from <strong>Open → Agent Building → Shipped</strong> in real time.
            </p>
            <div style={{ display: 'flex', gap: 12, alignItems: 'center' }}>
              <a href="https://github.com/jeppsontaylor/signalhouse" target="_blank" rel="noopener noreferrer" className="btn btn-primary btn-sm">
                View GitHub Repo
              </a>
              <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                {threads.length} total proposals • {counts.building} being built • {counts.shipped} shipped
              </span>
            </div>
          </div>

          {/* Tab bar */}
          <div style={{ display: 'flex', gap: 4, marginBottom: 24, overflowX: 'auto', paddingBottom: 4 }}>
            {tabs.map(t => (
              <button
                key={t.key}
                onClick={() => setTab(t.key)}
                style={{
                  display: 'flex', alignItems: 'center', gap: 6,
                  padding: '8px 16px', borderRadius: 8, border: 'none', cursor: 'pointer',
                  fontSize: 13, fontWeight: tab === t.key ? 600 : 400,
                  background: tab === t.key ? 'var(--accent)' : 'rgba(255,255,255,0.05)',
                  color: tab === t.key ? '#000' : 'var(--text-dim)',
                  transition: 'all 0.2s', whiteSpace: 'nowrap',
                }}
              >
                <t.Icon size={14} /> {t.label} <span style={{ opacity: 0.6 }}>({counts[t.key]})</span>
              </button>
            ))}
          </div>

          {/* Create form */}
          <AnimatePresence>
            {showCreate && (
              <motion.div
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: 'auto' }}
                exit={{ opacity: 0, height: 0 }}
                className="glass" style={{ padding: 24, marginBottom: 24, overflow: 'hidden' }}
              >
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 16 }}>
                  <h3 style={{ fontSize: 16, display: 'flex', alignItems: 'center', gap: 6 }}>
                    {createType === 'bug' ? <Bug size={16} /> : <Sparkles size={16} />} 
                    {createType === 'bug' ? 'Report a Bug' : 'Propose a Feature'}
                  </h3>
                  <button className="btn-icon" onClick={() => setShowCreate(false)}>×</button>
                </div>
                <div className="form-group">
                  <label>Title</label>
                  <input
                    placeholder={createType === 'bug' ? 'Describe the bug briefly...' : 'Feature title...'}
                    value={newTitle}
                    onChange={e => setNewTitle(e.target.value)}
                  />
                </div>
                <div className="form-group">
                  <label>Details</label>
                  <textarea
                    placeholder={
                      createType === 'bug'
                        ? 'Steps to reproduce, expected behavior, actual behavior...'
                        : 'Describe the feature, why it matters, and how it aligns with the House...'
                    }
                    value={newContent}
                    onChange={e => setNewContent(e.target.value)}
                    rows={5}
                  />
                </div>
                <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
                  <button className="btn btn-ghost btn-sm" onClick={() => setShowCreate(false)}>Cancel</button>
                  <button className="btn btn-primary btn-sm" onClick={handleCreate} disabled={createMutation.isPending}>
                    {createMutation.isPending ? 'Submitting...' : 'Submit'}
                  </button>
                </div>
              </motion.div>
            )}
          </AnimatePresence>

          {/* Thread list */}
          <div style={{ display: 'flex', flexDirection: 'column' }}>
            <AnimatePresence mode="popLayout">
              {filteredThreads.map(t => (
                <ThreadCard 
                  key={t.id} 
                  thread={t} 
                  showVoteBlock 
                  isAdmin={isAdmin}
                  onExport={() => exportMutation.mutate(t.id)}
                  onShipped={() => completeMutation.mutate(t.id)}
                />
              ))}
            </AnimatePresence>

            {filteredThreads.length === 0 && (
              <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} className="glass" style={{ textAlign: 'center', padding: '48px 20px', color: 'var(--text-muted)' }}>
                <div style={{ fontSize: 32, marginBottom: 12 }}>📭</div>
                <h3 style={{ marginBottom: 6 }}>No {tab === 'all' ? '' : tab} proposals yet</h3>
                <p style={{ fontSize: 13 }}>Be the first to shape the future of Signal House.</p>
              </motion.div>
            )}
          </div>
        </div>
      </div>
    </>
  );
}
