---
title: Technical onboarding
description: Architecture, setup, first week
aesthetic: especime
category: operations
kind: Onboarding guide
name: Onboarding for the Billing team
code: ONB-FAT-001
version: 0.1
---

::toc

::pagebreak

# Welcome

This guide is for whoever joins the Platform team. By the end of the first week you will have the system running on your machine, know where each piece lives and have shipped your first change to production, with someone beside you.

> [!TIP]
> If something here does not work, the guide is wrong. Fix it the same day: it makes a great first change.

# Background

Billing ERP receives the closed orders from Protheus 12, issues the NF-e at SEFAZ-SP and stores the protocol of each invoice. It serves Campinas, Santos and Recife and peaks at **12 thousand invoices per hour** at month-end close. A stuck invoice means a truck that cannot leave, which is why the queue has an alarm and an on-call.

# Architecture on one page

The Tax Portal talks only to the API. The API stores the invoice and publishes the issuance to the queue; the NF-e Issuer consumes the queue, signs the XML and calls SEFAZ. The reasoning behind each choice is in DOC-ARQ-014.

::diagram

# Local setup

On the Friday before you start, ask for access to GitLab, the VPN and the staging vault. Without the test certificate the Issuer will not start.

```sh
git clone git@gitlab.internal:faturamento/fat-infra.git
cd fat-infra && make bootstrap
docker compose up -d postgres rabbitmq sefaz-simulada
```

```sh
cd ../fat-api && cargo run
cd ../emissor-nfe && cargo run -- --sefaz http://localhost:8089
```

You are done when a sample order (`fat-ops pedido criar --exemplo`) shows up in the Portal as Authorized in under 10 s.

# Repositories and services

| Repository | What it is | Stack | Owner |
|---|---|---|---|
| fat-api | Orders, invoices and queue publishing | Rust · axum | Renata Albuquerque |
| emissor-nfe | Signing and transmission to SEFAZ | Rust · tokio | Thiago Nogueira Bastos |
| portal-fiscal | Lookup and reissue | React 18 | Felipe Sant’Anna |
| fat-infra | Compose, Kubernetes and alerts | YAML | Thiago Nogueira Bastos |
| fat-ops | Command line for operations | Rust | Platform team |

| Environment | Address | Who can deploy |
|---|---|---|
| Local | localhost:5173 | You |
| Staging | staging.billing.internal | Anyone on the team |
| Production | billing.internal | The pipeline, with one approval |

# Conventions

- One change per merge request, kept small, with the reason in the description.
- Commits follow Conventional Commits: `feat(api): …`, `fix(emissor): …`.
- A contract test between API and Issuer is mandatory when the message changes (see INC-2026-118).
- A decision that is hard to undo gets an ADR before any code.
- No deploys after 15:00 on Fridays or in the last three days of the month.

# First week

| Day | Task | Done when |
|---|---|---|
| 1 | Accounts, local setup and lunch with the team. | The sample invoice is authorized. |
| 2 | Read DOC-ARQ-014 and the INC-2026-118 report. | You can explain the queue in five minutes. |
| 3 | Shadow the on-call and rehearse RB-FAT-006. | The staging queue is back to zero. |
| 4 | Pick up a task labelled first-change. | Merge request open. |
| 5 | Deploy to production with your buddy. | The change is live and you noted what this guide was missing. |

# Who to ask

| Topic | Person | Where |
|---|---|---|
| Architecture and decisions | Renata Albuquerque | #fat-arquitetura |
| Queue, deploys and on-call | Thiago Nogueira Bastos | #fat-plataforma |
| Tax rules | Luíza Fernandes de Carvalho | #fiscal-duvidas |
| Data and reports | Marcos Vinícius Pereira | #fat-dados |
| Access and secrets | Felipe Sant’Anna | Security ticket |

Stuck for more than half an hour? Ask in the channel, with the command you ran and the error. Nobody expects you to work it out alone.

---

# Glossary

| Term | Definition |
|---|---|
| NF-e | Electronic invoice, authorized by the state's SEFAZ |
| SEFAZ | State tax authority |
| SC5 | Protheus sales orders table |
| Idempotency | Sending again does not issue a second invoice |
| Buddy | The person who looks after you in your first month |
