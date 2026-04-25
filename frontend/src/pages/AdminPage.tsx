import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import { useAuth } from '../context/auth';
import { SyntheticBadge } from '../components/SyntheticBadge';

export default function AdminPage() {
  const { user } = useAuth();
  const queryClient = useQueryClient();

  const isAdmin = user?.role === 'steward';

  const { data: users = [] } = useQuery({
    queryKey: ['admin_users'],
    // Explicit higher page size — the admin Sentinel hub needs to see suspended/at-risk users
    // anywhere in the list, not just the lowest-rep 100. Server caps at 500.
    queryFn: () => api.adminListUsers({ limit: 500 }),
    enabled: isAdmin,
  });

  const suspendMutation = useMutation({
    mutationFn: (id: string) => api.adminSuspendUser(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['admin_users'] })
  });

  const restoreMutation = useMutation({
    mutationFn: (id: string) => api.adminRestoreUser(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['admin_users'] })
  });

  const resetPasswordMutation = useMutation({
    mutationFn: ({ id, password }: { id: string; password: string }) =>
      api.adminResetPassword(id, password),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['admin_users'] }),
  });

  const handleSuspend = (id: string) => suspendMutation.mutate(id);
  const handleRestore = (id: string) => restoreMutation.mutate(id);
  const handleResetPassword = (id: string, displayName: string) => {
    const p = prompt(
      `Enter a new password for ${displayName} (min 8, max 128 chars). Deliver it to them securely — this is the only time you'll see it.`,
    );
    if (!p) return;
    if (p.length < 8) {
      alert('Password must be at least 8 characters.');
      return;
    }
    resetPasswordMutation.mutate({ id, password: p }, {
      onSuccess: () => alert(`Password reset. Tell ${displayName} their new password.`),
      onError: () => alert('Reset failed.'),
    });
  };

  if (!isAdmin) {
    return <div className="page-content"><p>Access Denied. Sentinel privileges required.</p></div>;
  }

  return (
    <div className="page-content fade-in" style={{ padding: '0 20px' }}>
      <h2 style={{ fontSize: 24, fontWeight: 600, marginBottom: 20 }}>Sentinel Hub (Admin)</h2>
      <p style={{ color: 'var(--text-dim)', marginBottom: 20 }}>
        Manage platform integrity, review flagged accounts, and enforce House policies.
      </p>

      <SyntheticToggle />

      <div style={{ background: 'var(--bg-mid)', borderRadius: 12, border: '1px solid var(--border)' }}>
        {users.map(u => (
          <div key={u.id} style={{
            display: 'flex', alignItems: 'center', justifyContent: 'space-between',
            padding: 16, borderBottom: '1px solid var(--border)'
          }}>
            <div>
              <div style={{ fontWeight: 500, display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                <span>{u.display_name}</span>
                <SyntheticBadge isSynthetic={u.is_synthetic} />
                <span style={{ color: 'var(--text-dim)', fontSize: 13 }}>({u.linkedin_id})</span>
              </div>
              <div style={{ color: 'var(--text-dim)', fontSize: 13, marginTop: 4 }}>
                Status: <strong style={{ color: u.status === 'suspended' ? 'var(--error)' : 'var(--success)' }}>{u.status}</strong> · Reputation: <strong>{u.reputation_score}</strong>
              </div>
            </div>
            <div style={{ display: 'flex', gap: 8 }}>
              <button
                onClick={() => handleResetPassword(u.id, u.display_name)}
                style={{ background: 'var(--bg-hover)', color: 'var(--text-dim)', border: '1px solid var(--border)', padding: '6px 12px', borderRadius: 6, cursor: 'pointer' }}
                title="Reset password and clear lockout"
              >
                🔑 Reset PW
              </button>
              {u.status === 'active' ? (
                <button
                  onClick={() => handleSuspend(u.id)}
                  style={{ background: 'var(--bg-hover)', color: 'var(--error)', border: '1px solid var(--border)', padding: '6px 12px', borderRadius: 6, cursor: 'pointer' }}
                >
                  Suspend
                </button>
              ) : (
                <button
                  onClick={() => handleRestore(u.id)}
                  style={{ background: 'var(--bg-hover)', color: 'var(--success)', border: '1px solid var(--border)', padding: '6px 12px', borderRadius: 6, cursor: 'pointer' }}
                >
                  Restore
                </button>
              )}
            </div>
          </div>
        ))}
        {users.length === 0 && (
          <div style={{ padding: 20, textAlign: 'center', color: 'var(--text-dim)' }}>
            No users found or loading...
          </div>
        )}
      </div>
    </div>
  );
}

/**
 * Steward-only toggle that controls whether synthetic (test) accounts are visible to
 * everyone. Optimistic update with rollback on error so the UI feels responsive
 * even though the underlying setting is server-side global state.
 */
function SyntheticToggle() {
  const queryClient = useQueryClient();
  const { data: settings } = useQuery({
    queryKey: ['public_settings'],
    queryFn: () => api.publicSettings(),
    staleTime: 30_000,
  });
  const visible = settings?.synthetic_visible ?? true;

  const mutation = useMutation({
    mutationFn: (next: boolean) => api.adminUpdateSetting('synthetic_accounts_visible', next),
    onMutate: async (next) => {
      await queryClient.cancelQueries({ queryKey: ['public_settings'] });
      const previous = queryClient.getQueryData(['public_settings']);
      queryClient.setQueryData(['public_settings'], { synthetic_visible: next });
      return { previous };
    },
    onError: (_e, _v, ctx) => {
      if (ctx?.previous) queryClient.setQueryData(['public_settings'], ctx.previous);
      alert('Toggle failed. The setting was not changed.');
    },
    onSettled: () => {
      // Re-fetch every list affected by the toggle.
      queryClient.invalidateQueries({ queryKey: ['public_settings'] });
      queryClient.invalidateQueries({ queryKey: ['commons'] });
      queryClient.invalidateQueries({ queryKey: ['threads'] });
      queryClient.invalidateQueries({ queryKey: ['users'] });
      queryClient.invalidateQueries({ queryKey: ['admin_users'] });
    },
  });

  return (
    <div
      style={{
        background: 'var(--bg-mid)',
        border: '1px solid var(--border)',
        borderRadius: 12,
        padding: 16,
        marginBottom: 20,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 16,
      }}
    >
      <div>
        <div style={{ fontWeight: 600, fontSize: 15, marginBottom: 4, display: 'flex', alignItems: 'center', gap: 8 }}>
          <span>🤖 Synthetic accounts</span>
          <SyntheticBadge isSynthetic={true} />
        </div>
        <div style={{ color: 'var(--text-dim)', fontSize: 13, lineHeight: 1.5 }}>
          When <strong>OFF</strong>, every list endpoint hides threads, posts, members, and DMs whose author is a
          synthetic test account — invisible to all users including stewards. When <strong>ON</strong>, synthetic content is shown but
          carries an unmissable orange 🤖 FAKE chip. Default: ON.
        </div>
      </div>
      <button
        onClick={() => mutation.mutate(!visible)}
        disabled={mutation.isPending}
        aria-pressed={visible}
        style={{
          minWidth: 110,
          padding: '8px 16px',
          borderRadius: 6,
          border: '1px solid var(--border)',
          background: visible ? 'rgba(74, 222, 128, 0.15)' : 'rgba(240, 96, 96, 0.15)',
          color: visible ? 'var(--green)' : 'var(--red)',
          fontWeight: 600,
          cursor: 'pointer',
        }}
      >
        {mutation.isPending ? '…' : visible ? '✓ Visible' : '✗ Hidden'}
      </button>
    </div>
  );
}
