//! Vault NDA — the iron-clad confidentiality tier.
//!
//! Two responsibilities of this module:
//!
//! 1. **Hold the canonical text.** The exact wording of the Vault NDA is a constant
//!    here; its SHA-256 hash is computed once at startup and stored alongside every
//!    signature so we have an immutable forensic record of what each signer agreed
//!    to. If the text ever needs to change (typo, scope expansion, jurisdiction
//!    update), we **bump `VAULT_NDA_VERSION`** rather than mutate the text — that
//!    way old signers stay bound by what they actually signed and new signers see
//!    the new version.
//!
//! 2. **Provide the `is_signer` predicate** every authorisation gate uses to decide
//!    whether to surface vault threads / posts to the caller. Anything that can
//!    expose vault content **must** route through `is_signer` first.
//!
//! ⚠️ **LEGAL DISCLAIMER**
//!
//! The text below was drafted by an AI assistant and **has not been reviewed by any
//! licensed attorney**. Some provisions (notably the liquidated-damages clause, the
//! jury-trial waiver, and the prevailing-party-fee shifting) may be unenforceable
//! or limited in jurisdictions other than Delaware, or under future case law in
//! Delaware itself. **Have an attorney admitted to practice in the State of
//! Delaware review and revise this document before relying on it in production.**
//! The `LEGAL_REVIEW_REQUIRED` constant is wired into the UI for the same reason.

use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

/// Bump when the legal text changes. Existing signers retain their v1 record but lose
/// vault access until they sign the new version.
pub const VAULT_NDA_VERSION: &str = "1.0";

/// Surfaced at the top of the sign page so the user knows we recommend independent
/// counsel review the document; required by §16(c) of the NDA itself.
pub const LEGAL_REVIEW_REQUIRED: &str = "This Agreement creates serious, legally binding obligations enforceable against you \
     directly by every other Vault Member. We strongly encourage you to consult \
     independent legal counsel of your own choosing before signing.";

/// SHA-256 of `VAULT_NDA_TEXT`, computed lazily so the constant cost happens once.
/// Stored on every signature row as an integrity anchor.
pub fn current_text_hash() -> String {
    let digest = Sha256::digest(VAULT_NDA_TEXT.as_bytes());
    hex::encode(digest)
}

/// Pure version-comparison helper. Returns true iff the version a user
/// signed exactly matches the current Vault NDA version.
///
/// Extracted from [`is_signer`] for testability — the DB-touching wrapper
/// can't be unit-tested without a live Postgres, but this comparison can.
/// The contract under test: **a stored signature for any version other
/// than the current one grants no vault access.** Bumping
/// `VAULT_NDA_VERSION` invalidates every prior signature; the user must
/// re-sign before vault content reappears.
pub fn signature_grants_access(stored_version: &str, current_version: &str) -> bool {
    stored_version == current_version
}

