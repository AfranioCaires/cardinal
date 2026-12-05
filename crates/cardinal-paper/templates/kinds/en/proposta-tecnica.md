---
title: Technical proposal (RFC)
description: Problem, proposal, phases
aesthetic: especime
category: architecture
kind: Technical proposal
name: Real-time Pix reconciliation
code: RFC-023
version: 0.1
---

::toc

::pagebreak

# Summary

Replace the nightly reconciliation batch (ADR-009) with events from the PSP, so a paid order becomes an invoice within minutes. Comments until **December 12, 2026**; decision at the December 15 committee. If accepted, this proposal supersedes ADR-009.

# Problem

A received Pix only shows up in Billing the next day, when the bank's return file arrives at 06:10. Until then the order sits in Awaiting payment and Sales releases it by hand.

| Metric | Today | Source |
|---|---|---|
| Time from payment to settlement | 18 h | Reconciler, Nov. 2026 |
| Receipts in mismatch | 3.8% | Reconciler, Nov. 2026 |
| Manual releases per month | 640 | Sales |

# Proposal

Receive the bank's Pix webhook in the Billing API, store it in pix_recebido and match it to the charge by the txid generated at issuing. Anything that does not match within 15 minutes goes to the mismatch queue with the reason. The next-day file keeps arriving and becomes a cross-check, not a source.

## How it works

::diagram

## What does not change

- The daily accounting close keeps reading the settlements table.
- The customer portal does not change.
- Refunds through MED stay manual.

# Phased plan

| Phase | When | What happens |
|---|---|---|
| 1. Shadow | Jan. 2027, 3 weeks | The webhook writes in parallel; the nightly batch stays authoritative. Measure the mismatch. |
| 2. Campinas | Feb. 2027, 2 weeks | Per-event reconciliation at the Campinas branch; the batch becomes only a cross-check. |
| 3. All | Mar. 2027, 2 weeks | Recife joins; the batch is turned off after 30 days without mismatch. |

# Alternatives

| Alternative | Why not |
|---|---|
| Run the batch every hour | The bank charges per file and the mismatch stays the same. |
| Poll the bank's API every minute | Limit of 600 calls per hour; does not fit the close. |

# Open questions

| No. | Question | Who answers |
|---|---|---|
| 1 | Does the PSP guarantee at-least-once delivery? Do we need idempotency on endToEndId? | Thiago Nogueira Bastos |
| 2 | Does a Pix refunded after the invoice is authorized become a cancellation or a return invoice? | Luíza Fernandes de Carvalho |
| 3 | How long can the webhook be down before the batch takes over again? | Thiago Nogueira Bastos |
| 4 | Does per-event reconciliation change the daily accounting close? | Cláudia Regina Monteiro |
| 5 | Do the webhook secrets live in the same vault as the A1 certificate? | Felipe Sant’Anna |

# Reviewers

| Reviewer | Area | Status |
|---|---|---|
| Renata Albuquerque | Architecture | Approved |
| Luíza Fernandes de Carvalho | Tax | Requested changes |
| Marcos Vinícius Pereira | Data | Approved |
| Cláudia Regina Monteiro | Finance | Approved |
| Felipe Sant’Anna | Security | Pending |
