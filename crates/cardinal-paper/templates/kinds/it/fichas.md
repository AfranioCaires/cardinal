---
title: Schede
description: Una scheda per voce, sempre con gli stessi campi
aesthetic: especime
category: architecture
kind: Catalogo
name: Catalogo dei servizi
code: CAT-SRV
version: 0.1
---

Una scheda per ogni servizio della Fatturazione ERP, sempre con gli stessi campi e una nota.

# Indice

| N. | Servizio | Responsabile | Criticità |
|---|---|---|---|
| 01 | API di Fatturazione | Thiago Nogueira Bastos | Alta |
| 02 | Emittente NF-e | Thiago Nogueira Bastos | Alta |
| 03 | Coda di emissione | Felipe Sant’Anna | Alta |
| 04 | Database faturamento | Marcos Vinícius Pereira | Alta |
| 05 | Integratore Protheus | Marcos Vinícius Pereira | Media |
| 06 | Portale Fiscale | Ana Beatriz Coutinho | Media |

# Emissione

## 01 API di Fatturazione

| Campo | Valore |
|---|---|
| Identificatore | api-faturamento |
| Stack | Rust, axum |
| Indirizzo | fat.santahelena.local/api |
| SLO | 99,9%, p95 di 300 ms |
| Dipende da | banco-faturamento, fila-emissao |
| Runbook | RB-FAT-001 |

Legge Protheus dalla replica; non scrive mai nella base dell'ERP.

## 02 Emittente NF-e

| Campo | Valore |
|---|---|
| Identificatore | emissor-nfe |
| Stack | Rust, tokio |
| Indirizzo | nfe.emitir (consuma) |
| SLO | p95 fino al protocollo di 10 s |
| Dipende da | fila-emissao, SEFAZ-SP, key vault |
| Runbook | RB-FAT-006 |

Rifiuta i messaggi senza chiave idempotente; non prova a indovinare.

## 03 Coda di emissione

| Campo | Valore |
|---|---|
| Identificatore | fila-emissao |
| Stack | RabbitMQ 3.13 |
| Indirizzo | amqp://mq01.cps:5672 |
| SLO | 0 messaggi persi |
| Dipende da | — |
| Runbook | RB-PLT-004 |

Messaggi non recapitabili in nfe.emitir.dlq; allarme sopra zero.

# Dati

## 04 Database faturamento

| Campo | Valore |
|---|---|
| Identificatore | banco-faturamento |
| Stack | PostgreSQL 16 |
| Indirizzo | pg-fat-01.cps:5432 |
| SLO | RPO di 5 min, RTO di 1 h |
| Dipende da | — |
| Runbook | RB-DAD-002 |

evento_sefaz partizionata per mese a partire da gennaio 2027.

## 05 Integratore Protheus

| Campo | Valore |
|---|---|
| Identificatore | integrador-protheus |
| Stack | Rust, cron |
| Indirizzo | pg-protheus-rep.cps:5432 |
| SLO | Ritardo inferiore a 10 min |
| Dipende da | Protheus 12 (replica) |
| Runbook | RB-FAT-003 |

Limite di 40 connessioni sulla replica durante la chiusura.

# Portali

## 06 Portale Fiscale

| Campo | Valore |
|---|---|
| Identificatore | portal-fiscal |
| Stack | React 18, Vite |
| Indirizzo | fiscal.santahelena.local |
| SLO | 99,5% in orario d'ufficio |
| Dipende da | api-faturamento, autenticador |
| Runbook | RB-FAT-010 |

Se è fuori servizio non si ferma l'emissione, solo la consultazione e la riemissione.
