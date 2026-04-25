/**
 * Two pages, one file:
 *
 *   /forgot-password   →  RequestPasswordResetPage
 *     User enters their username → backend creates a `pending` row → user
 *     gets clear instructions to DM a steward on LinkedIn out-of-band.
 *
 *   /reset-password    →  ResetPasswordPage
 *     User enters username + the one-time code the steward sent them via
 *     LinkedIn DM + their new password → backend validates and rehashes.
 *
 * No email anywhere. The whole point of the LinkedIn-DM second-factor
 * flow is that this community is invite-only and every member already
 * has a verified identity on LinkedIn — so DMing a steward IS the
 * identity proof.
 */

import { useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { api } from '../api/client';

const STEWARD_CONTACT_NOTE =
  'Find a steward in the Signal House Members directory and message them on LinkedIn. Tell them your username and that you have requested a password reset.';

function PageShell({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div
      style={{
        minHeight: '100vh',
        background: 'var(--bg)',
        color: 'var(--text)',
        display: 'flex',
        flexDirection: 'column',
      }}
    >
      <header style={{ padding: '24px 32px', borderBottom: '1px solid var(--border, #2a3142)' }}>
        <Link to="/" style={{ color: 'var(--text-dim)', textDecoration: 'none' }}>
          ← Back to Signal House
        </Link>
      </header>
      <main
        style={{
          maxWidth: 480,
          width: '100%',
          margin: '0 auto',
          padding: '40px 24px',
          flex: 1,
        }}
      >
        <h1 style={{ fontSize: 24, marginBottom: 16, fontWeight: 600 }}>{title}</h1>
        {children}
      </main>
    </div>
  );
}

export function RequestPasswordResetPage() {
  const [username, setUsername] = useState('');
  const [submitted, setSubmitted] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState('');

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!username.trim()) {
      setError('Enter your username.');
      return;
    }
    setPending(true);
    setError('');
    try {
      await api.requestPasswordReset(username.trim());
      setSubmitted(true);
    } catch (e: unknown) {
      const status = (e as { status?: number })?.status;
      if (status === 429) {
        setError('Too many requests from your network. Try again in a minute.');
      } else {
        setError("Couldn't submit the request. Please try again.");
      }
    } finally {
      setPending(false);
    }
  };

  if (submitted) {
    return (
      <PageShell title="Request submitted">
        <p style={{ color: 'var(--text-dim)', marginBottom: 24, lineHeight: 1.6 }}>
          We've recorded your reset request. Now do this:
        </p>
        <ol style={{ marginBottom: 24, paddingLeft: 22, lineHeight: 1.7 }}>
          <li style={{ marginBottom: 8 }}>
            <strong>Message a steward on LinkedIn.</strong> {STEWARD_CONTACT_NOTE}
          </li>
          <li style={{ marginBottom: 8 }}>
            Wait for the steward to confirm and send you a <strong>one-time reset
            code</strong> via LinkedIn DM (codes expire in 24 hours).
          </li>
          <li>
            Enter the code on the <Link to="/reset-password">reset page</Link>.
          </li>
        </ol>
        <p style={{ color: 'var(--text-dim)', fontSize: 13 }}>
          Why LinkedIn? Signal House is invite-only and every member is verified
          via LinkedIn at signup. We use the same channel to verify reset
          requests instead of email.
        </p>
      </PageShell>
    );
  }

  return (
    <PageShell title="Forgot your password?">
      <p style={{ color: 'var(--text-dim)', marginBottom: 24, lineHeight: 1.6 }}>
        Tell us your username. After you submit, you'll need to message a
        steward on LinkedIn to verify it's really you — they'll send you a
        one-time code.
      </p>
      <form onSubmit={handleSubmit}>
        <label htmlFor="username" style={{ display: 'block', fontSize: 13, marginBottom: 6 }}>
          Username
        </label>
        <input
          id="username"
          type="text"
          autoComplete="username"
          autoFocus
          value={username}
          onChange={(e) => setUsername(e.target.value)}
          disabled={pending}
          required
          style={{ width: '100%', marginBottom: 16, padding: 10 }}
        />
        {error && (
          <p style={{ color: 'var(--red)', fontSize: 13, marginBottom: 12 }}>{error}</p>
        )}
        <button
          type="submit"
          className="btn btn-primary"
          style={{ width: '100%' }}
          disabled={pending}
        >
          {pending ? 'Submitting…' : 'Request reset'}
        </button>
      </form>
      <p style={{ marginTop: 24, fontSize: 13, color: 'var(--text-dim)' }}>
        Remembered it after all? <Link to="/">Sign in</Link>.
      </p>
    </PageShell>
  );
}

