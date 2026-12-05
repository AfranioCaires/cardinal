---
title: One page
description: Eight cells on one sheet
aesthetic: especime
category: decisions
kind: Proposal canvas
name: Real-time Pix reconciliation
code: CNV-2026-031
version: 0.1
numbering: false
---

One page for the December 9 committee: replace the next-day file with the bank's Pix webhooks and settle each receipt within minutes.

## 01 Problem

A received Pix only shows up in Billing the next day, when the return file arrives at 06:10. In November, **1,912 of 50,317** receipts (3.8%) fell into the mismatch queue.

## 02 Proposal

Receive the Pix webhook in the Billing API and match it to the charge by txid. Anything that does not match within 15 minutes goes to the mismatch queue with the reason; the daily file becomes a cross-check.

## 03 Metrics

| Metric | Today | Target |
|---|---|---|
| Paid to settled | 18 h | 2 min |
| Mismatch | 3.8% | < 1% |
| Manual releases per month | 640 | 0 |

## 04 Risks

- The bank resends the webhook up to 5 times; without a key on endToEndId the settlement duplicates.
- A Pix paid by a third party still goes to the mismatch queue.
- The webhook's mTLS certificate expires on 14.03.2027.

## 05 Out of scope

Pix refunds through MED, other banks and changes to the customer portal.

## 06 Cost and schedule

**3 weeks, 2 people.** No new license. Pilot in Campinas on 13.01.2027.

## 07 Decision

- Approve as is.
- Approve only the Campinas pilot.
- Revisit in Q1 2027.

## 08 Owners

| Part | Owner |
|---|---|
| Proposal | Renata Albuquerque |
| API and webhook | Thiago Nogueira Bastos |
| Tax rule | Luíza Fernandes de Carvalho |
| Treasury | Débora Kamimura Santos |
