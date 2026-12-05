---
title: Architecture document
description: Context, containers, data, decisions
aesthetic: especime
category: architecture
name: Billing ERP architecture
code: DOC-ARQ-014
version: 0.1
---

::toc

::pagebreak

# Introduction

Billing ERP receives the closed orders from Protheus 12, issues the NF-e at SEFAZ-SP and stores the protocol of each invoice. It serves the three branches (Campinas, Santos and Recife) and replaces the issuing done today inside Protheus, which freezes at month-end close.

## Goals

1. Issue **12 thousand invoices per hour** at close without holding the order in Protheus.
2. Never issue the same invoice twice, even when SEFAZ returns a timeout.
3. Swap the issuer or the queue without touching the API or the database.

## Stakeholders

| Role | Person or team | Expectation |
|---|---|---|
| Product | Renata Albuquerque | Close without a stalled queue in Protheus |
| Development | Platform team | Stable contracts between API, queue and issuer |
| Operations | Thiago Nogueira Bastos | Safe resend and an alarm before the customer calls |
| Tax | Cláudia Regina Monteiro | Protocol and XML kept for 5 years |

# Constraints

- The A1 certificate of each branch lives in the Campinas data center and does not leave it.
- SEFAZ-SP takes over 40 s to respond at close; no portal call can wait for it.
- Rust for the new services; PostgreSQL 16 and RabbitMQ 3.13, which operations already maintains.

# Context

The Tax analyst uses the Tax Portal; Protheus 12 delivers the SC5 orders every 5 minutes; SEFAZ-SP authorizes the invoices.

::diagram

# Containers

The Tax Portal talks only to the API. The API stores the invoice and publishes the issuance to the queue; the NF-e Issuer consumes the queue, signs the XML and calls SEFAZ.

::diagram

| Container | Technology | Responsibility |
|---|---|---|
| Tax Portal | SPA · React 18 | Lookup and reissue |
| Billing API | Rust · axum | Orders, invoices and queue publishing |
| Issuance queue | RabbitMQ 3.13 | Pending issuances and dead letters |
| NF-e Issuer | Rust · tokio | Signing and transmission to SEFAZ |
| Billing database | PostgreSQL 16 | Orders, invoices, events and protocols |

# Decisions

> *ADR-007 · Idempotent issuance queue.* Each issuance carries a key stored before the call to SEFAZ; a resend with the same key looks up the protocol instead of issuing again. Accepted on 18.11.2026.

> *ADR-011 · Partition SEFAZ events by month.* The evento_sefaz table gets one partition per month, created 3 months ahead. Proposed on 02.12.2026.

# Risks and technical debt

- The Recife branch doubles its volume in February 2027; the November 27 rehearsal reached 12,400 invoices per hour with a p95 of 6.2 s.
- Protheus still delivers orders by file every 5 minutes; switching to events is planned for the second quarter.

---

# Glossary

| Term | Definition |
|---|---|
| NF-e | Electronic invoice, authorized by the state's SEFAZ |
| SC5 | Protheus sales orders table |
| Protocol | Number SEFAZ returns when it authorizes the invoice |
