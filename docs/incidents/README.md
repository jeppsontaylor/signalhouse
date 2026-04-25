# Incident postmortems

Short, blameless writeups of production incidents and near-misses.
Filed here when the runbook tells you to (`docs/runbook.md::Incident
response`).

Filename convention: `YYYY-MM-DD-short-slug.md`.

## Template

```markdown
# YYYY-MM-DD — short slug

**Severity:** S1 / S2 / S3 / S4
**Detected:** how (alert / member report / dogfooding)
**Resolved:** wall-clock time from detection to mitigation

## What happened

One paragraph. Plain language. Reader is a future on-caller, not a
peer review committee.

## Timeline

- HH:MM — first signal
- HH:MM — escalation
- HH:MM — mitigation deployed
- HH:MM — full resolution

## Impact

Members affected, data affected, regulatory implications. Be
specific — "a few hundred members for ~10 minutes" beats "small".

## Root cause

What actually broke. Skip the five-whys ritual; one or two paragraphs
is enough if it's clear.

## What worked

- Detection latency under target?
- Runbook step that actually helped?
- Tooling that surfaced the right signal?

## What didn't

- Detection gap?
- Confused tool output?
- Runbook step missing or wrong?

## Action items

Each item is a concrete owner + a target date. Link to issues.

- [ ] Owner: do X by YYYY-MM-DD (#issue-number)

## Cross-links

- Linked changelog entry / PR / Slack thread
```

## Past incidents

_(none yet)_
