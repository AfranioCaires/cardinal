---
title: Diario di bordo
description: Voci datate, la più recente in alto
aesthetic: especime
category: operations
kind: Diario di bordo
name: Diario del progetto Fatturazione ERP
code: DIA-FAT
version: 0.1
---

Una voce per ogni giorno in cui qualcosa è cambiato: cosa è successo, cosa si è deciso, cosa si è bloccato. La più recente in alto; nulla si cancella, si corregge con un'altra voce.

| Dal 1° set. 2026 | Totale |
|---|---|
| Voci | 142 |
| Decisioni | 23 |
| Blocchi | 11, due aperti |
| Traguardi | 9 |
| Incidenti | 4 |

# Dicembre 2026

## 04.12 · Nota

*Renata Albuquerque, 17:40.* Documento di architettura DOC-ARQ-014 nella versione 1.3, con il modello rivisto per Recife. Revisione del comitato fissata all'11 dicembre.

## 03.12 · Incidente

*Thiago Nogueira Bastos, 15:10.* Note bloccate in emissione per 47 minuti dopo il deploy 4.18.0 a Campinas. Rollback alle 14:38; 1.284 messaggi rielaborati. Rapporto in INC-2026-118.

## 02.12 · Decisione

*Comitato di architettura, 11:05.* **ADR-011 accettata:** evento_sefaz diventa partizionata per mese a partire da gennaio 2027. Quattro voti a favore, nessuno contrario.

## 02.12 · Blocco

*Marcos Vinícius Pereira, 09:30.* Il caricamento di prova si è fermato al 61%: 1.137 clienti duplicati in anagrafica. In attesa dell'Anagrafica fino al 20 dicembre.

## 01.12 · Traguardo

*Thiago Nogueira Bastos, 18:20.* Emittente NF-e 4.17.2 in produzione in entrambe le filiali. Prima settimana intera senza rifiuti per duplicazione.

# Novembre 2026

## 30.11 · Traguardo

*Thiago Nogueira Bastos, 19:05.* Chiusura di novembre senza note bloccate. Picco di 9.870 note all'ora alle 16.

## 25.11 · Nota

*Renata Albuquerque, 14:00.* Pre-mortem della migrazione con otto persone. Tre cause probabili registrate in FAQ-MIG-002.

## 18.11 · Decisione

*Comitato di architettura, 11:30.* **ADR-007 accettata:** l'emissione passa per una coda idempotente.

| Revisore | Voto | Riserva |
|---|---|---|
| Renata Albuquerque | A favore | — |
| Thiago Nogueira Bastos | A favore | — |
| Luíza Fernandes de Carvalho | A favore | Conservare la chiave per 90 giorni, non 30. |
| Felipe Sant’Anna | Astensione | Non ha visto il test di carico. |

## 17.11 · Nota

*Luíza Fernandes de Carvalho, 17:00.* Il commercialista esterno ha confermato che la serie 1 continua dopo il passaggio; nel SPED non cambia nulla.
