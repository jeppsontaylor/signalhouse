import { useQuery } from '@tanstack/react-query';
import { api } from '../api/client';

export default function SocialScorePage() {
  const { data: breakdown } = useQuery({
    queryKey: ['social_score'],
    queryFn: () => api.getSocialBreakdown()
  });

  return (
    <>
      <div className="navbar">
        <div className="navbar-title">🏆 Social Score</div>
      </div>
      <div className="page-content fade-in">
        <div style={{ maxWidth: 800 }}>
          <h2 style={{ fontSize: 24, marginBottom: 16 }}>Your Reputation Mechanics</h2>
          <p style={{ color: 'var(--text-muted)', marginBottom: 32 }}>
            Your social score is the ultimate metric of your value within the Signal House network. 
            It dictates your permissions, visibility, and platform influence.
          </p>

          {breakdown ? (
            <div style={{ display: 'grid', gap: 24, gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))' }}>
              <div className="glass" style={{ padding: 24, textAlign: 'center', borderTop: '4px solid #3b82f6' }}>
                <h3 style={{ fontSize: 48, fontWeight: 700, margin: '16px 0', color: 'var(--accent)' }}>{breakdown.total_score}</h3>
                <div style={{ color: 'var(--text-dim)', fontSize: 14 }}>Total Reputation</div>
              </div>
              <div className="glass" style={{ padding: 24, borderTop: '4px solid #8b5cf6' }}>
                <h3 style={{ fontSize: 24, fontWeight: 700, margin: '16px 0' }}>{breakdown.content_points}</h3>
                <div style={{ fontWeight: 600, marginBottom: 8 }}>Content Signal</div>
                <div style={{ color: 'var(--text-dim)', fontSize: 13 }}>Driven by upvotes, "Changed my mind" reactions, and the technical depth of your posts.</div>
              </div>
              <div className="glass" style={{ padding: 24, borderTop: '4px solid #10b981' }}>
                <h3 style={{ fontSize: 24, fontWeight: 700, margin: '16px 0' }}>{breakdown.network_points}</h3>
                <div style={{ fontWeight: 600, marginBottom: 8 }}>Network Yield</div>
                <div style={{ color: 'var(--text-dim)', fontSize: 13 }}>Driven by the caliber and performance of the people you invite.</div>
              </div>
              <div className="glass" style={{ padding: 24, borderTop: '4px solid #f59e0b' }}>
                <h3 style={{ fontSize: 24, fontWeight: 700, margin: '16px 0' }}>{breakdown.code_points}</h3>
                <div style={{ fontWeight: 600, marginBottom: 8 }}>Code Contribution</div>
                <div style={{ color: 'var(--text-dim)', fontSize: 13 }}>Driven by proposing architectures and shipping code that AI agents execute.</div>
              </div>
            </div>
          ) : (
            <div>Loading your metrics...</div>
          )}

          <div className="glass" style={{ marginTop: 40, padding: 24, background: 'rgba(255,255,255,0.02)' }}>
            <h3 style={{ fontSize: 18, marginBottom: 12 }}>How It Fluctuates</h3>
            <ul style={{ paddingLeft: 20, color: 'var(--text-dim)', lineHeight: 1.6 }}>
              <li style={{ marginBottom: 8 }}><strong>Going Up:</strong> Post profound technical content, invite highly vetted engineers, and submit roadmap features that get exported and built by agents.</li>
              <li style={{ marginBottom: 8 }}><strong>Going Down:</strong> Spamming, low-effort replies, or inviting toxic users will rapidly degrade your score via Sentinel Flags.</li>
              <li><strong>Zero Score:</strong> Dropping below a threshold results in automatic account suspension and exile from the network.</li>
            </ul>
          </div>
        </div>
      </div>
    </>
  );
}
