import { useState, useEffect, useRef } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { api } from '../api/client';
import { useAuth } from '../context/AuthContext';
import type { DirectMessage, User } from '../types';

export default function DmThreadPage() {
  const { userId } = useParams();
  const { user: me } = useAuth();
  const navigate = useNavigate();
  const [recipient, setRecipient] = useState<User | null>(null);
  const [messages, setMessages] = useState<DirectMessage[]>([]);
  const [text, setText] = useState('');
  const [error, setError] = useState('');
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!userId) return;
    api.getUser(userId).then(u => setRecipient(u as User));
    api.getMessages(userId)
      .then(ms => setMessages(ms as DirectMessage[]))
      .catch(() => setError('You don\'t have permission to message this person.'));
  }, [userId]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  const handleSend = async () => {
    if (!userId || !text.trim()) return;
    try {
      await api.sendMessage(userId, text);
      setText('');
      const ms = await api.getMessages(userId) as DirectMessage[];
      setMessages(ms);
    } catch {
      setError('Failed to send. You may not have permission.');
    }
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
              <p style={{ color: 'var(--red)' }}>{error}</p>
            </div>
          ) : (
            <div style={{ padding: '16px 0' }}>
              {messages.map(m => (
                <div key={m.id}
                  className={`dm-bubble ${m.sender_id === me?.id ? 'dm-sent' : 'dm-received'}`}>
                  {m.content}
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
