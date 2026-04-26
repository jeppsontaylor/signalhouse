import { useCallback, useEffect, useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { api, ApiError } from '../api/client';
import { useAuth } from '../context/auth';

const MIN_PASSWORD_LEN = 8;
const MAX_PASSWORD_LEN = 128;
const USERNAME_REGEX = /^[A-Za-z0-9_.-]{3,40}$/;

const COMMUNITY_STATS = [
  { value: '160+', label: 'Members' },
  { value: '20+', label: 'Active threads' },
  { value: 'NDA', label: 'Protected' },
];

const QUOTES = [
  { text: 'The conversations here are three months ahead of what ends up on Twitter.', author: 'CTO, Series B AI startup' },
  { text: 'Finally — a room where the real questions get asked.', author: 'ML Research Lead, Big Tech' },
  { text: 'I changed my mind about three things I was certain of within my first week.', author: 'Founder, AI infrastructure' },
];

export default function SignupPage() {
  const { code } = useParams();
  const navigate = useNavigate();
  const { refreshUser } = useAuth();
  const [inviteCode, setInviteCode] = useState(code || '');
  const [inviteValid, setInviteValid] = useState<boolean | null>(null);
  const [step, setStep] = useState<'validate' | 'profile'>('validate');
  const [displayNameTouched, setDisplayNameTouched] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState('');
  const [quoteIdx] = useState(() => Math.floor(Math.random() * QUOTES.length));

  const [form, setForm] = useState({
    username: '', password: '', password_confirm: '',
    full_name: '', display_name: '',
    linkedin_url: '', title: '', company: '', city: '', bio: '',
  });

  const validateCode = useCallback(async (c: string) => {
    try {
      await api.validateInvite(c);
      setInviteValid(true);
      setInviteCode(c);
      setStep('profile');
    } catch {
      setInviteValid(false);
    }
  }, []);

  useEffect(() => {
    if (!code) return;
    let cancelled = false;
    queueMicrotask(() => { if (!cancelled) void validateCode(code); });
    return () => { cancelled = true; };
  }, [code, validateCode]);

  const handleFullNameChange = (val: string) => {
    setForm(prev => ({
      ...prev,
      full_name: val,
      display_name: displayNameTouched ? prev.display_name : val,
    }));
  };

  const validateForm = (): string | null => {
    if (!USERNAME_REGEX.test(form.username))
      return 'Username: 3–40 characters, letters / digits / _ . - only.';
    if (form.password.length < MIN_PASSWORD_LEN)
      return `Password must be at least ${MIN_PASSWORD_LEN} characters.`;
    if (form.password.length > MAX_PASSWORD_LEN)
      return `Password must be at most ${MAX_PASSWORD_LEN} characters.`;
    if (form.password !== form.password_confirm)
      return 'Passwords do not match.';
    if (!form.full_name.trim())
      return 'Full name is required.';
    return null;
  };

  const handleSubmit = async () => {
    const formError = validateForm();
    if (formError) { setError(formError); return; }
    setSubmitting(true);
    setError('');
    try {
      await api.signup({
        invite_code: inviteCode,
        username: form.username,
        password: form.password,
        full_name: form.full_name,
        display_name: form.display_name || form.full_name,
        linkedin_url: form.linkedin_url || undefined,
        title: form.title || undefined,
        company: form.company || undefined,
        city: form.city || undefined,
        bio: form.bio || undefined,
      });
      await refreshUser();
      navigate('/nda');
    } catch (e: unknown) {
      if (e instanceof ApiError) {
        if (e.status === 409) setError('That username is already taken.');
        else if (e.status === 400) setError('A field is invalid. Check and try again.');
        else if (e.status === 429) setError('Too many attempts. Try again shortly.');
        else setError('Signup failed. Please try again.');
      } else {
        setError('Signup failed. Please try again.');
      }
    } finally {
      setSubmitting(false);
    }
  };

  const q = QUOTES[quoteIdx];

  return (
    <div className="auth-split">

      {/* ── Left: scrollable form ── */}
      <div className="auth-left">
        <div className="signup-form-wrap">

          <div className="signup-brand">
            <span className="signup-logo">✦</span>
            <span>Signal House</span>
          </div>

          {step === 'validate' && (
            <div className="fade-in">
              <div className="signup-step-badge">Step 1 of 2</div>
              <h2 className="signup-heading">Your invite code</h2>
              <p className="signup-subheading">
                Signal House is invite-only. Paste the code a member sent you.
              </p>
              <div className="form-group">
                <input
                  className="signup-code-input"
                  placeholder="e.g., apvSZLLrgTIAdNY4KT2Dn3MA"
                  value={inviteCode}
                  onChange={e => setInviteCode(e.target.value)}
                  onKeyDown={e => e.key === 'Enter' && validateCode(inviteCode)}
                  autoFocus
                />
              </div>
              {inviteValid === false && (
                <p className="signup-error">Invalid or expired invite code.</p>
              )}
              <button
                className="btn btn-primary"
                style={{ width: '100%', marginTop: 8 }}
                onClick={() => validateCode(inviteCode)}
              >
                Validate &amp; Continue →
              </button>
            </div>
          )}

          {step === 'profile' && (
            <div className="fade-in">
              <div className="signup-step-badge">Step 2 of 2</div>
              <h2 className="signup-heading">Create your account</h2>
              <p className="signup-subheading">
                How you'll sign in and how the community sees you.
              </p>

              <div className="signup-section-label">Credentials</div>

              <div className="form-group">
                <label>Username <span className="req">*</span></label>
                <input
                  placeholder="e.g. jane_doe"
                  value={form.username}
                  onChange={e => setForm({ ...form, username: e.target.value })}
                  autoComplete="username"
                  maxLength={40}
                  autoFocus
                />
                <span className="field-hint">3–40 chars · letters, digits, <code>_ . -</code></span>
              </div>

              <div className="signup-row">
                <div className="form-group">
                  <label>Password <span className="req">*</span></label>
                  <input
                    type="password"
                    placeholder="at least 8 characters"
                    value={form.password}
                    onChange={e => setForm({ ...form, password: e.target.value })}
                    autoComplete="new-password"
                    maxLength={MAX_PASSWORD_LEN}
                  />
                </div>
                <div className="form-group">
                  <label>Confirm <span className="req">*</span></label>
                  <input
                    type="password"
                    placeholder="repeat password"
                    value={form.password_confirm}
                    onChange={e => setForm({ ...form, password_confirm: e.target.value })}
                    autoComplete="new-password"
                    maxLength={MAX_PASSWORD_LEN}
                  />
                </div>
              </div>

              <div className="signup-section-label" style={{ marginTop: 28 }}>Identity</div>

              <div className="form-group">
                <label>Full Name <span className="req">*</span></label>
                <input
                  placeholder="Your real name"
                  value={form.full_name}
                  onChange={e => handleFullNameChange(e.target.value)}
                />
              </div>

              <div className="signup-row">
                <div className="form-group">
                  <label>Display Name <span className="opt">optional</span></label>
                  <input
                    placeholder={form.full_name || 'Auto-filled'}
                    value={form.display_name}
                    onChange={e => {
                      setDisplayNameTouched(true);
                      setForm({ ...form, display_name: e.target.value });
                    }}
                  />
                </div>
                <div className="form-group">
                  <label>LinkedIn <span className="opt">optional</span></label>
                  <input
                    placeholder="linkedin.com/in/you"
                    value={form.linkedin_url}
                    onChange={e => setForm({ ...form, linkedin_url: e.target.value })}
                  />
                </div>
              </div>

              <div className="signup-section-label" style={{ marginTop: 28 }}>
                Professional{' '}
                <span className="opt" style={{ textTransform: 'none', letterSpacing: 0, fontSize: 11 }}>
                  — all optional
                </span>
              </div>

              <div className="signup-row">
                <div className="form-group">
                  <label>Title</label>
                  <input placeholder="CTO, ML Engineer…" value={form.title}
                    onChange={e => setForm({ ...form, title: e.target.value })} />
                </div>
                <div className="form-group">
                  <label>Company</label>
                  <input placeholder="Where you work" value={form.company}
                    onChange={e => setForm({ ...form, company: e.target.value })} />
                </div>
              </div>

              <div className="form-group">
                <label>City</label>
                <input placeholder="Where you're based" value={form.city}
                  onChange={e => setForm({ ...form, city: e.target.value })} />
              </div>

              <div className="form-group">
                <label>Bio</label>
                <textarea
                  placeholder="What do you know unusually well? What will you contribute?"
                  value={form.bio}
                  onChange={e => setForm({ ...form, bio: e.target.value })}
                  rows={3}
                />
              </div>

              {error && <p className="signup-error" style={{ marginBottom: 16 }}>{error}</p>}

              <button
                className="btn btn-primary"
                style={{ width: '100%', marginTop: 8 }}
                onClick={handleSubmit}
                disabled={submitting}
              >
                {submitting ? 'Creating account…' : 'Create Account →'}
              </button>

              <p className="signup-legal">
                By joining you agree to the{' '}
                <a href="/terms" target="_blank" rel="noopener noreferrer">Terms</a>{' '}
                and{' '}
                <a href="/privacy" target="_blank" rel="noopener noreferrer">Privacy Policy</a>.
                An NDA signature is required after account creation.
              </p>
            </div>
          )}

        </div>
      </div>

      {/* ── Right: visual panel ── */}
      <div className="auth-right">
        <div className="signup-panel-inner">

          <div className="signup-panel-top">
            <div className="signup-panel-logo">✦</div>
            <h2 className="signup-panel-heading">
              Where signal<br />meets execution.
            </h2>
            <p className="signup-panel-sub">
              The quiet quorum of operators building, funding, and researching the AI frontier.
              No noise. No audience farming. Just the work.
            </p>
          </div>

          <div className="signup-stats">
            {COMMUNITY_STATS.map(s => (
              <div key={s.label} className="signup-stat">
                <div className="signup-stat-value">{s.value}</div>
                <div className="signup-stat-label">{s.label}</div>
              </div>
            ))}
          </div>

          <blockquote className="signup-quote">
            <div className="signup-quote-mark">"</div>
            <p className="signup-quote-text">{q.text}</p>
            <p className="signup-quote-author">— {q.author}</p>
          </blockquote>

          <div className="signup-panel-bottom">
            <span>🛡</span>
            <span>Invite-only · NDA-protected · No ads ever</span>
          </div>

        </div>
      </div>

    </div>
  );
}
