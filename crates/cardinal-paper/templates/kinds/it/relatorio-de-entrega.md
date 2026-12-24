---
title: Rapporto di consegna
description: Ambito, decisioni, qualità, firma
aesthetic: especime
category: operations
kind: Rapporto di consegna
name: Nuovo emittente NF-e
code: ENT-FAT-2027-01
version: 0.1
---

::toc

::pagebreak

# Sintesi

Il nuovo Emittente NF-e è in produzione a Campinas dal **14 gennaio 2027** e sostituisce l'emissione fatta dentro Protheus. Alla prima chiusura di mese ha toccato 9.870 note all'ora nel picco, senza note bloccate. Recife entra nella fase successiva.

| Voce | Valore |
|---|---|
| Periodo | dal 05.10.2026 al 29.01.2027 |
| Versione consegnata | 4.19.0 |
| Responsabile | Renata Albuquerque |
| Stato | Consegnato, con punti aperti |

# Che cosa è stato consegnato

- Emissione tramite coda idempotente, con reinvio sicuro dopo un timeout.
- Portale Fiscale con consultazione e riemissione delle note.
- Allarmi sull'età della coda e sui messaggi rifiutati, con il runbook RB-FAT-006.
- Migrazione di 2,1 milioni di eventi della SEFAZ senza perdite.

# Ambito rispetto al piano

| Consegna | Previsto | Effettivo | Stato |
|---|---|---|---|
| Emittente a Campinas | 13.01 | 14.01 | Consegnato |
| Portale Fiscale | 13.01 | 14.01 | Consegnato |
| Annullamento dal Portale | 13.01 | — | Rinviato alla fase 2 |
| Filiale di Recife | feb. 2027 | — | Fuori da questa consegna |
| Dead letter queue | non prevista | 10.12 | Aggiunta dopo INC-2026-118 |

# Decisioni

::adr

> *ADR-007 · Coda di emissione idempotente.* Ogni emissione porta una chiave salvata prima della chiamata alla SEFAZ; un reinvio consulta il protocollo invece di emettere di nuovo.

> *ADR-011 · Partizionare gli eventi SEFAZ per mese.* La consultazione dal Portale resta rapida e l'archiviazione a 5 anni diventa un solo comando.

# Architettura consegnata

L'API salva la nota e la pubblica in coda; l'Emittente la consuma, firma l'XML e chiama la SEFAZ. Il diagramma segue il modello del progetto.

::diagram

# Modello dei dati

::diagram

::entities

# Qualità e test

::check

| Verifica | Obiettivo | Risultato |
|---|---|---|
| Prova di carico | 12.000 note/h | 12.400 note/h, p95 di 6,2 s |
| Test di contratto API ↔ Emittente | tutti nella CI | 38 su 38 superati |
| Note duplicate alla chiusura | 0 | 0 |
| Tempo di rollback provato | entro 10 min | 7 min |

# Problemi noti

| N. | Problema | Soluzione temporanea | Scadenza |
|---|---|---|---|
| 1 | Se la SEFAZ-SP supera i 40 s, la conferma a schermo arriva in ritardo. | Il Portale mostra In emissione e si aggiorna da solo. | Senza data, dipende dalla SEFAZ |
| 2 | L'annullamento si fa ancora in Protheus. | Il Fiscale segue la vecchia procedura. | 26.02.2027 |
| 3 | L'avviso sul certificato A1 arriva solo per email. | Controllo settimanale il lunedì. | 12.02.2027 |

# Prossimi passi

1. Annullamento dal Portale Fiscale, entro il 26 febbraio.
2. Recife in produzione prima del picco di volume, dopo una prova a 15 mila note all'ora.
3. Spegnere il vecchio emittente di Protheus dopo 30 giorni senza utilizzo.

# Accettazione

| Nome | Ruolo | Data | Esito |
|---|---|---|---|
| Cláudia Regina Monteiro | Sponsor | | |
| Luíza Fernandes de Carvalho | Fiscale | | |
| Thiago Nogueira Bastos | Operazioni | | |
| Renata Albuquerque | Responsabile della consegna | | |

Chi accetta con riserva annota ogni riserva come punto tra i prossimi passi.
