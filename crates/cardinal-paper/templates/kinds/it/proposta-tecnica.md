---
title: Proposta tecnica (RFC)
description: Problema, proposta, fasi
aesthetic: especime
category: architecture
kind: Proposta tecnica
name: Riconciliazione dei Pix in tempo reale
code: RFC-023
version: 0.1
---

::toc

::pagebreak

# Sintesi

Sostituire il batch notturno di riconciliazione (ADR-009) con eventi del PSP, in modo che l'ordine pagato diventi nota in pochi minuti. Commenti fino al **12 dicembre 2026**; decisione nel comitato del 15 dicembre. Se accettata, questa proposta sostituisce l'ADR-009.

# Problema

Il Pix ricevuto compare nella Fatturazione solo il giorno dopo, quando il file di ritorno della banca arriva alle 06:10. Fino ad allora l'ordine resta in Attesa di pagamento e il Commerciale lo sblocca a mano.

| Indicatore | Oggi | Fonte |
|---|---|---|
| Tempo tra pagamento e registrazione | 18 h | Riconciliatore, nov. 2026 |
| Incassi con discrepanza | 3,8% | Riconciliatore, nov. 2026 |
| Sblocchi manuali al mese | 640 | Commerciale |

# Proposta

Ricevere il webhook Pix della banca nell'API di Fatturazione, salvarlo in pix_recebido e abbinarlo all'addebito tramite il txid generato in emissione. Ciò che non si abbina entro 15 minuti va nella coda delle discrepanze con il motivo. Il file del giorno dopo continua ad arrivare e diventa un controllo, non la fonte.

## Come funziona

::diagram

## Cosa non cambia

- La chiusura contabile giornaliera continua a leggere la tabella delle registrazioni.
- Il portale del cliente non cambia.
- I rimborsi tramite MED restano manuali.

# Piano a fasi

| Fase | Quando | Cosa succede |
|---|---|---|
| 1. Ombra | gen. 2027, 3 settimane | Il webhook scrive in parallelo; il batch notturno continua a valere. Misurare la discrepanza. |
| 2. Campinas | feb. 2027, 2 settimane | Riconciliazione per evento nella filiale di Campinas; il batch diventa solo controllo. |
| 3. Tutte | mar. 2027, 2 settimane | Entra Recife; il batch viene spento dopo 30 giorni senza discrepanze. |

# Alternative

| Alternativa | Perché no |
|---|---|
| Eseguire il batch ogni ora | La banca addebita per file e la discrepanza resta uguale. |
| Interrogare l'API della banca ogni minuto | Limite di 600 chiamate all'ora; non rientra nella chiusura. |

# Domande aperte

| N. | Domanda | Chi risponde |
|---|---|---|
| 1 | Il PSP garantisce la consegna almeno una volta? Serve l'idempotenza tramite endToEndId? | Thiago Nogueira Bastos |
| 2 | Un Pix restituito dopo l'autorizzazione della nota diventa annullamento o nota di reso? | Luíza Fernandes de Carvalho |
| 3 | Per quanto tempo può restare fuori servizio il webhook prima che torni valido il batch? | Thiago Nogueira Bastos |
| 4 | La riconciliazione per evento cambia la chiusura contabile giornaliera? | Cláudia Regina Monteiro |
| 5 | I segreti del webhook stanno nello stesso vault del certificato A1? | Felipe Sant’Anna |

# Revisori

| Revisore | Area | Stato |
|---|---|---|
| Renata Albuquerque | Architettura | Approvato |
| Luíza Fernandes de Carvalho | Fiscale | Ha chiesto modifiche |
| Marcos Vinícius Pereira | Dati | Approvato |
| Cláudia Regina Monteiro | Finanza | Approvato |
| Felipe Sant’Anna | Sicurezza | In sospeso |
