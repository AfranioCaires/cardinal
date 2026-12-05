---
title: Database specification
description: Entities, indexes, constraints
aesthetic: especime
category: database
kind: Database specification
name: Billing database specification
code: DOC-BD-007
version: 0.1
---

::toc

::pagebreak

# Overview

Entities, keys, indexes and constraints of the **faturamento** (billing) database on PostgreSQL 16, with the project's logical model. The database serves the Billing API, the NF-e Issuer and the Fiscal Portal; Protheus is read through the replica and never written to.

| Item | Count | Note |
|---|---|---|
| Entities | 14 | 5 of them cover issuing |
| Relationships | 19 | All with a foreign key, except evento_sefaz |
| Indexes | 31 | 6 unique |
| Constraints | 46 | Besides primary and foreign keys |

## Environments

| Environment | Server | Version | Backup |
|---|---|---|---|
| Production | pg-fat-01.cps | PostgreSQL 16.4 | Continuous, 5 min RPO |
| Staging | pg-fat-hml.cps | PostgreSQL 16.4 | Daily |
| Development | Local container | PostgreSQL 16 | None |

# Logical model

Five of the 14 tables cover issuing. **nota_fiscal** is the only one with a natural key, the 44-digit access key that SEFAZ returns on authorization.

::diagram

## Entities

| Table | Primary key | Rows per month | Retention |
|---|---|---|---|
| pedido | id | 48k | 5 years |
| nota_fiscal | id | 52k | 5 years |
| item_nota | id | 610k | 5 years |
| evento_sefaz | id, recebido_em | 71k | 5 years, partitioned by month |
| cliente | id | 300 | While active |

## Relationships

- **pedido 1 — N nota_fiscal**: an order can produce more than one invoice when stock ships from two branches.
- **nota_fiscal 1 — N item_nota**: items never change after authorization.
- **nota_fiscal 1 — N evento_sefaz**: authorization, cancellation and correction letter. No foreign key, because of partitioning (ADR-011).

# Indexes

| Table | Index | Columns | Type |
|---|---|---|---|
| nota_fiscal | nf_chave_uq | chave_acesso | UNIQUE |
| nota_fiscal | nf_pedido_ix | pedido_id | B-tree |
| nota_fiscal | nf_status_emitida_ix | status, emitida_em DESC | B-tree |
| item_nota | item_nota_nota_ix | nota_id | B-tree |
| evento_sefaz | evento_nota_tipo_ix | nota_id, tipo | B-tree |
| pedido | pedido_protheus_uq | filial, numero_protheus | UNIQUE |

The **nf_status_emitida_ix** index serves the Fiscal Portal list, which always filters by status and sorts by authorization time.

# Constraints

| Constraint | Table | Rule |
|---|---|---|
| nf_serie_ck | nota_fiscal | serie BETWEEN 1 AND 889; series 890 to 999 belong to the tax authority. |
| nf_numero_uq | nota_fiscal | Number unique per branch and series. |
| item_valor_ck | item_nota | valor_unit >= 0 and quantidade > 0. |
| evento_imutavel | evento_sefaz | Trigger that rejects UPDATE and DELETE. |

# Conventions

- Table and column names in Portuguese, singular and in snake_case.
- Every table has an id of type uuid, criado_por and atualizado_em, the latter maintained by a trigger.
- Monetary values in numeric(14,2); never in float.
- Dates and times in timestamptz, stored in UTC.
