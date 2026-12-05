---
title: Presentation
description: One idea per page, a sentence and a number
aesthetic: especime
category: presentations
kind: Presentation
name: Quarterly architecture review
code: RTA-2026-Q4
version: 0.1
numbering: false
---

# The five ideas

1. The queue held up the November close.
2. Recife fits within what we already have.
3. The old issuer costs more than a new one.
4. Three risks for the first quarter.
5. What we ask of the committee.

| Presenting | With | Where |
|---|---|---|
| Renata Albuquerque, Solutions Architecture | Thiago Nogueira Bastos and Marcos Vinícius Pereira | Room 3, 14:00, 40 minutes |

::pagebreak

# The queue held up the November close.

Since ADR-007, a slow SEFAZ no longer blocks the portal: the invoice waits in the queue, not the billing clerk.

| p95 to invoice, October | p95 to invoice, November | Lost invoices |
|---|---|---|
| 41 s | **6.2 s** | 0 of 52,024 |

::pagebreak

# Recife fits within what we already have.

The November 27 rehearsal simulated the volume of both branches: 12,400 invoices per hour, with a p95 of 6.2 s. No new machine.

| Invoices per hour in the rehearsal | Real November peak | Headroom |
|---|---|---|
| 12,400 | 9,870 | 26% |

::pagebreak

# The old issuer costs more than a new one.

Adding up the April technical note, the second branch and the key vault, patching passes the cost of the rewrite before September.

| Patch | Rewrite | Timeline |
|---|---|---|
| R$ 340 thousand in 2027 | R$ 310 thousand | 4 months |

::pagebreak

# Three risks for the first quarter.

1. The 5-year XML load not finishing within the Sunday window.
2. February's commission calculated without the new invoices.
3. Recife's certificate installed only on the old server.

::pagebreak

# What we ask of the committee.

> Approve the issuer rewrite, starting January 6 and with the old one shut down on June 30, 2027.
