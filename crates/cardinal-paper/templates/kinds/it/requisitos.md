---
title: Requisiti
description: Requisiti con criteri
aesthetic: especime
category: architecture
kind: Requisiti
name: Requisiti della filiale di Recife
code: REQ-REC-001
version: 0.1
---

::toc

::pagebreak

# Obiettivo e ambito

Cosa deve fare la Fatturazione ERP perché la filiale di Recife emetta a partire da febbraio 2027, e come sapremo che lo fa.

> Recife emette la prima nota il 1° febbraio 2027.

## Nell'ambito

- Emissione di NF-e modello 55 nel Pernambuco.
- ICMS-ST sulle vendite da San Paolo al Pernambuco.
- Portale Fiscale con la filiale su ogni nota.
- XML autorizzato per lo studio contabile.

## Fuori ambito

| Voce | Motivo | Quando |
|---|---|---|
| NFC-e al banco | Recife non vende al banco fino al 2028. | Senza data |
| CT-e proprio | Trasporto in outsourcing. | Rivalutare nel 2027 |
| Storico in Protheus | Resta in Protheus; il portale mostra solo le note nuove. | Non verrà fatto |

# Parti interessate

| Ruolo | Persona | Interesse |
|---|---|---|
| Architettura | Renata Albuquerque | Analisi e validazione tecnica. |
| Fiscale | Luíza Fernandes de Carvalho | Regole di ICMS-ST e serie. |
| Filiale di Recife | Direzione locale | Data di avvio e formazione. |

# Requisiti funzionali

| ID | Requisito | Priorità | Criterio di accettazione |
|---|---|---|---|
| RF-01 | Emettere NF-e dalla filiale di Recife con serie propria. | Alta | Nota autorizzata nel collaudo PE con serie 1. |
| RF-02 | Calcolare l'ICMS-ST per i prodotti provenienti da SP con destinazione PE. | Alta | Valori uguali a quelli del foglio del Fiscale su 50 note. |
| RF-03 | Mostrare nel portale la filiale emittente su ogni nota. | Media | Filtro per filiale nell'elenco delle note. |
| RF-04 | Riemettere la nota rifiutata senza ridigitare l'ordine. | Alta | Rifiuto 539 risolto con un clic. |
| RF-05 | Esportare l'XML autorizzato per lo studio contabile. | Bassa | File giornaliero su SFTP alle 06:00. |

# Requisiti non funzionali

| ID | Requisito | Priorità | Criterio di accettazione |
|---|---|---|---|
| RNF-01 | Autorizzazione entro 30 s al p95 fuori dalle chiusure. | Alta | Misurata per 14 giorni consecutivi. |
| RNF-02 | Nessuna richiesta del portale attende la SEFAZ. | Alta | Test di carico con la SEFAZ simulata a 40 s. |
| RNF-03 | Certificato A1 di Recife nel vault, mai su disco. | Alta | Revisione di sicurezza firmata. |

# Priorità

**Alta** blocca l'ingresso in produzione; **Media** entra entro 30 giorni dopo; **Bassa** va nel backlog della filiale.

# Glossario

| Termine | Definizione |
|---|---|
| NF-e | Nota fiscale elettronica, modello 55. |
| ICMS-ST | ICMS per sostituzione tributaria, versata da chi vende. |
| SEFAZ | Segreteria delle Finanze dello stato, che autorizza le note. |
