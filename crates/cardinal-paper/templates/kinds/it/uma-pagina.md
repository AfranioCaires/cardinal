---
title: Una pagina
description: Otto celle su un foglio
aesthetic: especime
category: decisions
kind: Canvas di proposta
name: Riconciliazione dei Pix in tempo reale
code: CNV-2026-031
version: 0.1
numbering: false
---

Una pagina per il comitato del 9 dicembre: sostituire il file del giorno dopo con i webhook Pix della banca e registrare ogni incasso in pochi minuti.

## 01 Problema

Il Pix ricevuto compare nella Fatturazione solo il giorno dopo, quando il file di ritorno arriva alle 06:10. A novembre **1.912 su 50.317** incassi (3,8%) sono finiti nella coda delle discrepanze.

## 02 Proposta

Ricevere il webhook Pix nell'API di Fatturazione e abbinarlo all'addebito tramite il txid. Ciò che non si abbina entro 15 minuti va nelle discrepanze con il motivo; il file giornaliero diventa un controllo.

## 03 Metriche

| Metrica | Oggi | Obiettivo |
|---|---|---|
| Dal pagamento alla registrazione | 18 h | 2 min |
| Discrepanza | 3,8% | < 1% |
| Sblocchi manuali al mese | 640 | 0 |

## 04 Rischi

- La banca rinvia il webhook fino a 5 volte; senza chiave su endToEndId la registrazione si duplica.
- Il Pix pagato da terzi continua ad andare nelle discrepanze.
- Il certificato mTLS del webhook scade il 14.03.2027.

## 05 Fuori ambito

Rimborso dei Pix tramite MED, altre banche e modifiche al portale del cliente.

## 06 Costi e tempi

**3 settimane, 2 persone.** Nessuna nuova licenza. Pilota a Campinas il 13.01.2027.

## 07 Decisione

- Approvare così com'è.
- Approvare solo il pilota a Campinas.
- Rivedere nel 1° trimestre 2027.

## 08 Responsabili

| Parte | Responsabile |
|---|---|
| Proposta | Renata Albuquerque |
| API e webhook | Thiago Nogueira Bastos |
| Regola fiscale | Luíza Fernandes de Carvalho |
| Tesoreria | Débora Kamimura Santos |
