---
title: Perguntas e respostas
description: Perguntas numeradas por tema, com status e dono
aesthetic: especime
category: decisions
kind: Perguntas e respostas
name: Perguntas sobre a migração do Protheus
code: FAQ-MIG-002
version: 0.1
---

O que a equipe de Faturamento mais perguntou desde que o Protheus 12 virou só leitura, em 3 de novembro. Respostas curtas; o detalhe fica no plano MIG-2026-04.

::toc

::pagebreak

# Prazos e corte

## Q01 Quando o Protheus deixa de emitir nota de vez?

Em **28 de fevereiro de 2027**, às 22:00. Depois disso ele continua aberto só para consulta.

*Respondida por Thiago Nogueira Bastos em 12.11.2026.*

## Q02 O que acontece com um pedido aberto na virada?

Pedidos abertos no Protheus às 22:00 do dia 28 são copiados para o Faturamento na carga de domingo e emitidos por lá.

*Respondida por Marcos Vinícius Pereira em 14.11.2026.*

## Q03 A filial Recife migra junto ou depois?

Ainda não decidido. Depende do ensaio de carga de janeiro.

*Em aberto. Dono: Renata Albuquerque. Prazo: 15.01.2027.*

# Dados

## Q04 As NF-e dos últimos 5 anos vêm para o banco novo?

Vêm os XML e os campos que o portal mostra. O resto fica no Protheus, que continua consultável.

*Respondida por Marcos Vinícius Pereira em 18.11.2026.*

## Q05 Quem corrige cliente duplicado antes da carga?

O Cadastro, com a lista que a Plataforma gera toda segunda-feira. Hoje são 1.137 duplicados.

*Respondida por Patrícia Lemos Duarte em 20.11.2026.*

# Fiscal

## Q06 Quem assina com o certificado A1 depois do corte?

**O Emissor novo, com o mesmo certificado.** O A1 de cada filial sai do disco da máquina antiga e vai para o cofre de chaves.

*Respondida por Luíza Fernandes de Carvalho em 19.11.2026.*

## Q07 A carta de correção muda de tela?

Ainda não sabemos. Se o Portal Fiscal não tiver a função até 15 de fevereiro, a carta de correção continua no Protheus por 60 dias.

*Em aberto. Dono: Ana Beatriz Coutinho. Prazo: 15.02.2027.*

# Pré-mortem

## Q08 Se a migração der errado em março, qual terá sido o motivo?

Fizemos o exercício em 25 de novembro com oito pessoas. As três causas mais citadas, com o sinal que avisaria cedo:

| Causa provável | Votos | Sinal cedo |
|---|---|---|
| A carga de 5 anos de XML não termina na janela. | 6 de 8 | O ensaio de 12 jan. passa de 4 h. |
| Comissão calculada sem as notas novas. | 5 de 8 | A prévia de fevereiro vem menor que a de janeiro. |
| Certificado de Recife só no servidor velho. | 3 de 8 | O Emissor não lista a filial REC1. |

*Respondida por Renata Albuquerque em 25.11.2026.*
