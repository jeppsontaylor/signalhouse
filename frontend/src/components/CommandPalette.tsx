import { useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { api } from '../api/client';

type Item = {
  /** Stable key. */
  id: string;
  /** Optional emoji or short marker shown as a leading chip. */
  icon?: string;
  /** Primary line displayed in the result row. */
  label: string;
  /** Secondary muted line. */
  hint?: string;
  /** Group name shown above this row when section starts. */
  section: 'Pages' | 'Rooms' | 'Members' | 'Threads';
  /** Where to navigate on Enter / click. */
  to: string;
};

/**
 * ⌘K / Ctrl+K command palette.
 *
 * Opens with Cmd+K (or Ctrl+K on non-Mac). Closes with Esc or background click.
 * Arrow keys move selection, Enter activates. The list is built from three react-query
 * sources (rooms, members, recent commons threads) plus a static "Pages" section so
 * navigation works even when the network is offline.
 *
 * Designed to be mounted once in AppShell.
 */
export function CommandPalette() {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const navigate = useNavigate();

  // Global hotkey listener. Mounted once.
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const isToggleCombo =
        e.key.toLowerCase() === 'k' && (e.metaKey || e.ctrlKey);
      if (isToggleCombo) {
        e.preventDefault();
        setOpen((o) => !o);
        return;
      }
      if (e.key === 'Escape' && open) {
        e.preventDefault();
        setOpen(false);
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [open]);

  // Reset state every time the palette opens. Focus the input on next tick so the browser
  // doesn't fight us for focus during the dialog mount. setState is deferred to a
  // microtask so the React 19 setState-in-effect lint stays quiet.
  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    queueMicrotask(() => {
      if (cancelled) return;
      setQuery('');
      setActiveIdx(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    });
    return () => {
      cancelled = true;
    };
  }, [open]);

  // Data sources. All queries are paused until the palette opens — we don't want
  // /api/users to fire on every page load just because this component is mounted.
  const { data: rooms = [] } = useQuery({
    queryKey: ['rooms'],
    queryFn: () => api.getRooms(),
    enabled: open,
    staleTime: 60_000,
  });
  const { data: members = [] } = useQuery({
    queryKey: ['users', 'newest'],
    queryFn: () => api.getUsers({ limit: 200 }),
    enabled: open,
    staleTime: 60_000,
  });
  const { data: commons = [] } = useQuery({
    queryKey: ['commons'],
    queryFn: () => api.getCommons({ limit: 25 }),
    enabled: open,
    staleTime: 30_000,
  });

  // Build the searchable index. Memoised so we don't re-allocate on every keystroke.
  const items = useMemo<Item[]>(() => {
    const staticPages: Item[] = [
      { id: 'commons', section: 'Pages', icon: '🏠', label: 'Commons', to: '/app' },
      { id: 'dm', section: 'Pages', icon: '💬', label: 'Messages', to: '/app/dm' },
      { id: 'members', section: 'Pages', icon: '👥', label: 'Members directory', to: '/app/members' },
      { id: 'invites', section: 'Pages', icon: '🔗', label: 'Invites', to: '/app/invites' },
      { id: 'tokens', section: 'Pages', icon: '🔑', label: 'API & Agents (tokens)', to: '/app/tokens' },
      { id: 'vault-nda', section: 'Pages', icon: '🔐', label: 'Vault NDA (confidential threads)', to: '/app/vault-nda' },
      { id: 'reputation', section: 'Pages', icon: '🏆', label: 'Reputation', to: '/app/social-score' },
      { id: 'roadmap', section: 'Pages', icon: '🚀', label: 'Product backlog', to: '/app/roadmap' },
      { id: 'settings', section: 'Pages', icon: '⚙️', label: 'Settings', to: '/app/settings' },
    ];

    const roomItems: Item[] = rooms.map((r) => ({
      id: `room-${r.id}`,
      section: 'Rooms',
      icon: r.icon ?? '💬',
      label: r.name,
      hint: r.description,
      to: `/app/rooms/${r.slug}`,
    }));

    const memberItems: Item[] = members.map((u) => ({
      id: `member-${u.id}`,
      section: 'Members',
      icon: '👤',
      label: u.display_name,
      hint: [u.title, u.company].filter(Boolean).join(' · '),
      to: `/app/profile/${u.id}`,
    }));

    const threadItems: Item[] = commons.map((t) => ({
      id: `thread-${t.id}`,
      section: 'Threads',
      icon: '🧵',
      label: t.title,
      hint: `${t.room_name} · ${t.reply_count} replies`,
      to: `/app/threads/${t.id}`,
    }));

    return [...staticPages, ...roomItems, ...threadItems, ...memberItems];
  }, [rooms, members, commons]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    // Tiny scoring: prefix matches outrank substring matches; otherwise stable.
    return items
      .map((it) => {
        const hay = `${it.label} ${it.hint ?? ''}`.toLowerCase();
        const idx = hay.indexOf(q);
        if (idx === -1) return null;
        return { item: it, score: idx };
      })
      .filter((x): x is { item: Item; score: number } => x !== null)
      .sort((a, b) => a.score - b.score)
      .map((x) => x.item)
      .slice(0, 50);
  }, [items, query]);

  // Derive a safe index instead of mutating activeIdx via a side effect — keeps render
  // pure and avoids the React 19 setState-in-effect rule.
  const safeIdx = filtered.length === 0 ? 0 : activeIdx % filtered.length;

  const activate = (item: Item) => {
    navigate(item.to);
    setOpen(false);
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIdx((i) => (filtered.length === 0 ? 0 : (i + 1) % filtered.length));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIdx((i) =>
        filtered.length === 0 ? 0 : (i - 1 + filtered.length) % filtered.length,
      );
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const item = filtered[safeIdx];
      if (item) activate(item);
    }
  };

  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
      onClick={() => setOpen(false)}
      style={{
        position: 'fixed',
        inset: 0,
        background: 'rgba(0,0,0,0.55)',
        display: 'flex',
        alignItems: 'flex-start',
        justifyContent: 'center',
        paddingTop: '12vh',
        zIndex: 500,
      }}
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="glass"
        style={{
          width: '100%',
          maxWidth: 600,
          maxHeight: '70vh',
          display: 'flex',
          flexDirection: 'column',
          overflow: 'hidden',
        }}
      >
        <input
          ref={inputRef}
          type="text"
          placeholder="Jump to a page, room, member, or thread…"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setActiveIdx(0);
          }}
          onKeyDown={onKeyDown}
          aria-label="Command palette search"
          style={{
            border: 'none',
            borderBottom: '1px solid var(--border)',
            borderRadius: 0,
            fontSize: 16,
            padding: '16px 20px',
            background: 'transparent',
          }}
        />
        <div style={{ overflowY: 'auto', flex: 1 }}>
          {filtered.length === 0 ? (
            <div style={{ padding: 32, textAlign: 'center', color: 'var(--text-muted)', fontSize: 14 }}>
              No matches.
            </div>
          ) : (
            <PaletteResults items={filtered} activeIdx={safeIdx} onActivate={activate} />
          )}
        </div>
        <div
          style={{
            padding: '8px 16px',
            borderTop: '1px solid var(--border)',
            fontSize: 11,
            color: 'var(--text-muted)',
            display: 'flex',
            justifyContent: 'space-between',
          }}
        >
          <span>↑↓ to navigate · Enter to open · Esc to close</span>
          <span>{filtered.length} result{filtered.length === 1 ? '' : 's'}</span>
        </div>
      </div>
    </div>
  );
}

