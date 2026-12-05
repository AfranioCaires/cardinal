---
title: Incident report
description: Impact, timeline, actions
aesthetic: especime
category: operations
kind: Incident report
name: Invoices stuck in issuing
code: INC-2026-118
version: 0.1
---

| Severity | Date | Duration | On call |
|---|---|---|---|
| SEV-2 | 03.12.2026 | 47 min | Thiago Nogueira Bastos |

# Summary

An API release sent the invoice series as text; the Issuer silently refused it and the queue stalled for 47 minutes. No Campinas invoice was issued in that interval.

> Blameless: this report describes systems and decisions, not people.

# Impact

| Measure | Value |
|---|---|
| Orders affected | 1,284 |
| Invoices authorized after reprocessing | 1,191 |
| Messages dropped as duplicates | 93 |
| Shipments that left late | 37 |

# Timeline

| Time | Event |
|---|---|
| 13:58 | Billing API 4.18.0 deployed in Campinas. |
| 14:06 | First invoice stays in Issuing for more than 5 min. |
| 14:11 | The fila_nfe_idade alert above 300 s fires for the on-call. |
| 14:14 | On-call confirms: the Issuer rejects the message and does not ack. |
| 14:19 | Incident opened, SEV-2. Tax notified. |
| 14:26 | Cause found: serie field sent as text by 4.18.0. |
| 14:31 | Rollback to 4.17.2 started. |
| 14:38 | **Rollback complete; new invoices issue normally.** |
| 14:45 | Reprocessing of the 1,284 stuck messages (RB-FAT-006). |
| 14:53 | Queue empty. 1,191 invoices authorized, 93 dropped as duplicates. |

# Root cause

Version 4.18.0 swapped the serializer and started sending "serie": "1" instead of "serie": 1. The Issuer rejected the message with no dead-letter queue, so nothing showed up in the errors.

The contract test between the API and the Issuer **did not exist**; the unit test used the same serializer on both sides.

# Actions

| No. | Action | Owner | Due | Status |
|---|---|---|---|---|
| 1 | Dead-letter queue for nfe.emitir. | Thiago N. Bastos | Dec. 10 | Done |
| 2 | API ↔ Issuer contract test in CI. | Renata Albuquerque | Dec. 17 | In progress |
| 3 | Queue age alert at 120 s, not 300 s. | Thiago N. Bastos | Dec. 6 | Done |
| 4 | Canary deploy only in Campinas for 30 min. | Felipe Sant’Anna | Dec. 20 | Open |
| 5 | Notify Tax above 100 stuck invoices. | Luíza F. de Carvalho | Dec. 13 | Open |
| 6 | Review ADR-007 with the rejected-message case. | Renata Albuquerque | Dec. 15 | Open |

# What worked

- The rollback took 7 minutes, as the runbook predicted.
- The reprocessing did not duplicate a single invoice, thanks to the idempotency key from ADR-007.
- Tax was notified before the first customer called.