/// Pure version of "did this user sign the current Vault NDA version?". Returns true
/// only for the **current** version — if we bump versions, prior signers must re-sign
/// to regain vault access. That's deliberate: the new text is a different contract.
///
/// Implemented in terms of [`signature_grants_access`] so the version-bump
/// contract has a unit-testable surface.
pub async fn is_signer(pool: &PgPool, user_id: Uuid) -> bool {
    let signed_versions: Vec<String> = sqlx::query_scalar::<_, String>(
        "SELECT nda_version FROM vault_nda_signatures WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    signed_versions
        .iter()
        .any(|v| signature_grants_access(v, VAULT_NDA_VERSION))
}

/// The full text. This is the source of truth; the text shown in the UI and the text
/// hashed for the audit trail are both derived from this constant.
///
/// Formatted for direct rendering — `\n` line breaks, hard wraps for readability in
/// monospace renderings, no markdown. The frontend wraps each `\n\n` block in a
/// `<p>` for the on-screen presentation.
pub const VAULT_NDA_TEXT: &str = r#"SIGNAL HOUSE VAULT NON-DISCLOSURE AGREEMENT
Version 1.0 — Effective upon Electronic Signature.

NOTICE: This Agreement establishes serious, legally enforceable obligations between
you and every other person who has signed (or hereafter signs) this Vault
Non-Disclosure Agreement ("Vault Members"). Signal House (the "Platform") is not a
party to this Agreement and assumes no responsibility for its enforcement. By
signing, you accept that any Vault Member whose Confidential Information you
disclose may pursue legal action against you directly, in your individual capacity,
in the State of Delaware.

READ THIS DOCUMENT IN ITS ENTIRETY BEFORE SIGNING. CONSIDER OBTAINING INDEPENDENT
LEGAL ADVICE.

1. PARTIES.

The signer of this Agreement (the "Signer", "You", or "Your") and each other person
who has signed or hereafter signs an identical Vault NDA on the Platform
(collectively, the "Vault Members"; individually, a "Vault Member"). Signal House
is named only for identification of the venue in which Confidential Information is
exchanged and is expressly NOT a party to this Agreement.

2. THIRD-PARTY BENEFICIARIES.

Each Vault Member, including each future Vault Member who signs this Agreement
after Your signature, is an intended and named third-party beneficiary of this
Agreement and may enforce its terms directly against You in their own name, in
their individual capacity, without joining Signal House or any other Vault Member
as a party, and without any further consent or instrument of assignment being
required. The rights of any Vault Member as a third-party beneficiary survive
termination of that Vault Member's membership in Signal House.

3. CONFIDENTIAL INFORMATION.

3.1  "Confidential Information" means, without limitation, the entirety of any
text, source code, screenshots, video, audio, image, file, attachment, diagram,
hyperlink, summary, paraphrase, derivative work, transcription, analysis, or
extract of any kind that is posted, transmitted, displayed, or otherwise made
available within: (a) any Signal House thread or message designated by its author,
by Signal House, or by another Vault Member as "Vault" or "Vault-Only" or marked
with a vault icon or equivalent indicator; or (b) any Signal House Direct Message
between Vault Members where either party reasonably indicates a confidentiality
expectation.

3.2  Confidential Information includes (i) the FACT and EXISTENCE of such content,
(ii) the identity of its author, (iii) any metadata associated therewith, and
(iv) any inference drawn from the content that would not be obvious without access
to the content itself.

3.3  Confidential Information does NOT include information You can demonstrate by
clear and convincing contemporaneous documentation: (i) was already publicly
available at the time of disclosure to You through no fault of Yours; (ii) was
lawfully in Your possession prior to receipt and not under any other obligation of
confidentiality; or (iii) was independently developed by You without reference to
or use of any Confidential Information.

4. OBLIGATIONS.

4.1  Non-Disclosure. You shall not, directly or indirectly, disclose, publish,
transmit, share, summarise, paraphrase, translate, or otherwise make available any
Confidential Information to any person who is not, at the time of disclosure, a
Vault Member in good standing.

4.2  No Use. You shall not use Confidential Information for any purpose other than
Your own personal review and reflection within Signal House. Without limitation,
You shall not use Confidential Information for any commercial, competitive,
investment, journalistic, academic, or research purpose without the prior, specific,
written consent of the original Vault Member author.

4.3  No Capture. You shall not screenshot, photograph, screen-record, copy,
download, scrape, transcribe, dictate, write down, paste into another application,
feed into any automated system (including any large language model, retrieval-
augmented generation system, or vector database), or otherwise preserve
Confidential Information outside the Platform. The act of capture is itself a
breach, even where no further disclosure occurs.

4.4  No Compulsory Disclosure Without Notice. If You are compelled by subpoena,
court order, regulatory inquiry, or similar legal process to disclose Confidential
Information, You shall (i) provide the affected Vault Member written notice within
twenty-four (24) hours of receiving such process, (ii) cooperate fully with any
effort by the affected Vault Member to obtain a protective order or other
appropriate remedy, and (iii) disclose only the minimum portion of Confidential
Information strictly required.

4.5  Mandatory Reporting of Compromise. If at any time You become aware, or have
reason to suspect, that Confidential Information in Your possession or under Your
control has been or may have been accessed, copied, or transmitted by any person
without Your authorisation (including but not limited to unauthorised access to
Your devices, accounts, or systems), You shall provide written notice to Signal
House and to each affected Vault Member within forty-eight (48) hours of becoming
aware or suspecting such compromise. Failure to provide timely notice under this
Section 4.5 elevates any related breach from "Inadvertent" (Section 6.1) to
"Knowing" (Section 6.2) by operation of this Agreement.

5. TERM AND SURVIVAL.

This Agreement is effective upon Your electronic signature and continues in full
force and effect with respect to each item of Confidential Information for the
longer of (a) five (5) years from the date such item was first made available to
You, or (b) for so long as such item constitutes a "trade secret" under applicable
law, in which case the obligations under this Agreement with respect to that item
are perpetual. The obligations under this Agreement survive (i) termination of Your
Signal House membership for any reason, (ii) revocation of Your Vault access, and
(iii) any subsequent disclosure of the same Confidential Information by any other
person, except where such other disclosure occurred lawfully and through no fault
or breach by You.

6. BREACH TIERS.

6.1  Inadvertent Breach. A breach of Sections 4.1 through 4.4 is "Inadvertent"
ONLY if (a) You did not know and could not reasonably have known that Your conduct
constituted a breach, AND (b) You provided full and prompt notice under Section
4.5, AND (c) You took all reasonable steps to mitigate the breach upon becoming
aware. Inadvertent Breach exposes You to: (i) actual damages proven by the affected
Vault Member; (ii) injunctive relief under Section 7; and (iii) costs of mitigation
including reasonable attorneys' fees of the affected Vault Member.

6.2  Knowing Breach. A breach is "Knowing" if it is not an Inadvertent Breach.
Without limitation, Knowing Breach includes any breach where You (i) intended the
disclosure or use, (ii) acted with conscious disregard of the obligations under
this Agreement, (iii) failed to provide notice required by Section 4.5,
(iv) screenshotted, recorded, or otherwise captured Confidential Information
regardless of subsequent disclosure, or (v) used Confidential Information in any
commercial, competitive, journalistic, academic, or research context.

6.3  Remedies for Knowing Breach. For each Knowing Breach, You shall be liable to
each affected Vault Member, jointly and severally with any other Vault Member
participating in the same breach, for each of the following remedies, in such
amount (where applicable) as the trier of fact — whether a judge in a bench
proceeding or a jury — determines is just and appropriate in light of the
nature, scope, circumstances, and consequences of the breach:

   (a) Statutory damages in an amount UP TO FIFTY THOUSAND U.S. DOLLARS ($50,000)
       per breach per affected Vault Member, in such amount as the trier of fact
       shall determine. The parties expressly acknowledge that this subsection
       establishes a discretionary maximum cap on statutory damages and is not a liquidated-damages clause;
       it imposes no floor, does not set a pre-agreed
       fixed amount, and does not operate as a penalty. Actual damages, if
       proven, may be awarded in addition to or in lieu of statutory damages, and
       nothing in this subsection limits any other remedy under this Section 6.3;

   (b) Additional statutory damages in an amount UP TO TWENTY-FIVE THOUSAND U.S. DOLLARS
       ($25,000) per additional third-party recipient of the disclosed
       Confidential Information, likewise determined by the trier of fact as a
       discretionary maximum cap and not as liquidated damages;

   (c) Disgorgement of all profits, fees, royalties, equity, valuation uplift,
       and other consideration of any kind received by You that are attributable,
       directly or indirectly, to the breach;

   (d) To the maximum extent permitted by applicable law, treble (three times)
       the sum of the amounts awarded under subsections (a), (b), and (c), or
       treble actual damages, whichever is greater;

   (e) Pre-judgment interest at the maximum lawful rate from the date of breach
       until the date of judgment;

   (f) The full amount of the affected Vault Member's reasonable attorneys' fees,
       expert fees, court costs, and litigation expenses incurred in any action
       to enforce this Agreement, regardless of which party prevails on any
       individual claim or counterclaim;

   (g) Injunctive relief under Section 7; and

   (h) Any additional remedy provided by the Delaware Uniform Trade Secrets Act,
       6 Del. C. § 2001 et seq., the federal Defend Trade Secrets Act, 18 U.S.C.
       § 1836 et seq., or other applicable law, including punitive and exemplary
       damages where permitted.

6.4  Election of Remedies; Cumulative Relief. The remedies in this Section 6 are
cumulative and may be sought in the same or separate proceedings. Nothing in
this Agreement requires an affected Vault Member to elect a single remedy, and
recovery of any one remedy does not preclude recovery of any other to the
extent not duplicative of the same loss. The caps in subsections 6.3(a) and
6.3(b) limit only the statutory damages awarded under those subsections; they
do not limit the trier of fact's discretion to award actual damages,
disgorgement, trebling, interest, fees, injunctive relief, or any statutory
remedy under Section 6.3(h).

7. EQUITABLE RELIEF.

You acknowledge and agree that any breach or threatened breach of this Agreement
will cause irreparable harm to the affected Vault Member for which monetary
damages alone would be inadequate. Accordingly, the affected Vault Member shall be
entitled, without the requirement of posting bond or other security, to seek and
obtain temporary, preliminary, and permanent injunctive relief, specific
performance, and any other equitable remedy, in addition to any other remedy
available at law or in equity.

8. GOVERNING LAW.

This Agreement is governed by and construed in accordance with the laws of the
State of Delaware, United States of America, without regard to its conflict of
laws principles. The Delaware Uniform Trade Secrets Act applies to all
Confidential Information that constitutes a trade secret thereunder.

9. EXCLUSIVE VENUE AND PERSONAL JURISDICTION.

You irrevocably consent to the exclusive personal jurisdiction of the Court of
Chancery of the State of Delaware (or, if the Court of Chancery declines
jurisdiction, the Superior Court of the State of Delaware, New Castle County, or
the United States District Court for the District of Delaware) for any action
arising out of or related to this Agreement. You irrevocably waive any objection
to venue in those courts on the grounds of forum non conveniens or otherwise. You
consent to service of process by overnight delivery to any address listed for You
in Your Signal House profile and by electronic mail to any address You have
provided in connection with Your Signal House account; such service is deemed
effective upon delivery.

10. TRIER OF FACT.

The parties preserve the right to trial by jury where such right exists under
applicable law and the forum of adjudication. Where the action proceeds in the
Delaware Court of Chancery, which is a court of equity without a jury, the
Chancellor or Vice Chancellor presiding shall serve as the trier of fact. The
availability of either forum does not enlarge or diminish any substantive right
or remedy provided by this Agreement, and the discretionary caps and awards
described in Section 6.3 apply equally to determinations made by a judge or by
a jury.

11. ATTORNEYS' FEES.

In any action to enforce this Agreement, the prevailing Vault Member shall be
entitled to recover all reasonable attorneys' fees, expert fees, court costs, and
litigation expenses. If the action concerns a Knowing Breach, You shall pay the
affected Vault Member's reasonable attorneys' fees, expert fees, court costs, and
litigation expenses regardless of which party is the "prevailing party" on any
individual claim or counterclaim.

12. NO DEFENCE OF PSEUDONYMITY.

The fact that You posted, received, or interacted with Confidential Information
under a pseudonym, anonymous handle, or alias is not a defence to enforcement of
this Agreement. You consent to the use of forensic identification, IP address
logs, behavioural analysis, device fingerprinting, billing records, and any other
available evidence to establish Your identity in any enforcement proceeding, and
You waive any objection to the admissibility of such evidence on grounds of
authentication or chain of custody to the extent permitted by law.

13. SEVERABILITY AND REFORMATION.

If any provision of this Agreement is held to be invalid, illegal, or
unenforceable in any respect, the remaining provisions shall continue in full
force and effect. The invalid provision shall be reformed by the court to the
minimum extent necessary to render it enforceable while preserving the maximum
protection intended for the affected Vault Member. The parties expressly authorise
such reformation.

14. NO WAIVER.

No failure or delay by any Vault Member in exercising any right under this
Agreement constitutes a waiver of that right. Any waiver must be in writing and
signed by the waiving Vault Member, and a waiver of one breach is not a waiver of
any other breach.

15. PLATFORM STATUS, RELEASE OF CLAIMS, ASSUMPTION OF RISK, AND LIMITATION OF
    LIABILITY.

15.1  Platform Not a Party; No Enforcement Duty. Signal House is not a party to
this Agreement, has no obligation to enforce it, makes no representation
regarding the identity, conduct, or trustworthiness of any Vault Member, and
shall have no liability of any kind arising out of or in connection with this
Agreement, the conduct of any Vault Member, or any breach hereof. Signal House
may, in its sole discretion and without obligation, provide signed copies of
this Agreement to a Vault Member who has alleged a breach against another Vault
Member, but Signal House has no duty to do so.

15.2  Released Parties. As used in this Section 15, "RELEASED PARTIES" means,
collectively and individually: (a) Signal House, including any successor entity,
assignee, or affiliated organization; (b) the founders, officers, directors,
employees, contractors, contributors, code reviewers, security researchers, and
stewards of Signal House (in each case in their individual and official
capacities); (c) the Signal House community as a whole, in its capacity as the
collective operator and reviewer of the Platform; and (d) the affiliates,
parents, subsidiaries, agents, attorneys, insurers, and representatives of any
of the foregoing.

15.3  Acknowledgment of Inherent Risk. You expressly acknowledge, represent, and
agree that:

   (a) NO INFORMATION SYSTEM CAN BE MADE PERFECTLY SECURE. Even systems built
       with industry-standard care and reviewed by multiple developers may suffer
       from undiscovered vulnerabilities, third-party intrusions, supply-chain
       compromises, social-engineering attacks, insider threats, accidental
       misconfiguration, operational error, or force majeure events.

   (b) The Signal House Platform is operated as a community effort. The Released
       Parties exercise reasonable, good-faith effort to design, review, and
       operate the Platform with appropriate security, and the Platform is
       reviewed by multiple developers, but the Released Parties OFFER NO WARRANTY OR REPRESENTATION,
       EXPRESS OR IMPLIED, that the Platform will be
       free from security breaches, data loss, unauthorized access, downtime, or
       any other failure of confidentiality, integrity, or availability.

   (c) ANY AND ALL INFORMATION YOU SUBMIT TO THE PLATFORM — INCLUDING
       CONFIDENTIAL INFORMATION — IS SHARED AT YOUR OWN RISK AND MAY BECOME
       PUBLICLY AVAILABLE AS A RESULT OF A BREACH, INTRUSION, OPERATIONAL ERROR,
       OR ANY OTHER FAILURE OF THE PLATFORM. You should not submit any
       information to the Platform whose unauthorized disclosure would cause You
       irreparable harm. You are encouraged to consider the sensitivity of any
       disclosure carefully before posting and to maintain Your own off-Platform
       backups of any information You consider valuable.

15.4  Release and Waiver of Claims. To the maximum extent permitted by
applicable law, You hereby IRREVOCABLY RELEASE, ACQUIT, AND FOREVER DISCHARGE
each of the Released Parties from any and all claims, demands, actions, suits,
causes of action, damages (including direct, indirect, incidental,
consequential, special, exemplary, statutory, and punitive damages), losses,
liabilities, judgments, costs, expenses, and attorneys' fees of every kind and
nature, whether known or unknown, suspected or unsuspected, fixed or contingent,
accrued or to accrue, ARISING OUT OF OR RELATED TO:

   (a) any actual, alleged, or threatened breach of the security,
       confidentiality, integrity, or availability of the Platform or of any
       Confidential Information stored, transmitted, or processed by the
       Platform;

   (b) any unauthorized access to, use of, modification of, deletion of,
       disclosure of, or exfiltration of any data on or through the Platform, by
       any person, by any means, and for any reason;

   (c) any loss, corruption, alteration, or destruction of data on the Platform,
       whether arising from technical failure, operational error, third-party
       action, force majeure, or any other cause;

   (d) any failure of the Released Parties to detect, prevent, mitigate,
       investigate, disclose, or respond to any of the foregoing;

   (e) any harm, loss, embarrassment, financial damage, reputational damage,
       professional consequence, regulatory consequence, or personal consequence
       You suffer as a result of any of the foregoing; and

   (f) any decision by a Released Party to suspend, restore, modify, or
       discontinue any portion of the Platform, with or without notice.

15.5  Scope of Release; Negligence and Gross Negligence Expressly Released. THE
RELEASE IN SECTION 15.4 APPLIES WHETHER THE CLAIM ARISES IN CONTRACT, TORT
(INCLUDING NEGLIGENCE AND GROSS NEGLIGENCE), STRICT LIABILITY, INDEMNIFICATION,
WARRANTY, STATUTE, COMMON LAW, EQUITY, OR ANY OTHER LEGAL OR EQUITABLE THEORY,
AND APPLIES TO THE FULLEST EXTENT PERMITTED BY APPLICABLE LAW. The parties
intend this release to be construed and enforced as broadly as the law of the
governing jurisdiction allows. You expressly waive the protections of any law
that would otherwise preserve a claim You did not know about at the time of
release, including without limitation Section 1542 of the California Civil Code
(where applicable, which provides: "A general release does not extend to claims
that the creditor or releasing party does not know or suspect to exist in his or
her favor at the time of executing the release and that, if known by him or her,
would have materially affected his or her settlement with the debtor or
released party") and any analogous provision in any other jurisdiction.

15.6  Sole Carve-Out: Proven Intentional Misconduct. The release in Section 15.4
does NOT extend to liability arising from the personal, knowing, intentional
misconduct or fraud of an individual Released Party, where ALL of the following
elements are established by the claimant by clear and convincing evidence:
(i) the act or omission was undertaken with actual knowledge that it was
wrongful and with the specific intent to cause the harm complained of;
(ii) the act or omission was the direct and proximate cause of that harm; and
(iii) the act or omission cannot be attributed to negligence (however gross),
recklessness, error in judgment, failure of a control, system failure, or any
omission that would be excused under any other provision of this Section 15.
Allegations of negligence (including gross negligence), recklessness, or system
failure are EXPRESSLY INSUFFICIENT to invoke this carve-out, and the claimant
bears the entire burden of proof.

15.7  Limitation of Aggregate Liability. To the maximum extent permitted by
applicable law, and notwithstanding any other provision of this Agreement, the
TOTAL AGGREGATE LIABILITY of all Released Parties combined for any and all
claims arising out of or related to this Agreement, the Platform, or any
Confidential Information — for matters not within the carve-out in Section 15.6
— SHALL NOT EXCEED ONE HUNDRED U.S. DOLLARS ($100) in the aggregate, regardless
of the form of action, the number of claims or claimants, or the theory of
recovery. You acknowledge that this cap is reasonable in light of the fact that
the Platform is operated on a community basis without charge, that no fees are
collected from members, and that this Agreement is a material part of the
consideration on which the Released Parties agree to operate the Platform.

15.8  No Inversion of Member-to-Member Liability. Nothing in this Section 15
limits or affects Your obligations to other Vault Members under Sections 1
through 14, or any other Vault Member's right to enforce those obligations
against You as a third-party beneficiary under Section 2. The release and
limitations in this Section 15 protect ONLY the Released Parties; they do not
shield any Vault Member from direct liability to any other Vault Member arising
from a breach of this Agreement.

15.9  Indemnification by You. You agree to indemnify, defend, and hold harmless
each of the Released Parties from and against any and all third-party claims,
actions, suits, demands, damages, costs, and expenses (including reasonable
attorneys' fees, expert fees, and litigation expenses) arising out of or related
to: (a) Your breach or alleged breach of this Agreement; (b) Your submission,
transmission, display, or capture of any content on the Platform; (c) Your
violation of any applicable law, regulation, or third-party right in connection
with Your use of the Platform; or (d) any claim that the Released Parties are
liable for the consequences of Your conduct.

15.10 Survival; Severability and Reformation. This Section 15 survives any
termination of this Agreement, any termination of Your Signal House membership,
and any cessation of operation of the Platform. If any provision of this Section
15 is held by a court of competent jurisdiction to be invalid, illegal, or
unenforceable in any respect, the provision shall be reformed and enforced TO
THE MAXIMUM EXTENT PERMITTED BY APPLICABLE LAW in that jurisdiction so as to
preserve the maximum protection intended for the Released Parties. The
invalidity of any provision in any one jurisdiction shall not affect its
validity in any other jurisdiction or the validity of any other provision of
this Agreement. The parties expressly authorize such reformation.

16. ACKNOWLEDGMENT.

By electronically signing this Agreement, You confirm under penalty of perjury
under the laws of the State of Delaware and of the jurisdiction in which You
reside that:

   (a) You have read this Agreement in full;

   (b) You understand that it creates serious, legally binding obligations
       enforceable against You directly by every other Vault Member;

   (c) You have had the opportunity to consult with independent legal counsel of
       Your own choosing;

   (d) You are entering into this Agreement voluntarily and not under duress;

   (e) You are at least eighteen (18) years of age and have the legal capacity to
       enter into binding contracts;

   (f) The name You type below is Your true legal name and constitutes Your
       legally binding electronic signature under the Electronic Signatures in
       Global and National Commerce Act (15 U.S.C. § 7001 et seq.) and the
       Uniform Electronic Transactions Act as adopted in Delaware (6 Del. C.
       § 12A-101 et seq.); and

   (g) You have read, understood, and accept Section 15 (Platform Status,
       Release of Claims, Assumption of Risk, and Limitation of Liability) in
       full, You acknowledge the inherent risks of digital communication
       described in Section 15.3, You assume those risks knowingly and
       voluntarily, and You understand that the Released Parties carry NO
       LIABILITY for any breach of the Platform's security or confidentiality
       except to the narrow extent expressly preserved in Section 15.6.

END OF AGREEMENT.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_one_zero() {
        // Reminder to anyone editing this module: bumping the version is intentional
        // and breaks vault access for every existing signer until they re-sign.
        assert_eq!(VAULT_NDA_VERSION, "1.0");
    }

    #[test]
    fn text_hash_is_deterministic() {
        let a = current_text_hash();
        let b = current_text_hash();
        assert_eq!(a, b, "hash must be stable for the same source");
        assert_eq!(a.len(), 64, "sha-256 hex must be 64 chars");
    }

    #[test]
    fn text_contains_critical_clauses() {
        // Brittle on purpose — if someone removes one of these and forgets to bump
        // the version + re-collect signatures, this test catches the regression.
        for needle in [
            "Vault Member",                            // Parties
            "third-party beneficiary",                 // §2
            "screenshot",                              // §4.3
            "UP TO FIFTY THOUSAND U.S. DOLLARS", // §6.3(a) — discretionary cap, not liquidated
            "UP TO TWENTY-FIVE THOUSAND U.S. DOLLARS", // §6.3(b)
            "as the trier of fact",              // §6.3 opener — judge-or-jury framing
            "is not a liquidated-damages clause", // §6.3(a) — explicit non-liquidated disclaimer
            "Court of Chancery",                 // §9 venue
            "TRIER OF FACT",                     // §10 — replaces the old jury waiver
            "PSEUDONYMITY",                      // §12 no anon defence
            "is not a party",                    // §15.1 platform disclaimer
            "Delaware",                          // governing law
            // ── Round 11: Released Parties / liability waiver invariants ─────────
            "RELEASED PARTIES",    // §15.2 defined-term capitalisation
            "AT YOUR OWN RISK",    // §15.3(c) — risk acknowledgment
            "IRREVOCABLY RELEASE", // §15.4 — release operative language
            "GROSS NEGLIGENCE",    // §15.5 — express negligence release
            "Section 1542 of the California Civil Code", // §15.5 — known-unknown waiver
            "Proven Intentional Misconduct", // §15.6 — sole carve-out heading
            "clear and convincing evidence", // §15.6 — burden of proof
            "ONE HUNDRED U.S. DOLLARS", // §15.7 — symbolic aggregate cap
            "indemnify, defend, and hold harmless", // §15.9 — indemnification
            "MAXIMUM EXTENT PERMITTED BY APPLICABLE LAW", // §15.10 — reformation anchor
        ] {
            assert!(
                VAULT_NDA_TEXT.contains(needle),
                "Vault NDA text missing critical clause: {needle:?}"
            );
        }
    }

    #[test]
    fn text_does_not_inadvertently_create_warranty() {
        // §15.3(b) explicitly disclaims warranties. This negative test catches a
        // future edit that accidentally promises something we don't intend to.
        assert!(VAULT_NDA_TEXT.contains("NO WARRANTY OR REPRESENTATION"));
        // Belt-and-braces — common phrasings we want to AVOID:
        assert!(!VAULT_NDA_TEXT.contains("warrants that the Platform"));
        assert!(!VAULT_NDA_TEXT.contains("guarantees that the Platform"));
    }

    #[test]
    fn text_carves_out_only_intentional_misconduct() {
        // §15.6 must not be loosened to include "negligence" or "recklessness" as
        // a basis for liability — the sole carve-out is proven intentional misconduct.
        // The §15.6 body explicitly lists what does NOT trigger the carve-out.
        let negative = "Allegations of negligence (including gross negligence), recklessness, or system\nfailure are EXPRESSLY INSUFFICIENT";
        assert!(
            VAULT_NDA_TEXT.contains(negative),
            "§15.6 lost its negligence-insufficient guard"
        );
    }

    #[test]
    fn text_does_not_contain_liquidated_damages_language() {
        // Round 9: damages are discretionary caps, not liquidated. If this word
        // sneaks back into §6.3 we want to know — it would collapse the new design.
        // We do permit the phrase "is not a liquidated-damages clause" (the disclaimer
        // itself), so we match the specific liquidated-damages *framing*.
        assert!(
            !VAULT_NDA_TEXT.contains("Liquidated damages of"),
            "Vault NDA text reverted to liquidated-damages framing — see §6.3"
        );
    }

    #[test]
    fn text_does_not_waive_jury_trial() {
        // Round 9: the jury-trial waiver was removed so the trier of fact can be
        // judge OR jury depending on the forum. If this comes back, it conflicts
        // with §6.3's "as the trier of fact determines" and must be coordinated.
        assert!(
            !VAULT_NDA_TEXT.contains("WAIVE ANY RIGHT TO TRIAL BY JURY"),
            "Jury-trial waiver reintroduced — conflicts with §6.3 trier-of-fact framing"
        );
    }

    #[test]
    fn text_does_not_accidentally_make_signal_house_a_party() {
        // The whole point — this MUST stay outside the obligated parties.
        assert!(VAULT_NDA_TEXT.contains("not a party"));
        // Sanity: the text shouldn't accidentally reference "between you and Signal
        // House" anywhere as a binding commitment.
        let lower = VAULT_NDA_TEXT.to_lowercase();
        assert!(
            !lower.contains("between you and signal house"),
            "Vault NDA text accidentally binds Signal House as a party"
        );
    }

    // ─── Phase 4 gap fill: version-bump contract ─────────────────────────────

    /// Locks in the rule: a stored signature is valid only when its version
    /// exactly matches the current version. Bumping `VAULT_NDA_VERSION` MUST
    /// invalidate every prior signature.
    #[test]
    fn version_bump_invalidates_prior_signers() {
        // Sanity: signing the current version grants access.
        assert!(signature_grants_access(
            VAULT_NDA_VERSION,
            VAULT_NDA_VERSION
        ));

        // A v1 signer must NOT have access if we bump to v2.
        assert!(!signature_grants_access("1.0", "2.0"));
        assert!(!signature_grants_access("1.0", "1.1"));
        assert!(!signature_grants_access("1.0", "v1.0")); // string-equality, prefix differs

        // And a v2 signer must NOT have access on v1 systems (defensive).
        assert!(!signature_grants_access("2.0", "1.0"));
    }

    #[test]
    fn version_comparison_is_strict_string_equality() {
        // We deliberately do NOT do semver comparison — the version string is
        // an opaque label. "1.0" and "1.0.0" are different agreements.
        assert!(!signature_grants_access("1.0", "1.0.0"));
        assert!(!signature_grants_access("1", "1.0"));
        // Whitespace counts.
        assert!(!signature_grants_access("1.0 ", "1.0"));
        assert!(!signature_grants_access("1.0", " 1.0"));
    }

    #[test]
    fn current_version_signer_grants_access() {
        // Belt-and-braces: if you sign the current version, you get in.
        // This test will need updating when we bump the version (intentionally).
        assert!(signature_grants_access(
            VAULT_NDA_VERSION,
            VAULT_NDA_VERSION
        ));
    }
}
