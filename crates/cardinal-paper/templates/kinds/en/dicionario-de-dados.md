---
title: Data dictionary
description: Column by column, with examples
aesthetic: especime
category: database
kind: Data dictionary
name: ERP Billing data dictionary
code: DIC-FAT-003
version: 0.1
---

::toc

::pagebreak

# Conventions

All columns of the **faturamento** database, table by table: type, whether it accepts null, what it means and a real anonymized example. The examples come from September to November 2026, with tax IDs and names replaced.

| Item | Count |
|---|---|
| Tables | 14 |
| Columns | 212 |
| Indexes | 31 |
| Enum types | 6 |

# Issuing tables

## nota_fiscal

One row per model 55 NF-e. About **52k** rows per month; tax retention of **5 years**. Primary key id; natural key filial, serie, numero.

| Column | Type | Null | Description | Example |
|---|---|---|---|---|
| id | uuid | no | Internal identifier. | 6f1c…a9e2 |
| pedido_id | uuid | no | Source order (pedido.id). | 0b77…41d0 |
| serie | smallint | no | NF-e series at the branch. | 1 |
| numero | int | no | Sequential number per series. | 184302 |
| chave_acesso | char(44) | yes | SEFAZ key; null until authorization. | 3526 1204 … |
| status | nota_status | no | Current state of the invoice. | autorizada |
| cfop_principal | char(4) | no | CFOP of the largest line on the invoice. | 5102 |
| valor_total | numeric(14,2) | no | Sum of item_nota.valor_total. | 12,480.90 |
| filial | char(4) | no | Issuing branch. | CPS1 |
| protocolo | char(15) | yes | Authorization protocol. | 135261204771839 |
| emitida_em | timestamptz | yes | Authorization time. | 2026-12-03 14:52 |
| cancelada_em | timestamptz | yes | Cancellation time, if any. | — |
| criado_por | text | no | User or service that created it. | svc-api-fat |
| atualizado_em | timestamptz | no | Last change, set by a trigger. | 2026-12-03 14:52 |

## item_nota

One row per invoice item. About **610k** rows per month; the Recife branch is expected to double the volume in February 2027.

| Column | Type | Null | Description | Example |
|---|---|---|---|---|
| id | uuid | no | Internal identifier. | a40e…7c11 |
| nota_id | uuid | no | Invoice it belongs to. | 6f1c…a9e2 |
| sku | text | no | Product code in Protheus. | CX-ALC-70-1L |
| cfop | char(4) | no | CFOP of the item. | 6102 |
| quantidade | numeric(12,3) | no | Quantity in the sales unit. | 24.000 |
| valor_unit | numeric(14,4) | no | Unit price before taxes. | 18.9000 |
| valor_total | numeric(14,2) | no | Quantity times price, with discounts. | 453.60 |

## evento_sefaz

One row per event returned by SEFAZ: authorization, rejection, cancellation or correction letter. Partitioned by month from January 2027.

| Column | Type | Null | Description | Example |
|---|---|---|---|---|
| id | uuid | no | Internal identifier. | 91d3…02bf |
| nota_id | uuid | no | Invoice of the event, no foreign key. | 6f1c…a9e2 |
| tipo | evento_tipo | no | Event type. | autorizacao |
| codigo | smallint | no | SEFAZ return code. | 100 |
| recebido_em | timestamptz | no | Time the response arrived. | 2026-12-03 14:52 |

# Enum types

## nota_status

| Value | Meaning |
|---|---|
| rascunho | Created by the API, not sent yet. |
| em_emissao | Queued or waiting for SEFAZ. |
| autorizada | Authorized; has a key and protocol. |
| rejeitada | Refused by SEFAZ; can be corrected and resent. |
| cancelada | Canceled within the legal deadline. |

## evento_tipo

| Value | Meaning |
|---|---|
| autorizacao | Authorization response. |
| rejeicao | Rejection response, with the code. |
| cancelamento | Approved cancellation. |
| cce | Electronic correction letter. |

# Change history

| Version | Date | Change |
|---|---|---|
| 5 | 01.12.2026 | evento_sefaz becomes partitioned (ADR-011). |
| 4 | 14.11.2026 | filial column on nota_fiscal, for Recife. |
| 3 | 02.10.2026 | evento_tipo type gains the value cce. |
