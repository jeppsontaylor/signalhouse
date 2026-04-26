import { Link, useNavigate } from 'react-router-dom';
import { useAuth } from '../context/auth';
import { useState, useEffect } from 'react';

const MOCK_THREADS = [
  { id: 1, title: "Is anyone actually shipping multi-agent orchestration to production?", author: "ghost_architect", replies: 47, time: "2h ago", room: "Agents & Systems" },
  { id: 2, title: "Our AI safety audit missed a prompt injection vector — postmortem", author: "Dr. Zoe Park", replies: 31, time: "4h ago", room: "Policy & Governance" },
  { id: 3, title: "The 'emergent capabilities' debate is a measurement artifact argument, not a capabilities argument", author: "Ryuji Nakamura", replies: 89, time: "6h ago", room: "Deep Work" },
  { id: 4, title: "AI SaaS multiples are pricing in 5 years of monopoly. What does the moat look like at year 3?", author: "Felix Weiss", replies: 62, time: "9h ago", room: "Capital & Incentives" },
];

const MOCK_MEMBERS = [
  { name: "Priya Sharma", title: "VP Engineering", company: "Cohere", avatar: "https://i.pravatar.cc/150?u=priyash" },
  { name: "Zara Khan", title: "CTO", company: "Series B AI startup", avatar: "https://i.pravatar.cc/150?u=zara" },
  { name: "Felix Weiss", title: "Partner", company: "Andreessen Horowitz", avatar: "https://i.pravatar.cc/150?u=felix" },
  { name: "Dr. Ananya Iyer", title: "Research Lead", company: "DeepMind", avatar: "https://i.pravatar.cc/150?u=ananya" },
  { name: "Ryuji Nakamura", title: "Staff Engineer", company: "Anthropic", avatar: "https://i.pravatar.cc/150?u=ryuji" },
];

const HOUSE_CODE = [
  'We get smarter',
  'We move faster',
  'We tell the truth',
  'We help without agenda',
  'We protect the room',
  'We leave ego at the door',
  'We stay human',
];

