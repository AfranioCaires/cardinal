---
title: Migration plan
description: Steps, scripts, rollback
aesthetic: especime
category: database
kind: Migration plan
name: Partition evento_sefaz
code: MIG-2026-04
version: 0.1
---

::toc

::pagebreak

# Goal

Carry out ADR-011: create the partitioned table, copy 2.1 million events and swap the names inside the Saturday window, without losing a single SEFAZ event.

# Window and owners

| Item | Value |
|---|---|
| Window | 13.12.2026, 02:00 to 04:00 |
| Owner | Marcos Vinícius Pereira |
| Runs it | Thiago Nogueira Bastos |
| Issuing during the window | In contingency (RB-FAT-006) |
| Rehearsal in staging | 06.12.2026, 1 h 12 min |

# Steps

| Step | What it does | Estimate | Script |
|---|---|---|---|
| 1 | Pause the nfe.emitir queue | 1 min | — |
| 2 | Back up evento_sefaz | 15 min | 02_backup.sh |
| 3 | Create the partitioned table | 2 min | 03_criar.sql |
| 4 | Copy the events | 48 min | 04_copiar.sql |
| 5 | Swap the names | 1 min | 05_trocar.sql |
| 6 | Verify | 10 min | 06_conferir.sql |
| 7 | Resume the queue | 1 min | — |

## Create the partitioned table

```sql
BEGIN;
CREATE TABLE evento_sefaz_p (LIKE evento_sefaz INCLUDING ALL)
  PARTITION BY RANGE (recebido_em);
SELECT partman.create_parent('public.evento_sefaz_p', 'recebido_em',
  'native', 'monthly', p_premake := 3);
COMMIT;
```

## Copy the events

```sql
INSERT INTO evento_sefaz_p
SELECT * FROM evento_sefaz
WHERE recebido_em >= '2021-12-01';
ANALYZE evento_sefaz_p;
```

## Swap the names

```sql
BEGIN;
LOCK TABLE evento_sefaz IN ACCESS EXCLUSIVE MODE;
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_antiga;
ALTER TABLE evento_sefaz_p RENAME TO evento_sefaz;
COMMIT;
```

# Verification

| Check | Expected | Dec. 6 rehearsal |
|---|---|---|
| COUNT(*) equal in both tables | 2,104,388 | 2,104,388 |
| Partitions created | 61 | 61 |
| Portal query, p95 | < 60 ms | 41 ms |

# Rollback

Up to step 5, just **drop** evento_sefaz_p. After it, rename back; the old table stays for 14 days before being deleted.

```sql
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_p;
ALTER TABLE evento_sefaz_antiga RENAME TO evento_sefaz;
```

# Communication

- Notice to Tax and to shipping on the Thursday before.
- Message in the #fat-mudancas channel when the window opens and closes.
- Verification result attached to change request GMUD-2026-0198.
