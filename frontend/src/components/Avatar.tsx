import { User2 } from 'lucide-react';

interface AvatarProps {
  url?: string | null;
  size?: number;
}

export function Avatar({ url, size = 16 }: AvatarProps) {
  if (url) {
    return (
      <img
        src={url}
        alt=""
        loading="lazy"
        decoding="async"
        width={size}
        height={size}
        style={{
          width: size,
          height: size,
          borderRadius: '50%',
          objectFit: 'cover'
        }}
      />
    );
  }
  return (
    <div
      style={{
        width: size,
        height: size,
        borderRadius: '50%',
        background: 'var(--bg-elevated)',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        color: 'var(--text-muted)'
      }}
    >
      <User2 size={Math.round(size * 0.6)} />
    </div>
  );
}
