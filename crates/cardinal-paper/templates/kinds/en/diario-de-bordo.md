---
title: Logbook
description: Dated entries, newest on top
aesthetic: especime
category: operations
kind: Logbook
name: Billing ERP project log
code: DIA-FAT
version: 0.1
---

One entry per day something changed: what happened, what was decided, what got blocked. Newest on top; nothing is erased, corrections are made with another entry.

| Since Sep. 1, 2026 | Total |
|---|---|
| Entries | 142 |
| Decisions | 23 |
| Blockers | 11, two open |
| Milestones | 9 |
| Incidents | 4 |

# December 2026

## 04.12 · Note

*Renata Albuquerque, 17:40.* Architecture document DOC-ARQ-014 at version 1.3, with the model revised for Recife. Committee review scheduled for December 11.

## 03.12 · Incident

*Thiago Nogueira Bastos, 15:10.* Invoices stuck in issuing for 47 minutes after deploy 4.18.0 in Campinas. Rollback at 14:38; 1,284 messages reprocessed. Report in INC-2026-118.

## 02.12 · Decision

*Architecture committee, 11:05.* **ADR-011 accepted:** evento_sefaz becomes partitioned by month from January 2027. Four votes in favor, none against.

## 02.12 · Blocker

*Marcos Vinícius Pereira, 09:30.* The test load stopped at 61%: 1,137 duplicate customers in the master data. Waiting on Master Data until December 20.

## 01.12 · Milestone

*Thiago Nogueira Bastos, 18:20.* NF-e Issuer 4.17.2 in production at both branches. First full week without a duplicate rejection.

# November 2026

## 30.11 · Milestone

*Thiago Nogueira Bastos, 19:05.* November close with no stuck invoices. Peak of 9,870 invoices per hour at 16:00.

## 25.11 · Note

*Renata Albuquerque, 14:00.* Migration pre-mortem with eight people. Three likely causes recorded in FAQ-MIG-002.

## 18.11 · Decision

*Architecture committee, 11:30.* **ADR-007 accepted:** issuing goes through an idempotent queue.

| Reviewer | Vote | Reservation |
|---|---|---|
| Renata Albuquerque | In favor | — |
| Thiago Nogueira Bastos | In favor | — |
| Luíza Fernandes de Carvalho | In favor | Keep the key for 90 days, not 30. |
| Felipe Sant’Anna | Abstention | Has not seen the load test. |

## 17.11 · Note

*Luíza Fernandes de Carvalho, 17:00.* The external accountant confirmed that series 1 continues after the cutover; nothing changes in SPED.
