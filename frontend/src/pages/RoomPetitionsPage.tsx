import { useState } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import { useAuth } from '../context/auth';
import type { RoomPetition } from '../types';

export default function RoomPetitionsPage() {
  const { user } = useAuth();
  const queryClient = useQueryClient();
  const isSteward = user?.role === 'steward';

  const [showForm, setShowForm] = useState(false);
  const [form, setForm] = useState({ name: '', slug: '', description: '', icon: '💬' });
  const [formError, setFormError] = useState('');

  const { data: petitions = [], isLoading } = useQuery({
    queryKey: ['room_petitions'],
    queryFn: () => api.getRoomPetitions(),
  });

  const voteMutation = useMutation({
    mutationFn: (id: string) => api.voteRoomPetition(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['room_petitions'] }),
  });

  const createMutation = useMutation({
    mutationFn: (data: typeof form) => api.createRoomPetition(data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['room_petitions'] });
      setShowForm(false);
      setForm({ name: '', slug: '', description: '', icon: '💬' });
      setFormError('');
    },
    onError: () => setFormError('Could not create petition. You may have reached the daily limit (2 per day).'),
  });

  const approveMutation = useMutation({
    mutationFn: (id: string) => api.adminApproveRoomPetition(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['room_petitions'] });
      queryClient.invalidateQueries({ queryKey: ['rooms'] });
    },
  });

  const rejectMutation = useMutation({
    mutationFn: (id: string) => api.adminRejectRoomPetition(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['room_petitions'] }),
  });

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    setFormError('');
    if (!form.name.trim() || !form.slug.trim() || !form.description.trim()) {
      setFormError('All fields are required.');
      return;
    }
    createMutation.mutate(form);
  };

  const autoSlug = (name: string) =>
    name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">✚ Propose a Room</div>
        <button
          className="btn btn-primary btn-sm"
          onClick={() => setShowForm(s => !s)}
        >
          {showForm ? 'Cancel' : '+ New Petition'}
        </button>
      </div>

      <div className="page-content fade-in">
        <div style={{ maxWidth: 640 }}>
          <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 24, lineHeight: 1.6 }}>
            Propose a new room for the community. Petitions with sufficient support are reviewed
            by stewards. Each petition needs a clear purpose — vague rooms don't survive the filter.
          </p>

          {showForm && (
            <div className="glass" style={{ padding: 20, marginBottom: 24, border: '1px solid var(--accent)' }}>
              <h4 style={{ fontSize: 14, marginBottom: 16, color: 'var(--accent)' }}>New Room Petition</h4>
              <form onSubmit={handleSubmit}>
                <div style={{ display: 'flex', gap: 12, marginBottom: 12 }}>
                  <div style={{ flex: 1 }}>
                    <label className="field-label">Room Name</label>
                    <input
                      className="input"
                      placeholder="e.g. Hardware & Silicon"
                      value={form.name}
                      onChange={e => {
                        const name = e.target.value;
                        setForm(f => ({ ...f, name, slug: autoSlug(name) }));
                      }}
                    />
                  </div>
                  <div style={{ width: 64 }}>
                    <label className="field-label">Icon</label>
                    <input
                      className="input"
                      placeholder="💬"
                      value={form.icon}
                      maxLength={4}
                      onChange={e => setForm(f => ({ ...f, icon: e.target.value }))}
                    />
                  </div>
                </div>
                <div style={{ marginBottom: 12 }}>
                  <label className="field-label">Slug</label>
                  <input
                    className="input"
                    placeholder="hardware-silicon"
                    value={form.slug}
                    onChange={e => setForm(f => ({ ...f, slug: e.target.value }))}
                  />
                </div>
                <div style={{ marginBottom: 16 }}>
                  <label className="field-label">Why does this room need to exist?</label>
                  <textarea
                    className="input"
                    rows={3}
                    placeholder="What is the distinct discourse this room enables? Who is it for?"
                    value={form.description}
                    onChange={e => setForm(f => ({ ...f, description: e.target.value }))}
                    style={{ resize: 'vertical' }}
                  />
                </div>
                {formError && (
                  <div style={{ color: 'var(--red)', fontSize: 13, marginBottom: 12 }}>{formError}</div>
                )}
                <button className="btn btn-primary btn-sm" type="submit" disabled={createMutation.isPending}>
                  {createMutation.isPending ? 'Submitting…' : 'Submit Petition'}
                </button>
              </form>
            </div>
          )}

          {isLoading ? (
            <div className="empty-state"><p>Loading petitions…</p></div>
          ) : petitions.length === 0 ? (
            <div className="glass empty-state" style={{ padding: '40px 20px' }}>
              <p>No open petitions yet. Be the first to propose a room.</p>
            </div>
          ) : (
            <div className="glass" style={{ overflow: 'hidden' }}>
              <div className="panel-header">
                <h3>Open Petitions <span style={{ color: 'var(--text-muted)', fontWeight: 400 }}>({petitions.length})</span></h3>
              </div>
              {petitions.map((p: RoomPetition) => (
                <div key={p.id} style={{
                  padding: '16px 20px',
                  borderBottom: '1px solid var(--border)',
                  display: 'flex',
                  gap: 16,
                  alignItems: 'flex-start',
                }}>
                  <div style={{ textAlign: 'center', flexShrink: 0, minWidth: 48 }}>
                    <div style={{ fontSize: 22 }}>{p.icon || '💬'}</div>
                    <button
                      className={`btn btn-sm ${p.has_voted ? 'btn-primary' : 'btn-ghost'}`}
                      style={{ fontSize: 11, marginTop: 4, minWidth: 48 }}
                      onClick={() => voteMutation.mutate(p.id)}
                      disabled={voteMutation.isPending}
                    >
                      ▲ {p.vote_count}
                    </button>
                  </div>
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div style={{ fontWeight: 600, fontSize: 14, marginBottom: 4 }}>{p.name}</div>
                    <div style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 6 }}>
                      /{p.slug}
                    </div>
                    <div style={{ fontSize: 13, color: 'var(--text-dim)', lineHeight: 1.5 }}>{p.description}</div>
                    {isSteward && (
                      <div style={{ display: 'flex', gap: 8, marginTop: 10 }}>
                        <button
                          className="btn btn-sm"
                          style={{ background: 'var(--green)', color: '#000', border: 'none', fontSize: 11 }}
                          onClick={() => approveMutation.mutate(p.id)}
                          disabled={approveMutation.isPending}
                        >
                          ✓ Approve
                        </button>
                        <button
                          className="btn btn-ghost btn-sm"
                          style={{ color: 'var(--text-muted)', fontSize: 11 }}
                          onClick={() => rejectMutation.mutate(p.id)}
                          disabled={rejectMutation.isPending}
                        >
                          Reject
                        </button>
                      </div>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </>
  );
}
