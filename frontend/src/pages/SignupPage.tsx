import { useCallback, useEffect, useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { api, ApiError } from '../api/client';
import { useAuth } from '../context/auth';

/** Same floor as the backend `meets_password_policy`. Keep in sync. */
const MIN_PASSWORD_LEN = 8;
const MAX_PASSWORD_LEN = 128;

/** Usernames match the server-side validator: ASCII alnum + `_ - .` only. */
const USERNAME_REGEX = /^[A-Za-z0-9_.-]{3,40}$/;

export default function SignupPage() {
  const { code } = useParams();
  const navigate = useNavigate();
  const { refreshUser } = useAuth();
  const [inviteValid, setInviteValid] = useState<boolean | null>(null);
  const [inviteCode, setInviteCode] = useState(code || '');
  const [form, setForm] = useState({
    username: '',
    password: '',
    password_confirm: '',
    full_name: '',
    display_name: '',
    linkedin_url: '',
    title: '',
    company: '',
    city: '',
    bio: '',
  });
  const [error, setError] = useState('');
  const [step, setStep] = useState<'validate' | 'profile'>('validate');
  const [displayNameTouched, setDisplayNameTouched] = useState(false);
  const [submitting, setSubmitting] = useState(false);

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
    queueMicrotask(() => {
      if (!cancelled) void validateCode(code);
    });
    return () => {
      cancelled = true;
    };
  }, [code, validateCode]);

  const handleFullNameChange = (val: string) => {
    setForm(prev => ({
      ...prev,
      full_name: val,
      display_name: displayNameTouched ? prev.display_name : val,
    }));
  };

  const validateForm = (): string | null => {
    if (!USERNAME_REGEX.test(form.username)) {
      return 'Username must be 3-40 characters, letters / digits / _ . - only.';
    }
    if (form.password.length < MIN_PASSWORD_LEN) {
      return `Password must be at least ${MIN_PASSWORD_LEN} characters.`;
    }
    if (form.password.length > MAX_PASSWORD_LEN) {
      return `Password must be at most ${MAX_PASSWORD_LEN} characters.`;
    }
    if (form.password !== form.password_confirm) {
      return 'Passwords do not match.';
    }
    if (!form.full_name.trim()) {
      return 'Full name is required.';
    }
    return null;
  };

  const handleSubmit = async () => {
    const formError = validateForm();
    if (formError) {
      setError(formError);
      return;
    }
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
        else if (e.status === 400) setError('One of the fields is invalid. Please check and try again.');
        else if (e.status === 429) setError('Too many signup attempts from this network. Try again shortly.');
        else setError('Signup failed. Please try again.');
      } else {
        setError('Signup failed. Please try again.');
      }
    } finally {
      setSubmitting(false);
    }
  };

  const optionalTag = <span style={{ color: 'var(--text-muted)', fontWeight: 400, fontSize: 12, marginLeft: 4 }}>optional</span>;

  return (
    <div className="auth-split">
      <div className="auth-left landing-bg">
        <div className="auth-card glass fade-in">
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 24 }}>
            <span style={{ color: 'var(--accent)', fontSize: 18 }}>✦</span>
            <span style={{ fontWeight: 600 }}>Signal House</span>
          </div>

          {step === 'validate' && (
            <>
              <h2>Enter Your Invite Code</h2>
              <p>Signal House is invite-only. Paste the code you received from a member.</p>
              <div className="form-group">
                <input
                  placeholder="e.g., testcode1"
                  value={inviteCode}
                  onChange={e => setInviteCode(e.target.value)}
                />
              </div>
              {inviteValid === false && (
                <p style={{ color: 'var(--red)', fontSize: 13, marginBottom: 12 }}>
                  Invalid or expired invite code.
                </p>
              )}
              <button className="btn btn-primary" style={{ width: '100%' }}
                onClick={() => validateCode(inviteCode)}>
                Validate Invite
              </button>
            </>
          )}

          {step === 'profile' && (
            <>
              <h2>Join Signal House</h2>
              <p>Pick a username and password. You&apos;ll use these to sign in.</p>

              <div className="form-group">
                <label>Username <span style={{ color: 'var(--red)' }}>*</span></label>
                <input
                  placeholder="jane_doe"
                  value={form.username}
                  onChange={e => setForm({ ...form, username: e.target.value })}
                  autoComplete="username"
                  maxLength={40}
                />
                <span style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4, display: 'block' }}>
                  Letters, digits, and <code>_ . -</code>. 3-40 characters. Case-insensitive.
                </span>
              </div>

              <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
                <div className="form-group">
                  <label>Password <span style={{ color: 'var(--red)' }}>*</span></label>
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
                  <label>Confirm <span style={{ color: 'var(--red)' }}>*</span></label>
                  <input
                    type="password"
                    placeholder="type it again"
                    value={form.password_confirm}
                    onChange={e => setForm({ ...form, password_confirm: e.target.value })}
                    autoComplete="new-password"
                    maxLength={MAX_PASSWORD_LEN}
                  />
                </div>
              </div>

              <div className="form-group">
                <label>Full Name <span style={{ color: 'var(--red)' }}>*</span></label>
                <input placeholder="Your legal name" value={form.full_name}
                  onChange={e => handleFullNameChange(e.target.value)} />
              </div>
              <div className="form-group">
                <label>Display Name {optionalTag}</label>
                <input placeholder={form.full_name || "Auto-filled from your name"} value={form.display_name}
                  onChange={e => { setDisplayNameTouched(true); setForm({ ...form, display_name: e.target.value }); }} />
                <span style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4, display: 'block' }}>
                  How you&apos;ll appear in the House. Defaults to your full name.
                </span>
              </div>
              <div className="form-group">
                <label>LinkedIn URL {optionalTag}</label>
                <input placeholder="https://linkedin.com/in/yourprofile" value={form.linkedin_url}
                  onChange={e => setForm({ ...form, linkedin_url: e.target.value })} />
                <span style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4, display: 'block' }}>
                  Decorative — we don&apos;t verify ownership.
                </span>
              </div>
              <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
                <div className="form-group">
                  <label>Title {optionalTag}</label>
                  <input placeholder="CTO, ML Engineer..." value={form.title}
                    onChange={e => setForm({ ...form, title: e.target.value })} />
                </div>
                <div className="form-group">
                  <label>Company {optionalTag}</label>
                  <input placeholder="Where you work" value={form.company}
                    onChange={e => setForm({ ...form, company: e.target.value })} />
                </div>
              </div>
              <div className="form-group">
                <label>City {optionalTag}</label>
                <input placeholder="Where you're based" value={form.city}
                  onChange={e => setForm({ ...form, city: e.target.value })} />
              </div>
              <div className="form-group">
                <label>Bio {optionalTag}</label>
                <textarea placeholder="What do you know unusually well? What will you contribute?"
                  value={form.bio} onChange={e => setForm({ ...form, bio: e.target.value })} />
              </div>
              {error && <p style={{ color: 'var(--red)', fontSize: 13, marginBottom: 12 }}>{error}</p>}
              <button className="btn btn-primary" style={{ width: '100%' }} onClick={handleSubmit} disabled={submitting}>
                {submitting ? 'Creating account…' : 'Continue to NDA →'}
              </button>
            </>
          )}
        </div>
      </div>
      <div className="auth-right">
        <img src="/hero_abstract.png" alt="Signal House Concept" className="hero-img" />
        <div className="hero-overlay">
          <h2>Where Signal Meets Execution</h2>
          <p>Join the quiet quorum of operators building the frontier.</p>
        </div>
      </div>
    </div>
  );
}
