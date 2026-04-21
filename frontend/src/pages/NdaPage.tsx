import { useNavigate } from 'react-router-dom';
import { useState } from 'react';
import { api } from '../api/client';
import { useAuth } from '../context/AuthContext';

export default function NdaPage() {
  const navigate = useNavigate();
  const { refreshUser } = useAuth();
  const [agreed, setAgreed] = useState(false);
  const [scrolledToBottom, setScrolledToBottom] = useState(false);

  const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    if (el.scrollTop + el.clientHeight >= el.scrollHeight - 20) {
      setScrolledToBottom(true);
    }
  };

  const handleSign = async () => {
    await api.signNda();
    await refreshUser();
    navigate('/app');
  };

  return (
    <div className="auth-page landing-bg">
      <div className="auth-card glass fade-in" style={{ maxWidth: 560 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 24 }}>
          <span style={{ color: 'var(--accent)', fontSize: 18 }}>✦</span>
          <span style={{ fontWeight: 600 }}>Signal House</span>
        </div>

        <h2>Non-Disclosure Agreement</h2>
        <p>Signal House is a high-trust environment. Please read and agree to the NDA before entering.</p>

        <div className="nda-text" onScroll={handleScroll}>
          <h4 style={{ marginBottom: 12 }}>SIGNAL HOUSE MUTUAL NON-DISCLOSURE AGREEMENT</h4>
          <p>Version 1.0 — Effective upon digital signature.</p>
          <br />
          <p><strong>1. Purpose.</strong> This Agreement is entered into by the undersigned member ("Member") and Signal House ("House") to protect confidential information shared within the House.</p>
          <br />
          <p><strong>2. Confidential Information.</strong> "Confidential Information" means any non-public information disclosed within Signal House, including but not limited to: business strategies, technical architectures, product plans, financial data, personnel decisions, security vulnerabilities, internal benchmarks, proprietary code, and any information explicitly marked as confidential by a posting member.</p>
          <br />
          <p><strong>3. Obligations.</strong> Member agrees to: (a) hold all Confidential Information in strict confidence; (b) not disclose Confidential Information to any third party without express written consent; (c) not screenshot, copy, or export content from private rooms; (d) use Confidential Information solely for the purpose of collaborative discussion within the House.</p>
          <br />
          <p><strong>4. Vault Rooms.</strong> Content posted in rooms designated as "Vault" carries heightened confidentiality obligations. Disclosure of Vault content constitutes a material breach and may result in immediate removal and legal action.</p>
          <br />
          <p><strong>5. Exceptions.</strong> Confidential Information does not include information that: (a) is or becomes publicly available through no fault of Member; (b) was known to Member prior to disclosure; (c) is independently developed by Member without use of Confidential Information; (d) is disclosed with the prior written consent of the disclosing party.</p>
          <br />
          <p><strong>6. Term.</strong> The confidentiality obligations survive for a period of three (3) years after Member's departure from Signal House.</p>
          <br />
          <p><strong>7. Breach.</strong> Member acknowledges that breach of this Agreement may cause irreparable harm. In the event of breach, House reserves the right to: (a) immediately suspend or terminate membership; (b) notify the sponsor chain; (c) pursue injunctive relief and damages.</p>
          <br />
          <p><strong>8. Acknowledgment.</strong> By signing below, Member acknowledges they have read, understood, and agree to abide by this Agreement.</p>
        </div>

        <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 14, marginBottom: 16, cursor: 'pointer' }}>
          <input type="checkbox" checked={agreed} onChange={e => setAgreed(e.target.checked)}
            style={{ width: 'auto' }} />
          I have read and agree to the Signal House NDA
        </label>

        <button
          className="btn btn-primary"
          style={{ width: '100%', opacity: agreed && scrolledToBottom ? 1 : 0.4 }}
          disabled={!agreed || !scrolledToBottom}
          onClick={handleSign}
        >
          Sign & Enter Signal House
        </button>

        {!scrolledToBottom && (
          <p style={{ textAlign: 'center', fontSize: 12, color: 'var(--text-muted)', marginTop: 8 }}>
            Please scroll to the bottom of the NDA to continue
          </p>
        )}
      </div>
    </div>
  );
}
