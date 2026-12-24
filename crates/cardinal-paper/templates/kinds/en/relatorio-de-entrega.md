---
title: Delivery report
description: Scope, decisions, quality, sign-off
aesthetic: especime
category: operations
kind: Delivery report
name: New NF-e issuer
code: ENT-FAT-2027-01
version: 0.1
---

::toc

::pagebreak

# Summary

The new NF-e Issuer has been live in Campinas since **14 January 2027** and replaces the issuing done inside Protheus. At its first month-end close it peaked at 9,870 invoices per hour with nothing stuck. Recife comes in the next phase.

| Item | Value |
|---|---|
| Period | 05.10.2026 to 29.01.2027 |
| Version delivered | 4.19.0 |
| Lead | Renata Albuquerque |
| Status | Delivered, with open items |

# What was delivered

- Issuing through an idempotent queue, with a safe resend after a timeout.
- Tax Portal with invoice lookup and reissue.
- Alerts on queue age and rejected messages, with runbook RB-FAT-006.
- 2.1 million SEFAZ events migrated with no loss.

# Scope against plan

| Deliverable | Planned | Actual | Status |
|---|---|---|---|
| Issuer in Campinas | Jan. 13 | Jan. 14 | Delivered |
| Tax Portal | Jan. 13 | Jan. 14 | Delivered |
| Cancellation from the Portal | Jan. 13 | — | Moved to phase 2 |
| Recife branch | Feb. 2027 | — | Out of this delivery |
| Dead-letter queue | not planned | Dec. 10 | Added after INC-2026-118 |

# Decisions

::adr

> *ADR-007 · Idempotent issuance queue.* Each issuance carries a key stored before the call to SEFAZ; a resend looks up the protocol instead of issuing again.

> *ADR-011 · Partition SEFAZ events by month.* Keeps the Portal lookup fast and turns 5-year archiving into a single command.

# Architecture as delivered

The API stores the invoice and publishes to the queue; the Issuer consumes it, signs the XML and calls SEFAZ. The diagram follows the project's model.

::diagram

# Data model

::diagram

::entities

# Quality and testing

::check

| Check | Target | Result |
|---|---|---|
| Load rehearsal | 12,000 invoices/h | 12,400 invoices/h, p95 6.2 s |
| API ↔ Issuer contract tests | all in CI | 38 of 38 passing |
| Duplicate invoices at close | 0 | 0 |
| Rehearsed rollback time | under 10 min | 7 min |

# Known issues

| No. | Issue | Workaround | Due |
|---|---|---|---|
| 1 | SEFAZ-SP taking over 40 s delays the confirmation on screen. | The Portal shows Issuing and refreshes by itself. | No date, depends on SEFAZ |
| 2 | Cancellation is still done in Protheus. | Tax follows the old procedure. | 26.02.2027 |
| 3 | The A1 certificate alert only arrives by email. | Weekly check on Mondays. | 12.02.2027 |

# Next steps

1. Cancellation from the Tax Portal, by February 26.
2. Recife in production before the volume peak, after a rehearsal at 15 thousand invoices per hour.
3. Switch off the old Protheus issuer after 30 days without use.

# Sign-off

| Name | Role | Date | Verdict |
|---|---|---|---|
| Cláudia Regina Monteiro | Sponsor | | |
| Luíza Fernandes de Carvalho | Tax | | |
| Thiago Nogueira Bastos | Operations | | |
| Renata Albuquerque | Delivery lead | | |

Accepting with reservations records each one as an item under next steps.
