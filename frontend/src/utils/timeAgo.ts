/**
 * Returns a human-readable relative time string from a date string.
 * Used across thread cards, DM lists, post timestamps, etc.
 */
export function timeAgo(date?: string | null): string {
  if (!date) return '';
  const mins = Math.floor((Date.now() - new Date(date).getTime()) / 60000);
  if (mins < 1) return 'just now';
  if (mins < 60) return `${mins}m ago`;
  if (mins < 1440) return `${Math.floor(mins / 60)}h ago`;
  return `${Math.floor(mins / 1440)}d ago`;
}
