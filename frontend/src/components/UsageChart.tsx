import { useMemo } from 'react';
import { useQuery } from '@tanstack/react-query';
import { api } from '../api/client';
import { timeAgo } from '../utils/timeAgo';

interface Props {
  tokenId: string;
}

/**
 * Per-token usage view. Two pieces:
 *   1. A 24-hour sparkline of total requests per hour (handcrafted SVG — no chart dep).
 *   2. A "top endpoints" table aggregating the same buckets by endpoint string.
 *
 * Polls every 30 seconds while the row is expanded so the user can watch a chatty
 * agent's pattern in near-real-time.
 */
export function UsageChart({ tokenId }: Props) {
  const { data, isLoading } = useQuery({
    queryKey: ['token_usage', tokenId],
    queryFn: () => api.tokenUsage(tokenId, 24),
    refetchInterval: 30_000,
    staleTime: 15_000,
  });

  // Aggregate raw buckets two ways: by hour (for the sparkline) and by endpoint
  // (for the top-N table). Memoised so we don't recompute on every render.
  const { byHour, byEndpoint, total } = useMemo(() => {
    const empty = { byHour: new Map<string, number>(), byEndpoint: new Map<string, number>(), total: 0 };
    if (!data) return empty;

    const byHour = new Map<string, number>();
    const byEndpoint = new Map<string, number>();
    let total = 0;
    for (const b of data.buckets) {
      byHour.set(b.hour, (byHour.get(b.hour) ?? 0) + b.count);
      byEndpoint.set(b.endpoint, (byEndpoint.get(b.endpoint) ?? 0) + b.count);
      total += b.count;
    }
    return { byHour, byEndpoint, total };
  }, [data]);

  const sparklineHours = useMemo(() => buildHourTimeline(byHour, 24), [byHour]);

  if (isLoading) {
    return (
      <div style={{ padding: 12, color: 'var(--text-muted)', fontSize: 12 }}>
        Loading usage…
      </div>
    );
  }

  if (total === 0) {
    return (
      <div style={{ padding: 12, color: 'var(--text-muted)', fontSize: 12 }}>
        No requests in the last 24 hours.
      </div>
    );
  }

  const maxBar = Math.max(...sparklineHours.map((h) => h.count), 1);

  return (
    <div style={{ padding: 12, background: 'rgba(255,255,255,0.02)', borderRadius: 6 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', marginBottom: 8 }}>
        <strong style={{ fontSize: 13 }}>Last 24 hours</strong>
        <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>
          {total.toLocaleString()} request{total === 1 ? '' : 's'}
        </span>
      </div>

      {/* Sparkline. 240px wide × 50px tall, one bar per hour with 8px gap. */}
      <Sparkline hours={sparklineHours} maxBar={maxBar} />

      <div style={{ marginTop: 12 }}>
        <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 6 }}>Top endpoints</div>
        <TopEndpointsTable byEndpoint={byEndpoint} total={total} />
      </div>

      {data && data.buckets.length > 0 && (
        <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 8 }}>
          Last call: {timeAgo(data.buckets[0].last_seen)}
        </div>
      )}
    </div>
  );
}

interface HourSlot {
  /** ISO timestamp at the start of the hour. */
  hour: string;
  /** Display label, like "14:00". */
  label: string;
  count: number;
}

/** Build a contiguous list of N hours ending at the current hour, filling gaps with zeros. */
function buildHourTimeline(byHour: Map<string, number>, hours: number): HourSlot[] {
  const slots: HourSlot[] = [];
  const now = new Date();
  // Snap to the start of this hour so labels align with what the server bucketed.
  now.setUTCMinutes(0, 0, 0);
  for (let i = hours - 1; i >= 0; i--) {
    const t = new Date(now.getTime() - i * 3600_000);
    const iso = t.toISOString();
    const label = `${t.getHours().toString().padStart(2, '0')}:00`;
    slots.push({ hour: iso, label, count: byHour.get(iso) ?? 0 });
  }
  return slots;
}

function Sparkline({ hours, maxBar }: { hours: HourSlot[]; maxBar: number }) {
  // Layout: 24 bars across 240px = 10px per slot. 6px bar + 4px gap. 50px tall.
  const slotW = 10;
  const barW = 6;
  const height = 50;
  const width = hours.length * slotW;

  return (
    <svg
      role="img"
      aria-label="Requests per hour, last 24 hours"
      width={width}
      height={height + 16}
      viewBox={`0 0 ${width} ${height + 16}`}
      style={{ display: 'block' }}
    >
      {hours.map((h, idx) => {
        const ratio = h.count / maxBar;
        const barH = Math.max(ratio * height, h.count > 0 ? 2 : 0);
        const x = idx * slotW;
        const y = height - barH;
        const fill = h.count > 0 ? 'var(--accent)' : 'rgba(255,255,255,0.08)';
        return (
          <g key={h.hour}>
            <rect
              x={x}
              y={y}
              width={barW}
              height={barH || 2}
              fill={fill}
              rx={1}
            >
              <title>{`${h.label}: ${h.count} req`}</title>
            </rect>
            {/* Hour tick every 6h so labels don't crowd. */}
            {idx % 6 === 0 && (
              <text
                x={x}
                y={height + 12}
                fontSize="9"
                fill="var(--text-muted)"
                textAnchor="start"
              >
                {h.label}
              </text>
            )}
          </g>
        );
      })}
    </svg>
  );
}

function TopEndpointsTable({
  byEndpoint,
  total,
}: {
  byEndpoint: Map<string, number>;
  total: number;
}) {
  const rows = Array.from(byEndpoint.entries())
    .sort((a, b) => b[1] - a[1])
    .slice(0, 5);

  return (
    <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
      <thead>
        <tr style={{ color: 'var(--text-muted)', fontWeight: 500 }}>
          <th style={{ textAlign: 'left', padding: '4px 0' }}>Endpoint</th>
          <th style={{ textAlign: 'right', padding: '4px 0', width: 80 }}>Requests</th>
          <th style={{ textAlign: 'right', padding: '4px 0', width: 60 }}>%</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(([endpoint, count]) => {
          const pct = ((count / total) * 100).toFixed(1);
          return (
            <tr key={endpoint} style={{ borderTop: '1px solid var(--border)' }}>
              <td style={{ padding: '6px 0', fontFamily: 'monospace', fontSize: 11 }}>
                {endpoint}
              </td>
              <td style={{ padding: '6px 0', textAlign: 'right' }}>{count}</td>
              <td style={{ padding: '6px 0', textAlign: 'right', color: 'var(--text-muted)' }}>
                {pct}%
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
