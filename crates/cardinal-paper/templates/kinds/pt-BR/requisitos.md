---
title: Requisitos
description: Requisitos com critérios
aesthetic: especime
category: architecture
kind: Requisitos
name: Requisitos da filial Recife
code: REQ-REC-001
version: 0.1
---

::toc

::pagebreak

# Objetivo e escopo

O que o Faturamento ERP precisa fazer para a filial Recife emitir a partir de fevereiro de 2027, e como saberemos que faz.

> Recife emite a primeira nota em 1º de fevereiro de 2027.

## No escopo

- Emissão de NF-e modelo 55 em Pernambuco.
- ICMS-ST nas vendas de São Paulo para Pernambuco.
- Portal Fiscal com a filial em cada nota.
- XML autorizado para o escritório contábil.

## Fora de escopo

| Item | Motivo | Quando |
|---|---|---|
| NFC-e no balcão | Recife não vende no balcão até 2028. | Sem data |
| CT-e próprio | Transporte terceirizado. | Reavaliar em 2027 |
| Histórico no Protheus | Fica no Protheus; o portal mostra só notas novas. | Não fará |

# Partes interessadas

| Papel | Pessoa | Interesse |
|---|---|---|
| Arquitetura | Renata Albuquerque | Levantamento e validação técnica. |
| Fiscal | Luíza Fernandes de Carvalho | Regras de ICMS-ST e série. |
| Filial Recife | Gerência local | Data de início e treinamento. |

# Requisitos funcionais

| ID | Requisito | Prioridade | Critério de aceite |
|---|---|---|---|
| RF-01 | Emitir NF-e pela filial Recife com série própria. | Alta | Nota autorizada em homologação PE com série 1. |
| RF-02 | Calcular ICMS-ST para produtos vindos de SP com destino a PE. | Alta | Valores iguais aos da planilha do Fiscal em 50 notas. |
| RF-03 | Mostrar no portal a filial emissora em cada nota. | Média | Filtro por filial na lista de notas. |
| RF-04 | Reemitir a nota rejeitada sem redigitar o pedido. | Alta | Rejeição 539 resolvida em um clique. |
| RF-05 | Exportar o XML autorizado para o escritório contábil. | Baixa | Arquivo diário em SFTP às 06:00. |

# Requisitos não funcionais

| ID | Requisito | Prioridade | Critério de aceite |
|---|---|---|---|
| RNF-01 | Autorização em até 30 s no p95 fora dos fechamentos. | Alta | Medido por 14 dias seguidos. |
| RNF-02 | Nenhuma requisição do portal espera pela SEFAZ. | Alta | Teste de carga com a SEFAZ simulada a 40 s. |
| RNF-03 | Certificado A1 de Recife no cofre, nunca em disco. | Alta | Revisão de segurança assinada. |

# Prioridade

**Alta** bloqueia a entrada em produção; **Média** entra até 30 dias depois; **Baixa** vai para o backlog da filial.

# Glossário

| Termo | Definição |
|---|---|
| NF-e | Nota fiscal eletrônica, modelo 55. |
| ICMS-ST | ICMS por substituição tributária, recolhido por quem vende. |
| SEFAZ | Secretaria da Fazenda do estado, que autoriza as notas. |