export function ResetPasswordPage() {
  const navigate = useNavigate();
  const [username, setUsername] = useState('');
  const [code, setCode] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [pending, setPending] = useState(false);
  const [error, setError] = useState('');
  const [done, setDone] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!username.trim() || !code.trim()) {
      setError('Enter your username and the code from the steward.');
      return;
    }
    if (newPassword.length < 8) {
      setError('Password must be at least 8 characters.');
      return;
    }
    if (newPassword !== confirmPassword) {
      setError("Passwords don't match.");
      return;
    }
    setPending(true);
    setError('');
    try {
      await api.resetPassword(username.trim(), code.trim(), newPassword);
      setDone(true);
      // Brief pause so the user reads the success state before we redirect.
      setTimeout(() => navigate('/'), 2500);
    } catch (e: unknown) {
      const status = (e as { status?: number })?.status;
      if (status === 401) {
        setError('That code is invalid, expired, or already used. Ask the steward to approve a new request.');
      } else if (status === 429) {
        setError('Too many requests from your network. Try again in a minute.');
      } else if (status === 400) {
        setError('Check the form and try again.');
      } else {
        setError("Couldn't reset your password. Please try again.");
      }
    } finally {
      setPending(false);
    }
  };

  if (done) {
    return (
      <PageShell title="Password reset">
        <p style={{ marginBottom: 16, lineHeight: 1.6 }}>
          Your password has been updated. Redirecting you to sign in…
        </p>
      </PageShell>
    );
  }

  return (
    <PageShell title="Reset your password">
      <p style={{ color: 'var(--text-dim)', marginBottom: 20, lineHeight: 1.6 }}>
        Enter the one-time code a steward sent you on LinkedIn, plus a new
        password. The code is valid for 24 hours and works once.
      </p>
      <form onSubmit={handleSubmit}>
        <label htmlFor="username" style={{ display: 'block', fontSize: 13, marginBottom: 6 }}>
          Username
        </label>
        <input
          id="username"
          type="text"
          autoComplete="username"
          value={username}
          onChange={(e) => setUsername(e.target.value)}
          disabled={pending}
          required
          style={{ width: '100%', marginBottom: 12, padding: 10 }}
        />
        <label htmlFor="code" style={{ display: 'block', fontSize: 13, marginBottom: 6 }}>
          One-time code
        </label>
        <input
          id="code"
          type="text"
          autoComplete="one-time-code"
          value={code}
          onChange={(e) => setCode(e.target.value)}
          disabled={pending}
          required
          style={{ width: '100%', marginBottom: 12, padding: 10, fontFamily: 'monospace' }}
        />
        <label htmlFor="new-password" style={{ display: 'block', fontSize: 13, marginBottom: 6 }}>
          New password (min 8 characters)
        </label>
        <input
          id="new-password"
          type="password"
          autoComplete="new-password"
          value={newPassword}
          onChange={(e) => setNewPassword(e.target.value)}
          disabled={pending}
          required
          minLength={8}
          style={{ width: '100%', marginBottom: 12, padding: 10 }}
        />
        <label htmlFor="confirm-password" style={{ display: 'block', fontSize: 13, marginBottom: 6 }}>
          Confirm new password
        </label>
        <input
          id="confirm-password"
          type="password"
          autoComplete="new-password"
          value={confirmPassword}
          onChange={(e) => setConfirmPassword(e.target.value)}
          disabled={pending}
          required
          minLength={8}
          style={{ width: '100%', marginBottom: 16, padding: 10 }}
        />
        {error && (
          <p style={{ color: 'var(--red)', fontSize: 13, marginBottom: 12 }}>{error}</p>
        )}
        <button
          type="submit"
          className="btn btn-primary"
          style={{ width: '100%' }}
          disabled={pending}
        >
          {pending ? 'Resetting…' : 'Reset password'}
        </button>
      </form>
      <p style={{ marginTop: 24, fontSize: 13, color: 'var(--text-dim)' }}>
        Don't have a code yet? <Link to="/forgot-password">Request a reset first</Link>.
      </p>
    </PageShell>
  );
}

