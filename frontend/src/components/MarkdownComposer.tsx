import { useId, useState } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';

interface Props {
  value: string;
  onChange: (next: string) => void;
  placeholder?: string;
  /** Min visible height in px for both write and preview surfaces. Defaults to 120. */
  minHeight?: number;
  /** Wired to the textarea so callers can implement keyboard shortcuts (e.g. ⌘+Enter). */
  onKeyDown?: (e: React.KeyboardEvent<HTMLTextAreaElement>) => void;
  /** Optional autofocus on mount (used when a "Reply" form opens inline). */
  autoFocus?: boolean;
}

/**
 * Two-tab composer: Write / Preview, using react-markdown + GFM.
 *
 * Keeps state local to the component (which tab is active). The actual content lives in the
 * caller's state via `value`/`onChange`, which makes it trivial to combine with useMutation
 * loading states and "Reply"/"Post" buttons rendered next to the composer.
 */
export function MarkdownComposer({
  value,
  onChange,
  placeholder,
  minHeight = 120,
  onKeyDown,
  autoFocus,
}: Props) {
  const [tab, setTab] = useState<'write' | 'preview'>('write');
  // Stable id for aria-controls / aria-labelledby pairing across the two surfaces.
  const previewId = useId();
  const writeId = useId();

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      <div role="tablist" aria-label="Composer mode" style={{ display: 'flex', gap: 4 }}>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'write'}
          aria-controls={writeId}
          onClick={() => setTab('write')}
          style={tabStyle(tab === 'write')}
        >
          Write
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'preview'}
          aria-controls={previewId}
          onClick={() => setTab('preview')}
          style={tabStyle(tab === 'preview')}
        >
          Preview
        </button>
        <span style={{ marginLeft: 'auto', fontSize: 11, color: 'var(--text-muted)' }}>
          Markdown · GFM
        </span>
      </div>

      {tab === 'write' ? (
        <textarea
          id={writeId}
          role="tabpanel"
          aria-label="Write tab"
          placeholder={placeholder}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={onKeyDown}
          autoFocus={autoFocus}
          style={{ minHeight }}
        />
      ) : (
        <div
          id={previewId}
          role="tabpanel"
          aria-label="Preview tab"
          className="post-body"
          style={{
            minHeight,
            padding: 12,
            border: '1px solid var(--border)',
            borderRadius: 8,
            background: 'rgba(255,255,255,0.02)',
          }}
        >
          {value.trim() ? (
            <ReactMarkdown remarkPlugins={[remarkGfm]}>{value}</ReactMarkdown>
          ) : (
            <p style={{ color: 'var(--text-muted)', fontSize: 13 }}>
              Nothing to preview yet — write something on the left.
            </p>
          )}
        </div>
      )}
    </div>
  );
}

function tabStyle(active: boolean): React.CSSProperties {
  return {
    background: active ? 'var(--accent-soft)' : 'transparent',
    color: active ? 'var(--accent)' : 'var(--text-dim)',
    border: '1px solid var(--border)',
    borderRadius: 6,
    padding: '4px 12px',
    fontSize: 12,
    fontWeight: active ? 600 : 400,
    cursor: 'pointer',
  };
}
