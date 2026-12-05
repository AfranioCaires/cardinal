---
title: Decision record (ADR)
description: Context, decision, alternatives
aesthetic: especime
category: decisions
kind: Decision record
name: Partition SEFAZ events by month
code: ADR-011
version: 0.1
---

| Number | Status | Date | Decided by |
|---|---|---|---|
| ADR-011 | Proposed | 02.12.2026 | Architecture committee |

# Context

The evento_sefaz table has **2.1 million** rows and grows by 71k per month. The portal's per-invoice query takes **380 ms** at p95 and the table's VACUUM has gone past 40 minutes.

Tax retention requires keeping 5 years, but the portal only queries the last 90 days. The Recife branch **doubles the volume** in February 2027.

# Decision

> Partition evento_sefaz by range on recebido_em, one partition per month, created 3 months ahead by pg_partman.

# Alternatives considered

| Alternative | Pros | Cons | Verdict |
|---|---|---|---|
| Monthly partition | Date pruning; VACUUM per partition; archiving is a DETACH. | The primary key now includes recebido_em. | **Chosen** |
| BRIN index | One line of SQL; nothing changes in the application. | Fixes neither VACUUM nor archiving. | Rejected |
| Move to the data lake | The database stays small. | The portal loses its history; the tax audit queries the database. | Rejected |

# Consequences

**Gain.** The 90-day query drops to about 40 ms; partitions older than 5 years leave with DETACH and go to cold archive.

**Cost.** The migration needs a 2-hour window (MIG-2026-04) and every foreign key to evento_sefaz ceases to exist.

# Review

| Reviewer | Area | Vote |
|---|---|---|
| Renata Albuquerque | Architecture | Approved |
| Thiago Nogueira Bastos | Platform | Approved |
| Cláudia Regina Monteiro | Finance | Approved |
| Felipe Sant’Anna | Security | Pending |

Review in **June 2027**, or sooner if a partition goes past 5 million rows.

---

Related: ADR-007 (idempotent issuing queue) and ADR-009 (nightly batch reconciliation).