function PaletteResults({
  items,
  activeIdx,
  onActivate,
}: {
  items: Item[];
  activeIdx: number;
  onActivate: (item: Item) => void;
}) {
  // Pre-compute (item, isFirstInSection) pairs so render stays pure. Use reduce to
  // thread the "previous section" through the list functionally — React 19 forbids
  // mutating a `let` binding during render (immutability rule).
  const annotated = useMemo(() => {
    return items.reduce<{ item: Item; isFirst: boolean }[]>((acc, it) => {
      const previous = acc.length > 0 ? acc[acc.length - 1].item.section : null;
      acc.push({ item: it, isFirst: it.section !== previous });
      return acc;
    }, []);
  }, [items]);

  return (
    <div>
      {annotated.map(({ item: it, isFirst: showHeader }, idx) => {
        const active = idx === activeIdx;
        return (
          <div key={it.id}>
            {showHeader && (
              <div
                style={{
                  padding: '10px 16px 4px',
                  fontSize: 11,
                  fontWeight: 600,
                  letterSpacing: '0.5px',
                  textTransform: 'uppercase',
                  color: 'var(--text-muted)',
                }}
              >
                {it.section}
              </div>
            )}
            <button
              type="button"
              onClick={() => onActivate(it)}
              onMouseEnter={() => {/* avoid keyboard/mouse fight */}}
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 12,
                width: '100%',
                background: active ? 'var(--accent-soft)' : 'transparent',
                border: 'none',
                borderLeft: active ? '3px solid var(--accent)' : '3px solid transparent',
                color: active ? 'var(--text)' : 'var(--text-dim)',
                cursor: 'pointer',
                textAlign: 'left',
                padding: '10px 16px',
                fontSize: 14,
              }}
            >
              <span style={{ width: 20, fontSize: 16 }}>{it.icon}</span>
              <span style={{ flex: 1, minWidth: 0 }}>
                <div style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {it.label}
                </div>
                {it.hint && (
                  <div
                    style={{
                      fontSize: 12,
                      color: 'var(--text-muted)',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                      whiteSpace: 'nowrap',
                    }}
                  >
                    {it.hint}
                  </div>
                )}
              </span>
            </button>
          </div>
        );
      })}
    </div>
  );
}
