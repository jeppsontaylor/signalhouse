import { Link, useNavigate } from 'react-router-dom';
import { useAuth } from '../context/auth';
import { useState } from 'react';

const MOCK_THREADS = [
  { id: 1, title: "Is anyone actually shipping multi-agent orchestration to production?", author: "ghost_architect", replies: 4, time: "2h ago", room: "Frontier Models" },
  { id: 2, title: "Our AI safety audit missed a prompt injection vector — postmortem", author: "Chen Wei", replies: 3, time: "4h ago", room: "AI Security" },
  { id: 3, title: "I changed my mind: RAG is better than fine-tuning for enterprise", author: "Sarah Lin", replies: 3, time: "5h ago", room: "Product & UX" },
  { id: 4, title: "The cognitive load problem nobody's talking about", author: "Dr. Elise Moreau", replies: 2, time: "6h ago", room: "Psychology" },
];

const MOCK_MEMBERS = [
  { name: "Dr. Amara Chen", title: "Chief AI Officer", avatar: "https://i.pravatar.cc/150?u=amara" },
  { name: "Marcus Webb", title: "VP Engineering", avatar: "https://i.pravatar.cc/150?u=marcus" },
  { name: "ghost_architect", title: "ML Researcher", avatar: "https://i.pravatar.cc/150?u=raj" },
  { name: "Lena Vasquez", title: "Head of AI Safety", avatar: "https://i.pravatar.cc/150?u=lena" },
];

