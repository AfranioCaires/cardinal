---
title: Questions and answers
description: Questions numbered by topic, with status and owner
aesthetic: especime
category: decisions
kind: Questions and answers
name: Questions about the Protheus migration
code: FAQ-MIG-002
version: 0.1
---

What the Billing team has asked most since Protheus 12 went read-only on November 3. Short answers; the detail lives in plan MIG-2026-04.

::toc

::pagebreak

# Deadlines and cutover

## Q01 When does Protheus stop issuing invoices for good?

On **February 28, 2027**, at 22:00. After that it stays open for lookups only.

*Answered by Thiago Nogueira Bastos on 12.11.2026.*

## Q02 What happens to an order that is open at the cutover?

Orders open in Protheus at 22:00 on the 28th are copied to Billing in the Sunday load and issued there.

*Answered by Marcos Vinícius Pereira on 14.11.2026.*

## Q03 Does the Recife branch migrate together or later?

Not decided yet. It depends on the January load rehearsal.

*Open. Owner: Renata Albuquerque. Due: 15.01.2027.*

# Data

## Q04 Do the NF-e from the last 5 years come to the new database?

The XML files and the fields the portal shows do. The rest stays in Protheus, which remains searchable.

*Answered by Marcos Vinícius Pereira on 18.11.2026.*

## Q05 Who fixes duplicate customers before the load?

Master Data, with the list Platform generates every Monday. Today there are 1,137 duplicates.

*Answered by Patrícia Lemos Duarte on 20.11.2026.*

# Tax

## Q06 Who signs with the A1 certificate after the cutover?

**The new Issuer, with the same certificate.** Each branch's A1 moves off the old machine's disk and into the key vault.

*Answered by Luíza Fernandes de Carvalho on 19.11.2026.*

## Q07 Does the correction letter change screens?

We do not know yet. If the Fiscal Portal does not have the feature by February 15, the correction letter stays in Protheus for 60 days.

*Open. Owner: Ana Beatriz Coutinho. Due: 15.02.2027.*

# Pre-mortem

## Q08 If the migration goes wrong in March, what will the reason have been?

We ran the exercise on November 25 with eight people. The three most cited causes, with the signal that would warn early:

| Likely cause | Votes | Early signal |
|---|---|---|
| The 5-year XML load does not finish within the window. | 6 of 8 | The Jan. 12 rehearsal runs past 4 h. |
| Commission calculated without the new invoices. | 5 of 8 | The February preview comes out lower than January's. |
| Recife certificate only on the old server. | 3 of 8 | The Issuer does not list branch REC1. |

*Answered by Renata Albuquerque on 25.11.2026.*
