---
title: Diário de bordo
description: Entradas datadas, a mais nova em cima
aesthetic: especime
category: operations
kind: Diário de bordo
name: Diário do projeto Faturamento ERP
code: DIA-FAT
version: 0.1
---

Uma entrada por dia em que algo mudou: o que aconteceu, o que se decidiu, o que travou. A mais nova em cima; nada se apaga, corrige-se com outra entrada.

| Desde 1 set. 2026 | Total |
|---|---|
| Entradas | 142 |
| Decisões | 23 |
| Bloqueios | 11, dois abertos |
| Marcos | 9 |
| Incidentes | 4 |

# Dezembro de 2026

## 04.12 · Nota

*Renata Albuquerque, 17:40.* Documento de arquitetura DOC-ARQ-014 na versão 1.3, com o modelo revisto para Recife. Revisão do comitê marcada para 11 de dezembro.

## 03.12 · Incidente

*Thiago Nogueira Bastos, 15:10.* Notas presas em emissão por 47 minutos depois do deploy 4.18.0 em Campinas. Rollback às 14:38; 1.284 mensagens reprocessadas. Relatório em INC-2026-118.

## 02.12 · Decisão

*Comitê de arquitetura, 11:05.* **ADR-011 aceita:** evento_sefaz passa a ser particionada por mês a partir de janeiro de 2027. Quatro votos a favor, nenhum contra.

## 02.12 · Bloqueio

*Marcos Vinícius Pereira, 09:30.* A carga de teste parou em 61%: 1.137 clientes duplicados no cadastro. Aguardando o Cadastro até 20 de dezembro.

## 01.12 · Marco

*Thiago Nogueira Bastos, 18:20.* Emissor NF-e 4.17.2 em produção nas duas filiais. Primeira semana inteira sem rejeição por duplicidade.

# Novembro de 2026

## 30.11 · Marco

*Thiago Nogueira Bastos, 19:05.* Fechamento de novembro sem nota presa. Pico de 9.870 notas por hora às 16h.

## 25.11 · Nota

*Renata Albuquerque, 14:00.* Pré-mortem da migração com oito pessoas. Três causas prováveis registradas em FAQ-MIG-002.

## 18.11 · Decisão

*Comitê de arquitetura, 11:30.* **ADR-007 aceita:** a emissão passa por fila idempotente.

| Revisor | Voto | Ressalva |
|---|---|---|
| Renata Albuquerque | A favor | — |
| Thiago Nogueira Bastos | A favor | — |
| Luíza Fernandes de Carvalho | A favor | Guardar a chave por 90 dias, não 30. |
| Felipe Sant’Anna | Abstenção | Não viu o teste de carga. |

## 17.11 · Nota

*Luíza Fernandes de Carvalho, 17:00.* O contador externo confirmou que a série 1 continua depois do corte; nada muda no SPED.
