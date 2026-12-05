---
title: Domande e risposte
description: Domande numerate per tema, con stato e responsabile
aesthetic: especime
category: decisions
kind: Domande e risposte
name: Domande sulla migrazione di Protheus
code: FAQ-MIG-002
version: 0.1
---

Cosa ha chiesto più spesso il team di Fatturazione da quando Protheus 12 è diventato di sola lettura, il 3 novembre. Risposte brevi; il dettaglio sta nel piano MIG-2026-04.

::toc

::pagebreak

# Tempi e passaggio

## Q01 Quando Protheus smette definitivamente di emettere note?

Il **28 febbraio 2027**, alle 22:00. Dopo di allora resta aperto solo per la consultazione.

*Risposta di Thiago Nogueira Bastos il 12.11.2026.*

## Q02 Cosa succede a un ordine aperto al momento del passaggio?

Gli ordini aperti in Protheus alle 22:00 del 28 vengono copiati nella Fatturazione con il caricamento di domenica ed emessi da lì.

*Risposta di Marcos Vinícius Pereira il 14.11.2026.*

## Q03 La filiale di Recife migra insieme o dopo?

Non ancora deciso. Dipende dalla prova di carico di gennaio.

*Aperta. Responsabile: Renata Albuquerque. Scadenza: 15.01.2027.*

# Dati

## Q04 Le NF-e degli ultimi 5 anni passano nel nuovo database?

Passano gli XML e i campi che il portale mostra. Il resto resta in Protheus, che rimane consultabile.

*Risposta di Marcos Vinícius Pereira il 18.11.2026.*

## Q05 Chi corregge i clienti duplicati prima del caricamento?

L'Anagrafica, con l'elenco che la Piattaforma genera ogni lunedì. Oggi i duplicati sono 1.137.

*Risposta di Patrícia Lemos Duarte il 20.11.2026.*

# Fiscale

## Q06 Chi firma con il certificato A1 dopo il passaggio?

**Il nuovo Emittente, con lo stesso certificato.** L'A1 di ogni filiale esce dal disco della vecchia macchina e va nel key vault.

*Risposta di Luíza Fernandes de Carvalho il 19.11.2026.*

## Q07 La lettera di correzione cambia schermata?

Ancora non lo sappiamo. Se il Portale Fiscale non avrà la funzione entro il 15 febbraio, la lettera di correzione resta in Protheus per 60 giorni.

*Aperta. Responsabile: Ana Beatriz Coutinho. Scadenza: 15.02.2027.*

# Pre-mortem

## Q08 Se la migrazione va male a marzo, quale sarà stato il motivo?

Abbiamo fatto l'esercizio il 25 novembre con otto persone. Le tre cause più citate, con il segnale che avviserebbe presto:

| Causa probabile | Voti | Segnale precoce |
|---|---|---|
| Il caricamento di 5 anni di XML non finisce nella finestra. | 6 su 8 | La prova del 12 gen. supera le 4 h. |
| Provvigioni calcolate senza le note nuove. | 5 su 8 | L'anteprima di febbraio è inferiore a quella di gennaio. |
| Certificato di Recife solo sul vecchio server. | 3 su 8 | L'Emittente non elenca la filiale REC1. |

*Risposta di Renata Albuquerque il 25.11.2026.*
