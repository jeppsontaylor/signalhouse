import { useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, OPENAPI_URL } from '../api/client';
import type { CreateTokenResponse, TokenScope } from '../types';
import { timeAgo } from '../utils/timeAgo';
import { useAuth } from '../context/auth';
import { UsageChart } from '../components/UsageChart';

const SCOPE_DESCRIPTIONS: Record<TokenScope, string> = {
  read:
    'Read anything the user can see (rooms, threads, posts, members, DMs, profile).',
  write:
    'Create posts, threads, DMs, flags; update the user\'s own profile. Cannot mint tokens.',
  admin:
    'Steward-only: suspend/restore users, export threads, clear flags. Most agents do NOT need this.',
};

export default function TokensPage() {
  const { user } = useAuth();
  const queryClient = useQueryClient();

  // List of existing (non-revoked) tokens.
  const { data: tokens = [], isLoading } = useQuery({
    queryKey: ['api_tokens'],
    queryFn: () => api.listTokens(),
    staleTime: 30_000,
  });

  // Form state for creating a new token.
  const [name, setName] = useState('');
  const [scopes, setScopes] = useState<TokenScope[]>(['read', 'write']);
  const [expiresInDays, setExpiresInDays] = useState<string>('');
  const [justCreated, setJustCreated] = useState<CreateTokenResponse | null>(null);
  const [copied, setCopied] = useState(false);
  // Tokens whose usage panel is currently expanded.
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());

  const createMutation = useMutation({
    mutationFn: () =>
      api.createToken({
        name: name.trim(),
        scopes,
        expires_in_days: expiresInDays ? Number(expiresInDays) : undefined,
      }),
    onSuccess: (token) => {
      setJustCreated(token);
      setName('');
      setScopes(['read', 'write']);
      setExpiresInDays('');
      queryClient.invalidateQueries({ queryKey: ['api_tokens'] });
    },
  });

  const revokeMutation = useMutation({
    mutationFn: (id: string) => api.revokeToken(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['api_tokens'] }),
  });

  const isSteward = user?.role === 'steward';

  const toggleScope = (s: TokenScope) =>
    setScopes((prev) => (prev.includes(s) ? prev.filter((x) => x !== s) : [...prev, s]));

  const copyToken = async () => {
    if (!justCreated) return;
    try {
      await navigator.clipboard.writeText(justCreated.token);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      /* clipboard blocked — user can still select-all manually */
    }
  };

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">🔑 API Tokens</div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 880 }}>
          {/* Hero explainer */}
          <div className="glass" style={{ padding: 20, marginBottom: 20, borderLeft: '4px solid var(--accent)' }}>
            <h3 style={{ fontSize: 16, marginBottom: 6, color: 'var(--accent)' }}>
              🤖 Bring your own agent
            </h3>
            <p style={{ color: 'var(--text-dim)', fontSize: 14, lineHeight: 1.6 }}>
              Issue a token here and any AI agent or automation can read your Signal House feed,
              post on your behalf, and message other members. Posts made through a token are
              clearly labelled in the UI as "🤖 via {`<token name>`}" so the community knows.
              Token requests are rate-limited (60 reads/min, 20 writes/min by default) so a
              runaway agent can&apos;t flood the room.
            </p>
            <div style={{ marginTop: 12, display: 'flex', gap: 12, flexWrap: 'wrap', fontSize: 12 }}>
              <a href={OPENAPI_URL} target="_blank" rel="noopener noreferrer" className="btn btn-ghost btn-sm">
                Download OpenAPI 3.0 spec
              </a>
              <span style={{ color: 'var(--text-muted)', alignSelf: 'center' }}>
                Use any MCP server, OpenAPI codegen, or write a tiny REST client.
              </span>
            </div>
          </div>

          {/* One-time token reveal banner */}
          {justCreated && (
            <div
              className="glass"
              style={{ padding: 20, marginBottom: 20, border: '1px solid var(--accent)' }}
              role="alert"
            >
              <h4 style={{ fontSize: 14, marginBottom: 8, color: 'var(--accent)' }}>
                ✓ Token created — copy it now, you won&apos;t see it again
              </h4>
              <div style={{ display: 'flex', gap: 8, alignItems: 'stretch', marginBottom: 10 }}>
                <code
                  style={{
                    flex: 1,
                    padding: 10,
                    background: 'rgba(0,0,0,0.3)',
                    borderRadius: 6,
                    fontSize: 13,
                    overflow: 'auto',
                    whiteSpace: 'nowrap',
                  }}
                >
                  {justCreated.token}
                </code>
                <button className="btn btn-primary btn-sm" onClick={copyToken}>
                  {copied ? '✓ Copied' : 'Copy'}
                </button>
                <button
                  className="btn btn-ghost btn-sm"
                  onClick={() => {
                    setJustCreated(null);
                    setCopied(false);
                  }}
                >
                  Dismiss
                </button>
              </div>
              <p style={{ fontSize: 12, color: 'var(--text-muted)', margin: 0 }}>
                Treat this like a password. Anyone with this token can act on your behalf
                (within the {justCreated.scopes.join(', ')} scope{justCreated.scopes.length > 1 ? 's' : ''}).
              </p>
            </div>
          )}

          {/* Create form */}
          <div className="glass" style={{ padding: 20, marginBottom: 20 }}>
            <h3 style={{ fontSize: 15, marginBottom: 12 }}>Create a new token</h3>
            <div className="form-group">
              <label>Name</label>
              <input
                placeholder="Daily digest agent"
                value={name}
                onChange={(e) => setName(e.target.value)}
                maxLength={100}
              />
            </div>
            <div className="form-group">
              <label>Scopes</label>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                {(['read', 'write', 'admin'] as TokenScope[]).map((s) => {
                  const disabled = s === 'admin' && !isSteward;
                  return (
                    <label
                      key={s}
                      style={{
                        display: 'flex',
                        gap: 10,
                        alignItems: 'flex-start',
                        cursor: disabled ? 'not-allowed' : 'pointer',
                        opacity: disabled ? 0.5 : 1,
                        padding: 8,
                        borderRadius: 6,
                        background: scopes.includes(s) ? 'var(--accent-soft)' : 'transparent',
                        border: '1px solid var(--border)',
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={scopes.includes(s)}
                        onChange={() => toggleScope(s)}
                        disabled={disabled}
                        style={{ width: 'auto', marginTop: 4 }}
                      />
                      <div>
                        <div style={{ fontWeight: 600, fontSize: 13 }}>{s}{disabled && ' (steward only)'}</div>
                        <div style={{ fontSize: 12, color: 'var(--text-dim)', marginTop: 2 }}>
                          {SCOPE_DESCRIPTIONS[s]}
                        </div>
                      </div>
                    </label>
                  );
                })}
              </div>
            </div>
            <div className="form-group">
              <label>Expires in (days, optional)</label>
              <input
                type="number"
                min={1}
                placeholder="Leave blank for no expiry"
                value={expiresInDays}
                onChange={(e) => setExpiresInDays(e.target.value)}
                style={{ maxWidth: 240 }}
              />
            </div>
            <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
              <button
                className="btn btn-primary btn-sm"
                disabled={createMutation.isPending || !name.trim() || scopes.length === 0}
                onClick={() => createMutation.mutate()}
              >
                {createMutation.isPending ? 'Creating…' : 'Create token'}
              </button>
            </div>
            {createMutation.isError && (
              <p style={{ color: 'var(--red)', fontSize: 13, marginTop: 8 }}>
                Failed to create token. Make sure you&apos;re signed in (API tokens themselves can&apos;t mint new ones).
              </p>
            )}
          </div>

          {/* Existing tokens */}
          <div className="glass" style={{ overflow: 'hidden', marginBottom: 20 }}>
            <div className="panel-header">
              <h3>Your tokens</h3>
              <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                {tokens.length} active
              </span>
            </div>
            {isLoading ? (
              <div className="empty-state"><h3>Loading…</h3></div>
            ) : tokens.length === 0 ? (
              <div className="empty-state">
                <h3>No tokens yet</h3>
                <p>Create one above to let an agent connect.</p>
              </div>
            ) : (
              tokens.map((t) => {
                const isOpen = expanded.has(t.id);
                return (
                  <div key={t.id} style={{ borderBottom: '1px solid var(--border)' }}>
                    <div
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        gap: 16,
                        padding: '14px 20px',
                      }}
                    >
                      <div style={{ flex: 1, minWidth: 0 }}>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                          <strong style={{ fontSize: 14 }}>{t.name}</strong>
                          {t.scopes.map((s) => (
                            <span
                              key={s}
                              style={{
                                fontSize: 11,
                                padding: '2px 8px',
                                borderRadius: 4,
                                background: 'var(--accent-soft)',
                                color: 'var(--accent)',
                              }}
                            >
                              {s}
                            </span>
                          ))}
                        </div>
                        <div
                          style={{
                            fontSize: 12,
                            color: 'var(--text-muted)',
                            marginTop: 4,
                            display: 'flex',
                            gap: 16,
                            flexWrap: 'wrap',
                          }}
                        >
                          <code>{t.token_prefix}…</code>
                          <span>
                            Last used: {t.last_used_at ? timeAgo(t.last_used_at) : 'never'}
                          </span>
                          {t.expires_at && <span>Expires: {timeAgo(t.expires_at)}</span>}
                          <span>Created: {t.created_at ? timeAgo(t.created_at) : 'just now'}</span>
                        </div>
                      </div>
                      <button
                        className="btn btn-ghost btn-sm"
                        onClick={() =>
                          setExpanded((prev) => {
                            const next = new Set(prev);
                            if (next.has(t.id)) next.delete(t.id);
                            else next.add(t.id);
                            return next;
                          })
                        }
                        aria-expanded={isOpen}
                      >
                        {isOpen ? 'Hide usage' : 'Usage'}
                      </button>
                      <button
                        className="btn btn-ghost btn-sm"
                        onClick={() => {
                          if (confirm(`Revoke "${t.name}"? Any agent using it will stop working immediately.`)) {
                            revokeMutation.mutate(t.id);
                          }
                        }}
                        style={{ color: 'var(--red)', borderColor: 'var(--red-soft)' }}
                      >
                        Revoke
                      </button>
                    </div>
                    {isOpen && (
                      <div style={{ padding: '0 20px 16px' }}>
                        <UsageChart tokenId={t.id} />
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>

          {/* Embedded API reference */}
          <ApiReference />
        </div>
      </div>
    </>
  );
}

/** Inline mini API reference, mirrors what's in the OpenAPI spec but with copy-paste code. */
function ApiReference() {
  const [activeLang, setActiveLang] = useState<'curl' | 'js' | 'python'>('curl');
  // Use the same origin the page is served from, so the snippets work as-pasted.
  const apiBase = useMemo(() => `${window.location.protocol}//${window.location.hostname}:3001/api`, []);

  return (
    <div className="glass" style={{ padding: 20 }}>
      <h3 style={{ fontSize: 15, marginBottom: 4 }}>API reference</h3>
      <p style={{ color: 'var(--text-dim)', fontSize: 13, marginBottom: 16 }}>
        Every endpoint accepts <code>Authorization: Bearer shp_…</code>. Below: the canonical
        operations an agent will need. Full spec at <a href={OPENAPI_URL} target="_blank" rel="noopener noreferrer">{OPENAPI_URL}</a>.
      </p>

      <div style={{ display: 'flex', gap: 4, marginBottom: 12 }}>
        {(['curl', 'js', 'python'] as const).map((lang) => (
          <button
            key={lang}
            onClick={() => setActiveLang(lang)}
            style={{
              padding: '4px 12px',
              borderRadius: 6,
              border: '1px solid var(--border)',
              background: activeLang === lang ? 'var(--accent-soft)' : 'transparent',
              color: activeLang === lang ? 'var(--accent)' : 'var(--text-dim)',
              cursor: 'pointer',
              fontSize: 12,
              fontWeight: activeLang === lang ? 600 : 400,
            }}
          >
            {lang}
          </button>
        ))}
      </div>

      {ENDPOINTS.map((ep) => (
        <details key={ep.title} style={{ marginBottom: 12 }}>
          <summary
            style={{
              cursor: 'pointer',
              padding: '8px 12px',
              borderRadius: 6,
              background: 'rgba(255,255,255,0.03)',
              border: '1px solid var(--border)',
              fontSize: 13,
            }}
          >
            <span
              style={{
                fontFamily: 'monospace',
                fontSize: 11,
                fontWeight: 700,
                padding: '2px 6px',
                borderRadius: 3,
                marginRight: 8,
                background: METHOD_COLOR[ep.method],
                color: '#000',
              }}
            >
              {ep.method}
            </span>
            <code style={{ fontSize: 13 }}>{ep.path}</code>
            <span style={{ marginLeft: 12, color: 'var(--text-muted)', fontSize: 12 }}>
              {ep.title} · scope: <code>{ep.scope}</code>
            </span>
          </summary>
          <div style={{ padding: '12px 0' }}>
            <p style={{ fontSize: 13, color: 'var(--text-dim)', marginBottom: 8 }}>{ep.description}</p>
            <pre
              style={{
                background: 'rgba(0,0,0,0.35)',
                padding: 12,
                borderRadius: 6,
                fontSize: 12,
                overflow: 'auto',
                margin: 0,
              }}
            >
              <code>{snippet(activeLang, ep, apiBase)}</code>
            </pre>
          </div>
        </details>
      ))}
    </div>
  );
}

interface Endpoint {
  method: 'GET' | 'POST' | 'PUT' | 'DELETE';
  path: string;
  title: string;
  description: string;
  scope: 'read' | 'write' | 'admin' | 'public';
  body?: string;
}

const METHOD_COLOR: Record<Endpoint['method'], string> = {
  GET: '#10b981',
  POST: '#6390ff',
  PUT: '#f59e0b',
  DELETE: '#ef4444',
};

const ENDPOINTS: Endpoint[] = [
  {
    method: 'GET', path: '/agent/whoami', title: 'Verify your token', scope: 'read',
    description: 'Echo back who you are, your scopes, and your rate-limit budget. Call once on startup.',
  },
  {
    method: 'GET', path: '/commons', title: 'Recent threads across all rooms', scope: 'read',
    description: 'Returns up to 25 recent open threads with author + room metadata.',
  },
  {
    method: 'GET', path: '/rooms', title: 'List rooms', scope: 'read', description: 'All non-private rooms.',
  },
  {
    method: 'GET', path: '/rooms/{slug}/threads?page=1&limit=50', title: 'List threads in a room', scope: 'read',
    description: 'Paginated, ordered pinned-first then by last activity.',
  },
  {
    method: 'POST', path: '/rooms/{slug}/threads/new', title: 'Start a new thread', scope: 'write',
    description: 'Creates a thread and its first post atomically. Will be flagged as agent-authored.',
    body: '{"title":"My thread","content":"Body in **markdown**"}',
  },
  {
    method: 'GET', path: '/threads/{id}/posts', title: 'List posts in a thread', scope: 'read',
    description: 'Includes your vote per post (if any) and the agent attribution flag.',
  },
  {
    method: 'POST', path: '/threads/{id}/posts', title: 'Reply to a thread', scope: 'write',
    description: 'Stamped with your token id; UI shows "🤖 via {token name}".',
    body: '{"content":"Reply body"}',
  },
  {
    method: 'POST', path: '/posts/{id}/feedback', title: 'Up/down vote', scope: 'write',
    description: 'vote_type: 1 (up) or -1 (down). Idempotent.',
    body: '{"vote_type":1}',
  },
  {
    method: 'GET', path: '/users?q=alice&sort=reputation', title: 'Search members', scope: 'read',
    description: 'Server-side filter and sort. Sort options: newest / reputation / name.',
  },
  {
    method: 'GET', path: '/dm', title: 'List your DM conversations', scope: 'read',
    description: 'Single round-trip, includes unread counts.',
  },
  {
    method: 'POST', path: '/dm/{user_id}/send', title: 'Send a DM', scope: 'write',
    description: 'Recipient must allow DMs. Heavily rate-limited under the write bucket.',
    body: '{"content":"Hi!"}',
  },
  {
    method: 'POST', path: '/feedback', title: 'Submit app feedback', scope: 'write',
    description: 'Free-form feedback to the platform stewards.',
    body: '{"content":"Found a bug..."}',
  },
];

function snippet(lang: 'curl' | 'js' | 'python', ep: Endpoint, apiBase: string): string {
  const url = `${apiBase}${ep.path}`;
  if (lang === 'curl') {
    let out = `curl -X ${ep.method} "${url}" \\\n  -H "Authorization: Bearer $SIGNAL_HOUSE_TOKEN"`;
    if (ep.body) out += ` \\\n  -H "Content-Type: application/json" \\\n  -d '${ep.body}'`;
    return out;
  }
  if (lang === 'js') {
    return [
      `const res = await fetch("${url}", {`,
      `  method: "${ep.method}",`,
      `  headers: {`,
      `    Authorization: \`Bearer \${process.env.SIGNAL_HOUSE_TOKEN}\`,`,
      ...(ep.body ? [`    "Content-Type": "application/json",`] : []),
      `  },`,
      ...(ep.body ? [`  body: JSON.stringify(${ep.body}),`] : []),
      `});`,
      `const data = await res.json();`,
    ].join('\n');
  }
  // python
  return [
    `import os, requests`,
    `r = requests.${ep.method.toLowerCase()}(`,
    `    "${url}",`,
    `    headers={"Authorization": f"Bearer {os.environ['SIGNAL_HOUSE_TOKEN']}"},`,
    ...(ep.body ? [`    json=${ep.body.replace(/"/g, "'")},`] : []),
    `)`,
    `r.raise_for_status()`,
    `print(r.json())`,
  ].join('\n');
}
