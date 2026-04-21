import { useState, useEffect } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { api } from '../api/client';

export default function SignupPage() {
  const { code } = useParams();
  const navigate = useNavigate();
  const [inviteValid, setInviteValid] = useState<boolean | null>(null);
  const [inviteCode, setInviteCode] = useState(code || '');
  const [form, setForm] = useState({
    linkedin_url: '', full_name: '', display_name: '',
    title: '', company: '', city: '', bio: '',
  });
  const [error, setError] = useState('');
  const [step, setStep] = useState<'validate' | 'profile'>('validate');

  useEffect(() => {
    if (code) validateCode(code);
  }, [code]);

  const validateCode = async (c: string) => {
    try {
      await api.validateInvite(c);
      setInviteValid(true);
      setInviteCode(c);
      setStep('profile');
    } catch {
      setInviteValid(false);
    }
  };

  // Auto-populate display_name from full_name when user hasn't manually edited it
  const [displayNameTouched, setDisplayNameTouched] = useState(false);

  const handleFullNameChange = (val: string) => {
    setForm(prev => ({
      ...prev,
      full_name: val,
      // Auto-fill display name from full name unless user explicitly changed it
      display_name: displayNameTouched ? prev.display_name : val,
    }));
  };

  const handleSubmit = async () => {
    // Parse ID from URL
    const cleanUrl = form.linkedin_url.replace(/\/$/, "");
    const parts = cleanUrl.split('/');
    const parsedId = parts[parts.length - 1];

    if (!form.linkedin_url || !parsedId || !form.full_name) {
      setError('Please provide your LinkedIn URL and full name.');
      return;
    }
    try {
      const payload = {
        ...form,
        linkedin_id: parsedId,
        display_name: form.display_name || form.full_name,
        invite_code: inviteCode,
      };
      const res = await api.signup(payload) as { token: string };
      localStorage.setItem('signalhouse_token', res.token);
      navigate('/nda');
    } catch {
      setError('Signup failed. LinkedIn may already be registered.');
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
            <p>Tell us about yourself. Only your LinkedIn and name are required.</p>
            <div className="form-group">
              <label>LinkedIn URL <span style={{ color: 'var(--red)' }}>*</span></label>
              <input placeholder="https://linkedin.com/in/yourprofile" value={form.linkedin_url}
                onChange={e => setForm({ ...form, linkedin_url: e.target.value })} />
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
                How you'll appear in the House. Defaults to your full name.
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
            <button className="btn btn-primary" style={{ width: '100%' }} onClick={handleSubmit}>
              Continue to NDA →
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
