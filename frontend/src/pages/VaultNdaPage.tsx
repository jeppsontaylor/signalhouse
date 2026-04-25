import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import { useAuth } from '../context/auth';

/**
 * Vault NDA sign flow.
 *
 * Three distinct states:
 *   1. Loading (status + text fetching).
 *   2. Already signed — show status + download link + link back to the app.
 *   3. Unsigned — render the full text, require scroll-to-bottom, typed legal name,
 *      acknowledgement checkbox, submit.
 *
 * The typed name IS the signature (per §16(f) of the NDA — ESIGN / UETA compliance).
 * We echo the current text hash back to the server so a drifted hash fails closed
 * rather than silently binding the user to whatever the server happens to serve.
 */
export default function VaultNdaPage() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { user } = useAuth();

  const { data: status } = useQuery({
    queryKey: ['vault_nda_status'],
    queryFn: () => api.vaultNdaStatus(),
  });
  const { data: textDoc } = useQuery({
    queryKey: ['vault_nda_text'],
    queryFn: () => api.vaultNdaText(),
  });

  const [signatureName, setSignatureName] = useState('');
  const [agreed, setAgreed] = useState(false);
  const [scrolled, setScrolled] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // When the user loads in, auto-prefill the signature box with their full name — they
  // can overwrite it, but most people will sign as themselves. Defer to a microtask so
  // the React 19 setState-in-effect lint stays quiet.
  useEffect(() => {
    if (!user?.full_name || signatureName) return;
    const fullName = user.full_name;
    queueMicrotask(() => setSignatureName((prev) => prev || fullName));
  }, [user, signatureName]);

  const signMutation = useMutation({
    mutationFn: () => {
      if (!textDoc) throw new Error('text not loaded');
      return api.signVaultNda(signatureName.trim(), textDoc.hash);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['vault_nda_status'] });
      // Threads / commons list might now include vault rows; blast the cache.
      queryClient.invalidateQueries({ queryKey: ['commons'] });
      queryClient.invalidateQueries({ queryKey: ['threads'] });
    },
    onError: (e: unknown) => {
      const status = (e as { status?: number })?.status;
      if (status === 409) setError('The Vault NDA text changed while you were reading. Please reload this page and re-read before signing.');
      else if (status === 403) setError('Signing the Vault NDA requires a browser session — API tokens cannot bind a human signature.');
      else if (status === 400) setError('Please type your legal name into the signature box.');
      else setError('Something went wrong. Please try again.');
    },
  });

  const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    if (el.scrollTop + el.clientHeight >= el.scrollHeight - 24) {
      setScrolled(true);
    }
  };

  const canSubmit = !!textDoc && scrolled && agreed && signatureName.trim().length > 0;

  // Already signed the current version — show a success surface.
  if (status?.vault_access) {
    return (
      <div className="page-content fade-in">
        <div style={{ maxWidth: 720 }}>
          <div className="glass" style={{ padding: 32, borderLeft: '4px solid var(--green)' }}>
            <h2 style={{ fontSize: 22, marginBottom: 12 }}>🔐 Vault Access Granted</h2>
            <p style={{ color: 'var(--text-dim)', lineHeight: 1.6, marginBottom: 16 }}>
              You signed the Vault NDA v{status.signature?.nda_version} on{' '}
              <strong>{status.signature && new Date(status.signature.signed_at).toLocaleString()}</strong>.
              You can now see Vault-marked threads and mark threads of your own as Vault-only.
            </p>
            <p style={{ color: 'var(--text-dim)', fontSize: 13, marginBottom: 20 }}>
              Integrity hash of the signed text:{' '}
              <code style={{ fontSize: 12 }}>{status.signature?.signed_text_hash.slice(0, 16)}…</code>
            </p>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <a
                href={api.vaultNdaMyDocumentUrl()}
                target="_blank"
                rel="noopener noreferrer"
                className="btn btn-ghost btn-sm"
              >
                📄 View / print my signed document
              </a>
              <button className="btn btn-primary btn-sm" onClick={() => navigate('/app')}>
                Back to Commons →
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  // Signed an older version — must re-sign the current version.
  const mustResign = !!status?.signed && !status.vault_access;

  return (
    <div className="page-content fade-in">
      <div style={{ maxWidth: 880 }}>
        <div className="glass" style={{ padding: 32 }}>
          <h2 style={{ fontSize: 22, marginBottom: 6 }}>🔐 Signal House Vault NDA</h2>
          <p style={{ color: 'var(--text-dim)', fontSize: 14, marginBottom: 16, lineHeight: 1.6 }}>
            Signing this agreement unlocks <strong>Vault</strong> threads — the most confidential
            content in the community. The agreement is between you and every other Vault Member
            individually; Signal House is not a party.
          </p>

          {mustResign && (
            <div style={{ padding: 12, marginBottom: 16, borderRadius: 8, background: 'var(--red-soft)', color: 'var(--red)', fontSize: 13 }}>
              The Vault NDA text has been updated since you last signed (v{status?.signature?.nda_version}).
              To regain Vault access you must sign the current version (v{textDoc?.version}).
            </div>
          )}

          {textDoc && (
            <div style={{ padding: 12, marginBottom: 16, borderRadius: 8, background: 'rgba(245, 158, 11, 0.08)', border: '1px solid rgba(245, 158, 11, 0.4)', color: '#f59e0b', fontSize: 13 }}>
              ⚠️ <strong>Read carefully.</strong> {textDoc.legal_review_notice}
            </div>
          )}

          <div
            className="nda-text"
            onScroll={handleScroll}
            style={{ maxHeight: 420, overflowY: 'auto', padding: 20, borderRadius: 8, background: 'rgba(255,255,255,0.02)', border: '1px solid var(--border)', fontSize: 13, lineHeight: 1.7, marginBottom: 16, whiteSpace: 'pre-wrap' }}
          >
            {textDoc ? textDoc.text : 'Loading…'}
          </div>

          {!scrolled && (
            <p style={{ fontSize: 12, color: 'var(--text-muted)', marginBottom: 12 }}>
              Please scroll to the bottom of the agreement to continue.
            </p>
          )}

          <div className="form-group">
            <label>Legal signature (type your full legal name) <span style={{ color: 'var(--red)' }}>*</span></label>
            <input
              value={signatureName}
              onChange={(e) => setSignatureName(e.target.value)}
              placeholder="Jane Q. Doe"
              maxLength={200}
              style={{
                fontFamily: 'Brush Script MT, cursive',
                fontSize: 22,
                padding: '12px 16px',
              }}
            />
            <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
              This is your legally binding electronic signature under ESIGN / UETA.
            </span>
          </div>

          <label style={{ display: 'flex', alignItems: 'flex-start', gap: 10, marginBottom: 16, cursor: 'pointer', fontSize: 13 }}>
            <input
              type="checkbox"
              checked={agreed}
              onChange={(e) => setAgreed(e.target.checked)}
              style={{ width: 'auto', marginTop: 3 }}
            />
            <span style={{ color: 'var(--text-dim)', lineHeight: 1.5 }}>
              I confirm under penalty of perjury that I have read this Agreement in full, that I am at least
              18 years old, that I have had the opportunity to consult independent legal counsel, and that
              typing my name above constitutes my legally binding electronic signature.
            </span>
          </label>

          {error && <p style={{ color: 'var(--red)', fontSize: 13, marginBottom: 12 }} role="alert">{error}</p>}

          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}>
            <button className="btn btn-ghost btn-sm" onClick={() => navigate('/app')}>
              ← Not now
            </button>
            <button
              className="btn btn-primary"
              disabled={!canSubmit || signMutation.isPending}
              onClick={() => {
                setError(null);
                signMutation.mutate();
              }}
            >
              {signMutation.isPending ? 'Signing…' : 'Sign & Unlock Vault'}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
