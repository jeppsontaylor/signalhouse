import { useState, useEffect, useRef } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import { useAuth } from '../context/auth';
import { AgentBadge } from '../components/AgentBadge';

export default function DmThreadPage() {
  const { userId } = useParams();
  const { user: me } = useAuth();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [text, setText] = useState('');
  const endRef = useRef<HTMLDivElement>(null);

  const { data: recipient } = useQuery({
    queryKey: ['user', userId],
    queryFn: () => api.getUser(userId!),
    enabled: !!userId
  });

  const { data: messages = [], error } = useQuery({
    queryKey: ['messages', userId],
    queryFn: () => api.getMessages(userId!),
    enabled: !!userId,
    retry: false
  });

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  const sendMutation = useMutation({
    mutationFn: (content: string) => api.sendMessage(userId!, content),
    onSuccess: () => {
      setText('');
      queryClient.invalidateQueries({ queryKey: ['messages', userId] });
    }
  });

  const handleSend = () => {
    if (!userId || !text.trim()) return;
    sendMutation.mutate(text);
  };

  return (
    <>
      <div className="navbar">
        <div className="navbar-title" style={{ cursor: 'pointer' }} onClick={() => navigate('/app/dm')}>
          ← {recipient?.display_name || 'Messages'}
        </div>
      </div>
      <div className="page-content" style={{ display: 'flex', flexDirection: 'column' }}>
        <div style={{ flex: 1, maxWidth: 600, width: '100%', overflow: 'auto' }}>
          {error ? (
            <div className="glass" style={{ padding: 24, textAlign: 'center' }}>
              <p style={{ color: 'var(--red)' }}>You don't have permission to message this person.</p>
            </div>
          ) : (
            <div style={{ padding: '16px 0' }}>
              {messages.map(m => (
                <div key={m.id} style={{ display: 'flex', flexDirection: 'column', alignItems: m.sender_id === me?.id ? 'flex-end' : 'flex-start' }}>
                  <div
                    className={`dm-bubble ${m.sender_id === me?.id ? 'dm-sent' : 'dm-received'}`}
                    style={m.posted_via_token_id ? { borderLeft: '2px solid rgba(245, 158, 11, 0.5)' } : undefined}
                  >
                    {m.content}
                  </div>
                  {m.posted_via_token_id && (
                    <div style={{ marginBottom: 8, marginTop: -4 }}>
                      <AgentBadge tokenId={m.posted_via_token_id} />
                    </div>
                  )}
                </div>
              ))}
              <div ref={endRef} />
            </div>
          )}
        </div>

        {!error && (
          <div style={{ maxWidth: 600, width: '100%', paddingTop: 12, borderTop: '1px solid var(--border)' }}>
            <div style={{ display: 'flex', gap: 8 }}>
              <input
                placeholder={`Message ${recipient?.display_name || ''}...`}
                value={text}
                onChange={e => setText(e.target.value)}
                onKeyDown={e => e.key === 'Enter' && handleSend()}
                style={{ flex: 1 }}
              />
              <button className="btn btn-primary btn-sm" onClick={handleSend}>Send</button>
            </div>
          </div>
        )}
      </div>
    </>
  );
}
