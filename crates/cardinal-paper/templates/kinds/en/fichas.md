---
title: Cards
description: One card per item, always with the same fields
aesthetic: especime
category: architecture
kind: Catalog
name: Service catalog
code: CAT-SRV
version: 0.1
---

One card per Billing ERP service, always with the same fields and a note.

# Index

| No. | Service | Owner | Criticality |
|---|---|---|---|
| 01 | Billing API | Thiago Nogueira Bastos | High |
| 02 | NF-e Issuer | Thiago Nogueira Bastos | High |
| 03 | Issuing queue | Felipe Sant’Anna | High |
| 04 | Billing database | Marcos Vinícius Pereira | High |
| 05 | Protheus Integrator | Marcos Vinícius Pereira | Medium |
| 06 | Fiscal Portal | Ana Beatriz Coutinho | Medium |

# Issuing

## 01 Billing API

| Field | Value |
|---|---|
| Identifier | api-faturamento |
| Stack | Rust, axum |
| Address | fat.santahelena.local/api |
| SLO | 99.9%, p95 of 300 ms |
| Depends on | banco-faturamento, fila-emissao |
| Runbook | RB-FAT-001 |

Reads Protheus through the replica; never writes to the ERP database.

## 02 NF-e Issuer

| Field | Value |
|---|---|
| Identifier | emissor-nfe |
| Stack | Rust, tokio |
| Address | nfe.emitir (consumes) |
| SLO | p95 to protocol of 10 s |
| Depends on | fila-emissao, SEFAZ-SP, key vault |
| Runbook | RB-FAT-006 |

Rejects a message without an idempotency key; does not try to guess.

## 03 Issuing queue

| Field | Value |
|---|---|
| Identifier | fila-emissao |
| Stack | RabbitMQ 3.13 |
| Address | amqp://mq01.cps:5672 |
| SLO | 0 lost messages |
| Depends on | — |
| Runbook | RB-PLT-004 |

Dead letters in nfe.emitir.dlq; alert above zero.

# Data

## 04 Billing database

| Field | Value |
|---|---|
| Identifier | banco-faturamento |
| Stack | PostgreSQL 16 |
| Address | pg-fat-01.cps:5432 |
| SLO | RPO of 5 min, RTO of 1 h |
| Depends on | — |
| Runbook | RB-DAD-002 |

evento_sefaz partitioned by month from January 2027.

## 05 Protheus Integrator

| Field | Value |
|---|---|
| Identifier | integrador-protheus |
| Stack | Rust, cron |
| Address | pg-protheus-rep.cps:5432 |
| SLO | Lag under 10 min |
| Depends on | Protheus 12 (replica) |
| Runbook | RB-FAT-003 |

Limit of 40 connections on the replica during the close.

# Portals

## 06 Fiscal Portal

| Field | Value |
|---|---|
| Identifier | portal-fiscal |
| Stack | React 18, Vite |
| Address | fiscal.santahelena.local |
| SLO | 99.5% during business hours |
| Depends on | api-faturamento, autenticador |
| Runbook | RB-FAT-010 |

When it is down, issuing does not stop, only lookups and reissuing.
