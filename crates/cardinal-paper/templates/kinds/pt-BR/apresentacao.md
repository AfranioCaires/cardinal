---
title: Apresentação
description: Uma ideia por página, frase e número
aesthetic: especime
category: presentations
kind: Apresentação
name: Revisão trimestral de arquitetura
code: RTA-2026-Q4
version: 0.1
numbering: false
---

# As cinco ideias

1. A fila segurou o fechamento de novembro.
2. Recife cabe no que já temos.
3. O emissor antigo custa mais que um novo.
4. Três riscos para o primeiro trimestre.
5. O que pedimos ao comitê.

| Apresenta | Com | Onde |
|---|---|---|
| Renata Albuquerque, Arquitetura de Soluções | Thiago Nogueira Bastos e Marcos Vinícius Pereira | Sala 3, 14:00, 40 minutos |

::pagebreak

# A fila segurou o fechamento de novembro.

Desde a ADR-007, a SEFAZ lenta não trava mais o portal: a nota espera na fila, não o faturista.

| p95 até a nota, outubro | p95 até a nota, novembro | Notas perdidas |
|---|---|---|
| 41 s | **6,2 s** | 0 de 52.024 |

::pagebreak

# Recife cabe no que já temos.

O ensaio de 27 de novembro simulou o volume das duas filiais: 12.400 notas por hora, com p95 de 6,2 s. Nenhuma máquina nova.

| Notas por hora no ensaio | Pico real de novembro | Folga |
|---|---|---|
| 12.400 | 9.870 | 26% |

::pagebreak

# O emissor antigo custa mais que um novo.

Somando a nota técnica de abril, a segunda filial e o cofre de chaves, o remendo passa do custo da reescrita antes de setembro.

| Remendar | Reescrever | Prazo |
|---|---|---|
| R$ 340 mil em 2027 | R$ 310 mil | 4 meses |

::pagebreak

# Três riscos para o primeiro trimestre.

1. A carga de 5 anos de XML não terminar na janela de domingo.
2. A comissão de fevereiro calculada sem as notas novas.
3. O certificado de Recife instalado só no servidor velho.

::pagebreak

# O que pedimos ao comitê.

> Aprovar a reescrita do emissor, com início em 6 de janeiro e o antigo desligado em 30 de junho de 2027.