export default function LandingPage() {
  const navigate = useNavigate();
  const { user } = useAuth();
  const [showLogin, setShowLogin] = useState(false);
  const [showInviteModal, setShowInviteModal] = useState(false);

  // html/body/#root all have overflow:hidden for the app shell. Override them
  // here so the landing page gets normal window scrolling. Restored on unmount.
  useEffect(() => {
    const html = document.documentElement;
    const body = document.body;
    const root = document.getElementById('root');
    const prev = {
      htmlOverflow: html.style.overflow,
      bodyOverflow: body.style.overflow,
      rootOverflow: root?.style.overflow ?? '',
      rootHeight: root?.style.height ?? '',
    };
    html.style.overflow = 'auto';
    body.style.overflow = 'auto';
    if (root) { root.style.overflow = 'visible'; root.style.height = 'auto'; }
    return () => {
      html.style.overflow = prev.htmlOverflow;
      body.style.overflow = prev.bodyOverflow;
      if (root) { root.style.overflow = prev.rootOverflow; root.style.height = prev.rootHeight; }
    };
  }, []);

  return (
    <div className="landing landing-bg">
      <nav className="landing-nav">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <span style={{ color: 'var(--accent)', fontSize: 20 }}>✦</span>
          <span style={{ fontWeight: 600, fontSize: 17 }}>Signal House</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
          {user ? (
            <button className="btn btn-primary btn-sm" onClick={() => navigate('/app')}>
              Enter →
            </button>
          ) : (
            <>
              <span className="invite-pill" onClick={() => setShowInviteModal(true)} style={{ cursor: 'pointer' }}>🛡 Invite Only</span>
              <button className="btn btn-ghost btn-sm" onClick={() => setShowLogin(true)}>
                Sign In
              </button>
            </>
          )}
        </div>
      </nav>

      <header className="landing-hero fade-in">
        <h2>Get smarter. Move faster.<br />Stay human.</h2>
        <p>An invite-only network for people building and shaping AI — no noise, no audience farming, no paid reach. Trusted practitioners, real signal, conversations that compound.</p>
        <div className="landing-hero-meta">
          <span>AI researchers &amp; engineers</span>
          <span>·</span>
          <span>Founders &amp; investors</span>
          <span>·</span>
          <span>Product &amp; policy leads</span>
        </div>
      </header>

      {/* House Code — full-width strip */}
      <section className="house-code-section fade-in">
        <div className="house-code-inner">
          <div className="house-code-label">The House Code</div>
          <div className="house-code-items">
            {HOUSE_CODE.map(item => (
              <div className="house-code-item" key={item}>
                <span className="hc-dot">✦</span>
                {item}
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Content grid */}
      <div className="landing-grid fade-in">
        <div className="glass" style={{ overflow: 'hidden' }}>
          <div className="panel-header">
            <h3>Active Discussions</h3>
            <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>Members only</span>
          </div>
          {MOCK_THREADS.map(t => (
            <div key={t.id} className="thread-card" onClick={() => setShowLogin(true)}>
              <div className="meta">
                <span style={{ color: 'var(--accent)' }}>{t.room}</span>
                <span>{t.time}</span>
              </div>
              <h4>{t.title}</h4>
              <div className="footer">
                <span style={{ color: 'var(--text-muted)' }}>By {t.author}</span>
                <span style={{ color: 'var(--text-muted)' }}>{t.replies} replies</span>
              </div>
            </div>
          ))}
        </div>

        <div className="glass" style={{ overflow: 'hidden' }}>
          <div className="panel-header">
            <h3>Members</h3>
          </div>
          {MOCK_MEMBERS.map((m, i) => (
            <div key={i} className="member-card">
              <img src={m.avatar} alt={m.name} className="member-avatar" />
              <div className="member-info">
                <div className="member-name">{m.name}</div>
                <div className="member-role">{m.title} · {m.company}</div>
              </div>
            </div>
          ))}
          <div style={{ padding: '14px 20px', borderTop: '1px solid var(--border)', fontSize: 13, color: 'var(--text-muted)' }}>
            + many more ·{' '}
            <span
              style={{ color: 'var(--accent)', cursor: 'pointer' }}
              onClick={() => setShowInviteModal(true)}
            >
              how to join →
            </span>
          </div>
        </div>
      </div>

      {/* Sign In Modal */}
      {showLogin && (
        <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.7)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 100 }}
          onClick={() => setShowLogin(false)}>
          <div className="glass fade-in" style={{ padding: 32, maxWidth: 400, width: '90%' }} onClick={e => e.stopPropagation()}>
            <h3 style={{ marginBottom: 16 }}>Sign In</h3>
            <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 16 }}>
              Enter your Username and Password to access the House.
            </p>
            <LoginForm onSuccess={() => navigate('/app')} />
            <p style={{ marginTop: 16, fontSize: 13, color: 'var(--text-dim)', textAlign: 'center' }}>
              <Link to="/forgot-password" style={{ color: 'inherit' }}>Forgot your password?</Link>
            </p>
          </div>
        </div>
      )}

      {/* Invite Modal */}
      {showInviteModal && (
        <div style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.7)', display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 100 }}
          onClick={() => setShowInviteModal(false)}>
          <div className="glass fade-in" style={{ padding: 32, maxWidth: 450, width: '90%' }} onClick={e => e.stopPropagation()}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginBottom: 16 }}>
              <span style={{ fontSize: 24 }}>🛡️</span>
              <h3 style={{ margin: 0 }}>Invite Only</h3>
            </div>
            <p style={{ color: 'var(--text-muted)', fontSize: 15, lineHeight: 1.6, marginBottom: 24 }}>
              Signal House is a heavily curated, close-knit community. To protect the Commons from noise,{' '}
              <strong>you must be explicitly invited by an existing member.</strong>
              <br /><br />
              If a member vouches for you, they generate a cryptographic invite link that binds your account to their reputation.
            </p>
            <button className="btn btn-ghost" style={{ width: '100%' }} onClick={() => setShowInviteModal(false)}>
              Understood
            </button>
          </div>
        </div>
      )}

      {/* Footer */}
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
          style={{ marginTop: 20, display: 'flex', gap: 16, justifyContent: 'center', fontSize: 13, color: 'var(--text-dim)' }}
        >
          <Link to="/privacy" style={{ color: 'inherit' }}>Privacy</Link>
          <span aria-hidden="true">·</span>
          <Link to="/terms" style={{ color: 'inherit' }}>Terms</Link>
          <span aria-hidden="true">·</span>
          <a href="https://github.com/jeppsontaylor/signalhouse/security/advisories/new" target="_blank" rel="noopener noreferrer" style={{ color: 'inherit' }}>Security</a>
        </nav>
      </footer>
    </div>
  );
}

function LoginForm({ onSuccess }: { onSuccess: () => void }) {
  const { login } = useAuth();
  const [loginId, setLoginId] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);

  const handleClick = async () => {
    if (!loginId.trim() || !password) {
      setError('Enter your username and password.');
      return;
    }
    setPending(true);
    setError('');
    try {
      await login(loginId.trim(), password);
      onSuccess();
    } catch (e: unknown) {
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

  const onKey = (e: React.KeyboardEvent) => { if (e.key === 'Enter') handleClick(); };

  return (
    <>
      <div className="form-group">
        <label style={{ display: 'block', marginBottom: 6, fontSize: 13, color: 'var(--text-dim)' }}>Username</label>
        <input placeholder="Username" value={loginId} onChange={e => setLoginId(e.target.value)} onKeyDown={onKey} />
      </div>
      <div className="form-group" style={{ marginBottom: 24 }}>
        <label style={{ display: 'block', marginBottom: 6, fontSize: 13, color: 'var(--text-dim)' }}>Password</label>
        <input type="password" placeholder="••••••••" value={password} onChange={e => setPassword(e.target.value)} onKeyDown={onKey} />
      </div>
      <button className="btn btn-primary" style={{ width: '100%' }} onClick={handleClick} disabled={pending}>
        {pending ? 'Signing in…' : 'Sign In'}
      </button>
      {error && <p style={{ color: 'var(--red)', fontSize: 13, marginTop: 8 }}>{error}</p>}
    </>
  );
}