export default function LandingPage() {
  const navigate = useNavigate();
  const { user } = useAuth();
  const [loginId, setLoginId] = useState('');
  const [password, setPassword] = useState('');
  const [showLogin, setShowLogin] = useState(false);
  const [showInviteModal, setShowInviteModal] = useState(false);

  return (
    <div className="landing landing-bg">
      <nav className="landing-nav">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <span style={{ color: 'var(--accent)', fontSize: 20 }}>✦</span>
          <span style={{ fontWeight: 600, fontSize: 17 }}>Signal House</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
          <span className="invite-pill" onClick={() => setShowInviteModal(true)} style={{ cursor: 'pointer' }}>🛡 Invite Only</span>
          {user ? (
            <button className="btn btn-primary btn-sm" onClick={() => navigate('/app')}>
              Enter →
            </button>
          ) : (
            <button className="btn btn-ghost btn-sm" onClick={() => setShowLogin(true)}>
              Sign In
            </button>
          )}
        </div>
      </nav>

      <header className="landing-hero fade-in">
        <h2>Get smarter. Move faster.<br />Stay human.</h2>
        <p>Signal House is an invite-only network for people building and shaping AI. No noise, no audience farming, no paid reach — just trusted people, real signal, and conversations that compound.</p>
      </header>

      <div className="landing-grid fade-in">
        <div className="glass" style={{ overflow: 'hidden' }}>
          <div className="panel-header">
            <h3>💬 Recent Threads</h3>
          </div>
          {MOCK_THREADS.map(t => (
            <div key={t.id} className="thread-card">
              <div className="meta">
                <span style={{ color: 'var(--accent)' }}>{t.room}</span>
                <span>{t.time}</span>
              </div>
              <h4>{t.title}</h4>
              <div className="footer">
                <span>By {t.author}</span>
                <span>{t.replies} replies</span>
              </div>
            </div>
          ))}
        </div>

        <div>
          <div className="glass" style={{ overflow: 'hidden', marginBottom: 20 }}>
            <div className="panel-header">
              <h3>Members</h3>
            </div>
            {MOCK_MEMBERS.map((m, i) => (
              <div key={i} className="member-card">
                <img src={m.avatar} alt={m.name} className="member-avatar" />
                <div className="member-info">
                  <div className="member-name">{m.name}</div>
                  <div className="member-role">{m.title}</div>
                </div>
              </div>
            ))}
          </div>

          <div className="glass" style={{ padding: 24 }}>
            <h3 style={{ fontSize: 15, fontWeight: 600, marginBottom: 12 }}>The House Code</h3>
            <ul style={{ listStyle: 'none', fontSize: 13, color: 'var(--text-dim)', lineHeight: 2 }}>
              <li>✦ We get smarter</li>
              <li>✦ We move faster</li>
              <li>✦ We tell the truth</li>
              <li>✦ We help without agenda</li>
              <li>✦ We protect the room</li>
              <li>✦ We leave ego at the door</li>
              <li>✦ We stay human</li>
            </ul>
          </div>
        </div>
      </div>

      {showLogin && (
        <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.7)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 100 }}
          onClick={() => setShowLogin(false)}>
          <div className="glass fade-in" style={{ padding: 32, maxWidth: 400, width: '90%' }} onClick={e => e.stopPropagation()}>
            <h3 style={{ marginBottom: 16 }}>Sign In</h3>
            <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 16 }}>
              Enter your Username and Password to access the House.
            </p>
            <div className="form-group">
              <label style={{ display: 'block', marginBottom: 6, fontSize: 13, color: 'var(--text-dim)' }}>Username</label>
              <input
                placeholder="Username"
                value={loginId}
                onChange={e => setLoginId(e.target.value)}
                onKeyDown={e => { if (e.key === 'Enter') (document.querySelector('.btn-primary[data-role="sign-in"]') as HTMLButtonElement | null)?.click(); }}
              />
            </div>
            <div className="form-group" style={{ marginBottom: 24 }}>
              <label style={{ display: 'block', marginBottom: 6, fontSize: 13, color: 'var(--text-dim)' }}>Password</label>
              <input
                type="password"
                placeholder="••••••••"
                value={password}
                onChange={e => setPassword(e.target.value)}
                onKeyDown={e => { if (e.key === 'Enter') (document.querySelector('.btn-primary[data-role="sign-in"]') as HTMLButtonElement | null)?.click(); }}
              />
            </div>
            <LoginButton linkedinId={loginId} password={password} />
            <p style={{ marginTop: 16, fontSize: 13, color: 'var(--text-dim)', textAlign: 'center' }}>
              <Link to="/forgot-password" style={{ color: 'inherit' }}>Forgot your password?</Link>
            </p>
          </div>
        </div>
      )}

      {showInviteModal && (
        <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.7)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 100 }}
          onClick={() => setShowInviteModal(false)}>
          <div className="glass fade-in" style={{ padding: 32, maxWidth: 450, width: '90%' }} onClick={e => e.stopPropagation()}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginBottom: 16 }}>
              <span style={{ fontSize: 24 }}>🛡️</span>
              <h3 style={{ margin: 0 }}>Invite Only Network</h3>
            </div>
            <p style={{ color: 'var(--text-muted)', fontSize: 15, lineHeight: 1.6, marginBottom: 24 }}>
              Signal House is a heavily curated, close-knit ecosystem. To protect the Commons from noise and Sybil attacks, <strong>you must be explicitly invited by an existing community member.</strong>
              <br/><br/>
              If a member vouches for you, they will generate a cryptographic invite link that binds your account to their reputation.
            </p>
            <button className="btn btn-ghost" style={{ width: '100%' }} onClick={() => setShowInviteModal(false)}>
              Understood
            </button>
          </div>
        </div>
      )}

      {/* Open-Source Footer */}
      <footer style={{ maxWidth: 1100, margin: '0 auto', padding: '40px 24px 60px', textAlign: 'center' }}>
        <div className="glass" style={{ padding: '24px 32px', display: 'inline-flex', alignItems: 'center', gap: 16, flexWrap: 'wrap', justifyContent: 'center' }}>
          <span style={{ fontSize: 20 }}>⚡</span>
          <div style={{ textAlign: 'left' }}>
            <div style={{ fontWeight: 600, fontSize: 14, marginBottom: 2 }}>Signal House is open source</div>
            <div style={{ color: 'var(--text-dim)', fontSize: 13 }}>Fork it. Shape it. Build your own House.</div>
          </div>
          <a href="https://github.com/jeppsontaylor/signalhouse" target="_blank" rel="noopener noreferrer"
            className="btn btn-ghost btn-sm" style={{ marginLeft: 8 }}>
            GitHub →
          </a>
        </div>
        <nav
          aria-label="Legal"
          style={{
            marginTop: 20,
            display: 'flex',
            gap: 16,
            justifyContent: 'center',
            fontSize: 13,
            color: 'var(--text-dim)',
          }}
        >
          <Link to="/privacy" style={{ color: 'inherit' }}>Privacy</Link>
          <span aria-hidden="true">·</span>
          <Link to="/terms" style={{ color: 'inherit' }}>Terms</Link>
          <span aria-hidden="true">·</span>
          <a
            href="https://github.com/jeppsontaylor/signalhouse/security/advisories/new"
            target="_blank"
            rel="noopener noreferrer"
            style={{ color: 'inherit' }}
          >
            Security
          </a>
        </nav>
      </footer>
    </div>
  );
}

function LoginButton({ linkedinId, password }: { linkedinId: string; password: string }) {
  const { login } = useAuth();
  const navigate = useNavigate();
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);

  const handleClick = async () => {
    if (!linkedinId.trim() || !password) {
      setError('Enter your username and password.');
      return;
    }
    setPending(true);
    setError('');
    try {
      await login(linkedinId.trim(), password);
      navigate('/app');
    } catch (e: unknown) {
      // The ApiError class carries the HTTP status; we surface friendly text per code.
      const status = (e as { status?: number })?.status;
      if (status === 401) setError('Invalid username or password.');
      else if (status === 403) setError('This account is suspended. Contact a steward.');
      else if (status === 423) setError('Too many failed attempts. Try again in 15 minutes.');
      else if (status === 429) setError('Too many requests from your network. Slow down and try again.');
      else setError('Sign in failed. Please try again.');
    } finally {
      setPending(false);
    }
  };

  return (
    <>
      <button
        className="btn btn-primary"
        data-role="sign-in"
        style={{ width: '100%' }}
        onClick={handleClick}
        disabled={pending}
      >
        {pending ? 'Signing in…' : 'Sign In'}
      </button>
      {error && <p style={{ color: 'var(--red)', fontSize: 13, marginTop: 8 }}>{error}</p>}
    </>
  );
}
