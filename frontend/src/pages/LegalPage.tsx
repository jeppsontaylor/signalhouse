import { Link } from 'react-router-dom';

/**
 * Two stub pages: /privacy and /terms.
 *
 * The text below is INTENTIONALLY a placeholder. Operators must replace
 * each section with text reviewed by their counsel before onboarding
 * real users — this is a hard prerequisite called out in
 * `LAUNCH_CHECKLIST.md` blocker #13. The structure follows the typical
 * sections required for an EU-facing service (GDPR-aligned), so most
 * operators only need to fill in the per-clause text without rearranging.
 *
 * The pages are public — unauthenticated visitors must be able to read
 * them before signing up. They are intentionally simple (no fancy MD
 * rendering) so a non-engineer can edit the strings directly.
 */

const PLACEHOLDER_NOTICE = (
  <div
    role="alert"
    style={{
      padding: '12px 16px',
      borderRadius: 8,
      border: '1px solid var(--red, #f87171)',
      background: 'rgba(248,113,113,0.08)',
      color: 'var(--text)',
      marginBottom: 24,
      fontSize: 14,
    }}
  >
    <strong>Placeholder text.</strong> The content below is a structural
    template only. Operators must replace every section with text
    reviewed by counsel before onboarding real users. See{' '}
    <code>LAUNCH_CHECKLIST.md</code> blocker #13.
  </div>
);

function LegalLayout({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div style={{ minHeight: '100vh', background: 'var(--bg)', color: 'var(--text)' }}>
      <header style={{ padding: '24px 32px', borderBottom: '1px solid var(--border, #2a3142)' }}>
        <Link to="/" style={{ color: 'var(--text-dim)', textDecoration: 'none' }}>
          ← Back to Signal House
        </Link>
      </header>
      <main
        style={{
          maxWidth: 720,
          margin: '0 auto',
          padding: '32px 24px 64px',
          fontSize: 15,
          lineHeight: 1.6,
        }}
      >
        <h1 style={{ fontSize: 28, marginBottom: 16, fontWeight: 600 }}>{title}</h1>
        {PLACEHOLDER_NOTICE}
        {children}
      </main>
    </div>
  );
}

export function PrivacyPage() {
  return (
    <LegalLayout title="Privacy Policy">
      <p>
        <em>Last updated: REPLACE BEFORE PRODUCTION</em>
      </p>

      <h2>1. Who we are</h2>
      <p>
        Signal House (&quot;we&quot;, &quot;us&quot;) is operated by [Operator
        Legal Name], registered at [Address]. The data controller for
        information collected through Signal House is [Operator Legal Name],
        contactable at <code>[contact-email]</code>.
      </p>

      <h2>2. What we collect</h2>
      <ul>
        <li>Account: username, password (hashed), display name, optional bio/title/company/city/avatar URL.</li>
        <li>Content: posts, threads, direct messages, flags, NDA signatures.</li>
        <li>Usage: API token usage rows, login timestamps, failed-login counts.</li>
        <li>Technical: IP address (used for rate-limiting), trace IDs in server logs.</li>
      </ul>

      <h2>3. Why we collect it</h2>
      <p>
        To provide the service, prevent abuse, and meet our security and
        moderation obligations. We do not sell, rent, or share personal
        data with third parties for advertising.
      </p>

      <h2>4. Cookies</h2>
      <p>
        We set one HTTP-only, Secure, SameSite=Strict session cookie
        (<code>signalhouse_session</code>). No analytics, advertising, or
        third-party cookies.
      </p>

      <h2>5. Your rights (GDPR / CCPA)</h2>
      <ul>
        <li>
          <strong>Right of access</strong> — export everything we hold
          on you via <code>GET /api/users/me/export</code> or the
          Settings page.
        </li>
        <li>
          <strong>Right to erasure</strong> — delete your account and all
          its content via <code>DELETE /api/users/me</code> or the
          Settings page.
        </li>
        <li>
          <strong>Right to rectification</strong> — edit your profile in
          Settings; contact us for anything you can&apos;t self-serve.
        </li>
        <li>
          <strong>Right to lodge a complaint</strong> — with your local
          supervisory authority (in the EU/EEA, your national DPA).
        </li>
      </ul>

      <h2>6. Retention</h2>
      <p>
        Account data is kept while your account exists. Deleted accounts
        cascade through the schema and are removed within 30 days. API
        token usage rows are pruned on a [DEFAULT 30] day rolling window.
      </p>

      <h2>7. Security</h2>
      <p>
        Passwords are hashed with argon2id. Sessions are HTTP-only Secure
        cookies. We rate-limit authentication endpoints and rotate
        secrets per our incident-response process. See
        [<code>SECURITY.md</code>] for the disclosure SLA.
      </p>

      <h2>8. Changes to this policy</h2>
      <p>
        Material changes will be announced in-product at least 14 days
        before they take effect.
      </p>

      <p>
        Questions: <code>[contact-email]</code>.
      </p>
    </LegalLayout>
  );
}

export function TermsPage() {
  return (
    <LegalLayout title="Terms of Service">
      <p>
        <em>Last updated: REPLACE BEFORE PRODUCTION</em>
      </p>

      <h2>1. Acceptance</h2>
      <p>
        By signing up to Signal House you agree to these terms and to our
        Privacy Policy. If you do not agree, do not use the service.
      </p>

      <h2>2. Eligibility</h2>
      <p>
        You must be at least 18 years old (or the legal age of digital
        consent in your jurisdiction, whichever is higher) and have an
        active invitation from an existing member.
      </p>

      <h2>3. Conduct</h2>
      <ul>
        <li>No harassment, threats, hate speech, or doxing.</li>
        <li>No spam, unsolicited promotion, or automated content generation without disclosure.</li>
        <li>No content that violates the rights of others (IP, privacy, etc.).</li>
        <li>Stewards may suspend or remove accounts that breach these rules.</li>
      </ul>

      <h2>4. Content you post</h2>
      <p>
        You retain ownership of what you post. You grant Signal House a
        non-exclusive license to host, display, and back up your content
        for the purpose of operating the service. We do not claim
        ownership and do not use your content to train external models.
      </p>

      <h2>5. Vault content + NDA</h2>
      <p>
        Threads marked <em>vault</em> require signing the current Vault
        NDA before access. The NDA terms are versioned; signing applies
        to that version only — version bumps require a new signature.
        See the NDA flow at <Link to="/nda">/nda</Link>.
      </p>

      <h2>6. Service availability</h2>
      <p>
        We provide Signal House on a best-effort basis. We do not
        guarantee uptime, accuracy, or fitness for any particular
        purpose, and we may modify, suspend, or discontinue features
        with reasonable notice.
      </p>

      <h2>7. Liability</h2>
      <p>
        To the maximum extent permitted by law, Signal House and its
        operators are not liable for indirect, incidental, or
        consequential damages arising from your use of the service.
      </p>

      <h2>8. Termination</h2>
      <p>
        You may delete your account at any time via Settings or
        <code> DELETE /api/users/me</code>. We may suspend or terminate
        accounts that violate these terms; serious violations
        (harassment, IP infringement, illegal content) may result in
        immediate termination without warning.
      </p>

      <h2>9. Changes to these terms</h2>
      <p>
        Material changes will be announced in-product at least 14 days
        before they take effect.
      </p>

      <h2>10. Contact</h2>
      <p>
        <code>[contact-email]</code>
      </p>
    </LegalLayout>
  );
}
