---
title: Dicionário de dados
description: Coluna a coluna, com exemplos
aesthetic: especime
category: database
kind: Dicionário de dados
name: Dicionário de dados do Faturamento ERP
code: DIC-FAT-003
version: 0.1
---

::toc

::pagebreak

# Convenções

Todas as colunas do banco **faturamento**, tabela a tabela: tipo, se aceita nulo, o que significa e um exemplo real anonimizado. Os exemplos vêm de setembro a novembro de 2026, com CNPJ e nomes trocados.

| Item | Quantidade |
|---|---|
| Tabelas | 14 |
| Colunas | 212 |
| Índices | 31 |
| Tipos enumerados | 6 |

# Tabelas de emissão

## nota_fiscal

Uma linha por NF-e modelo 55. Cerca de **52 mil** linhas por mês; retenção fiscal de **5 anos**. Chave primária id; chave natural filial, serie, numero.

| Coluna | Tipo | Nulo | Descrição | Exemplo |
|---|---|---|---|---|
| id | uuid | não | Identificador interno. | 6f1c…a9e2 |
| pedido_id | uuid | não | Pedido de origem (pedido.id). | 0b77…41d0 |
| serie | smallint | não | Série da NF-e na filial. | 1 |
| numero | int | não | Número sequencial por série. | 184302 |
| chave_acesso | char(44) | sim | Chave da SEFAZ; nula até a autorização. | 3526 1204 … |
| status | nota_status | não | Situação atual da nota. | autorizada |
| cfop_principal | char(4) | não | CFOP da maior linha da nota. | 5102 |
| valor_total | numeric(14,2) | não | Soma de item_nota.valor_total. | 12.480,90 |
| filial | char(4) | não | Filial emissora. | CPS1 |
| protocolo | char(15) | sim | Protocolo de autorização. | 135261204771839 |
| emitida_em | timestamptz | sim | Hora da autorização. | 2026-12-03 14:52 |
| cancelada_em | timestamptz | sim | Hora do cancelamento, se houver. | — |
| criado_por | text | não | Usuário ou serviço que criou. | svc-api-fat |
| atualizado_em | timestamptz | não | Última mudança, por gatilho. | 2026-12-03 14:52 |

## item_nota

Uma linha por item da nota. Cerca de **610 mil** linhas por mês; a filial Recife deve dobrar o volume em fevereiro de 2027.

| Coluna | Tipo | Nulo | Descrição | Exemplo |
|---|---|---|---|---|
| id | uuid | não | Identificador interno. | a40e…7c11 |
| nota_id | uuid | não | Nota a que pertence. | 6f1c…a9e2 |
| sku | text | não | Código do produto no Protheus. | CX-ALC-70-1L |
| cfop | char(4) | não | CFOP do item. | 6102 |
| quantidade | numeric(12,3) | não | Quantidade na unidade de venda. | 24,000 |
| valor_unit | numeric(14,4) | não | Preço unitário sem impostos. | 18,9000 |
| valor_total | numeric(14,2) | não | Quantidade vezes preço, com descontos. | 453,60 |

## evento_sefaz

Uma linha por evento devolvido pela SEFAZ: autorização, rejeição, cancelamento ou carta de correção. Particionada por mês a partir de janeiro de 2027.

| Coluna | Tipo | Nulo | Descrição | Exemplo |
|---|---|---|---|---|
| id | uuid | não | Identificador interno. | 91d3…02bf |
| nota_id | uuid | não | Nota do evento, sem chave estrangeira. | 6f1c…a9e2 |
| tipo | evento_tipo | não | Tipo do evento. | autorizacao |
| codigo | smallint | não | Código de retorno da SEFAZ. | 100 |
| recebido_em | timestamptz | não | Hora em que a resposta chegou. | 2026-12-03 14:52 |

# Tipos enumerados

## nota_status

| Valor | Significado |
|---|---|
| rascunho | Criada pela API, ainda não enviada. |
| em_emissao | Na fila ou aguardando a SEFAZ. |
| autorizada | Autorizada; tem chave e protocolo. |
| rejeitada | Recusada pela SEFAZ; pode ser corrigida e reenviada. |
| cancelada | Cancelada dentro do prazo legal. |

## evento_tipo

| Valor | Significado |
|---|---|
| autorizacao | Resposta de autorização. |
| rejeicao | Resposta de rejeição, com o código. |
| cancelamento | Cancelamento homologado. |
| cce | Carta de correção eletrônica. |

# Histórico de mudanças

| Versão | Data | Mudança |
|---|---|---|
| 5 | 01.12.2026 | evento_sefaz passa a ser particionada (ADR-011). |
| 4 | 14.11.2026 | Coluna filial em nota_fiscal, para Recife. |
| 3 | 02.10.2026 | Tipo evento_tipo ganha o valor cce. |
