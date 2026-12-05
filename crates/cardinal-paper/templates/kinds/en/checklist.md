---
title: Checklist
description: Fields, items with evidence and sign-offs
aesthetic: especime
category: operations
kind: Checklist
name: Billing go-live checklist
code: CHK-FAT-GL
version: 0.1
---

| Field | Value |
|---|---|
| Branch | Campinas (CPS1) |
| Window | 13.01.2027, 22:00 to 02:00 |
| Version | 4.19.0 |
| Coordinator | Thiago Nogueira Bastos |
| Tax on call | Luíza Fernandes de Carvalho |
| Change request | GMUD-2027-0042 |

# Before the window

| No. | Item | Who | When | Evidence |
|---|---|---|---|---|
| 1.1 | Full rehearsal in staging with the 30.12.2026 database. | MVP | 08.01 16:20 | 3 h 12 min |
| 1.2 | CPS1 A1 certificate installed in the Issuer and valid. | TNB | 09.01 10:05 | Expires on 22.09.2027 |
| 1.3 | Notice to inside sales and shipping. | DKS | 09.01 11:40 | Email of 09.01 |
| 1.4 | Protheus read-only from 21:30. | | | |
| 1.5 | Full database backup and restore test. | | | |

# Window opening

| No. | Item | Who | When | Evidence |
|---|---|---|---|---|
| 2.1 | nfe.emitir queue empty and old Issuer stopped. | | | |
| 2.2 | Migration applied; invoice count equal in both databases. | | | |
| 2.3 | Certificate read from the vault by the new Issuer. | | | |
| 2.4 | First test invoice authorized and canceled. | | | |

# Validation

| No. | Measure | Value read | Expected |
|---|---|---|---|
| 3.1 | Invoices authorized in the first hour. | | ≥ 300 |
| 3.2 | p95 from closed order to authorized invoice. | | ≤ 10 s |
| 3.3 | Messages in nfe.emitir.dlq. | | 0 |
| 3.4 | Duplicate rejections at SEFAZ-SP. | | 0 |

# Rollback criteria

If **any** item below happens before 01:30, the coordinator runs the rollback and Protheus goes back to issuing.

- More than 20 invoices in Issuing for more than 5 minutes.
- Any rejection for duplicate or repeated number.
- Fiscal Portal down for more than 10 minutes.
- Protheus received a new order after 21:30.

# Sign-offs

| Name | Role | Date and time | Go or no-go |
|---|---|---|---|
| Thiago Nogueira Bastos | Go-live coordinator | | |
| Luíza Fernandes de Carvalho | Tax and Compliance | | |
| Renata Albuquerque | Solutions Architecture | | |
| Cláudia Regina Monteiro | Finance manager, CPS1 | | |

Go requires all four signatures. A single no-go is enough to roll back.
