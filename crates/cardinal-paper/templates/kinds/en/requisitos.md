---
title: Requirements
description: Requirements with criteria
aesthetic: especime
category: architecture
kind: Requirements
name: Recife branch requirements
code: REQ-REC-001
version: 0.1
---

::toc

::pagebreak

# Goal and scope

What Billing ERP needs to do for the Recife branch to issue from February 2027, and how we will know it does.

> Recife issues its first invoice on February 1, 2027.

## In scope

- Issuing model 55 NF-e in Pernambuco.
- ICMS-ST on sales from São Paulo to Pernambuco.
- Fiscal Portal with the branch on every invoice.
- Authorized XML for the accounting firm.

## Out of scope

| Item | Reason | When |
|---|---|---|
| NFC-e at the counter | Recife does not sell over the counter until 2028. | No date |
| Own CT-e | Outsourced transport. | Reassess in 2027 |
| History in Protheus | Stays in Protheus; the portal shows only new invoices. | Won't do |

# Stakeholders

| Role | Person | Interest |
|---|---|---|
| Architecture | Renata Albuquerque | Requirements gathering and technical validation. |
| Tax | Luíza Fernandes de Carvalho | ICMS-ST and series rules. |
| Recife branch | Local management | Start date and training. |

# Functional requirements

| ID | Requirement | Priority | Acceptance criterion |
|---|---|---|---|
| RF-01 | Issue NF-e from the Recife branch with its own series. | High | Invoice authorized in the PE test environment with series 1. |
| RF-02 | Calculate ICMS-ST for products coming from SP bound for PE. | High | Values match the Tax spreadsheet on 50 invoices. |
| RF-03 | Show the issuing branch on every invoice in the portal. | Medium | Branch filter on the invoice list. |
| RF-04 | Reissue a rejected invoice without retyping the order. | High | Rejection 539 resolved in one click. |
| RF-05 | Export the authorized XML to the accounting firm. | Low | Daily file on SFTP at 06:00. |

# Non-functional requirements

| ID | Requirement | Priority | Acceptance criterion |
|---|---|---|---|
| RNF-01 | Authorization within 30 s at p95 outside the closing periods. | High | Measured for 14 days in a row. |
| RNF-02 | No portal request waits on SEFAZ. | High | Load test with SEFAZ simulated at 40 s. |
| RNF-03 | Recife's A1 certificate in the vault, never on disk. | High | Signed security review. |

# Priority

**High** blocks going to production; **Medium** lands within 30 days after; **Low** goes to the branch backlog.

# Glossary

| Term | Definition |
|---|---|
| NF-e | Electronic invoice (nota fiscal eletrônica), model 55. |
| ICMS-ST | State sales tax under tax substitution, collected by the seller. |
| SEFAZ | The state Treasury Department, which authorizes invoices. |
