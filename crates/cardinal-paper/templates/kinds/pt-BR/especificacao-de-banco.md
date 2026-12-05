---
title: Especificação de banco de dados
description: Entidades, índices, restrições
aesthetic: especime
category: database
kind: Especificação de banco de dados
name: Especificação do banco de faturamento
code: DOC-BD-007
version: 0.1
---

::toc

::pagebreak

# Visão geral

Entidades, chaves, índices e restrições do banco **faturamento** no PostgreSQL 16, com o modelo lógico do projeto. O banco atende a API de Faturamento, o Emissor NF-e e o Portal Fiscal; o Protheus é lido pela réplica e nunca escrito.

| Item | Quantidade | Observação |
|---|---|---|
| Entidades | 14 | 5 delas cobrem a emissão |
| Relacionamentos | 19 | Todos com chave estrangeira, exceto evento_sefaz |
| Índices | 31 | 6 únicos |
| Restrições | 46 | Além das chaves primárias e estrangeiras |

## Ambientes

| Ambiente | Servidor | Versão | Backup |
|---|---|---|---|
| Produção | pg-fat-01.cps | PostgreSQL 16.4 | Contínuo, RPO de 5 min |
| Homologação | pg-fat-hml.cps | PostgreSQL 16.4 | Diário |
| Desenvolvimento | Contêiner local | PostgreSQL 16 | Nenhum |

# Modelo lógico

Cinco das 14 tabelas cobrem a emissão. **nota_fiscal** é a única com chave natural, a chave de acesso de 44 dígitos que a SEFAZ devolve na autorização.

::diagram

## Entidades

| Tabela | Chave primária | Linhas por mês | Retenção |
|---|---|---|---|
| pedido | id | 48 mil | 5 anos |
| nota_fiscal | id | 52 mil | 5 anos |
| item_nota | id | 610 mil | 5 anos |
| evento_sefaz | id, recebido_em | 71 mil | 5 anos, particionada por mês |
| cliente | id | 300 | Enquanto ativo |

## Relacionamentos

- **pedido 1 — N nota_fiscal**: um pedido pode gerar mais de uma nota quando o estoque sai de duas filiais.
- **nota_fiscal 1 — N item_nota**: os itens nunca mudam depois da autorização.
- **nota_fiscal 1 — N evento_sefaz**: autorização, cancelamento e carta de correção. Sem chave estrangeira, por causa do particionamento (ADR-011).

# Índices

| Tabela | Índice | Colunas | Tipo |
|---|---|---|---|
| nota_fiscal | nf_chave_uq | chave_acesso | UNIQUE |
| nota_fiscal | nf_pedido_ix | pedido_id | B-tree |
| nota_fiscal | nf_status_emitida_ix | status, emitida_em DESC | B-tree |
| item_nota | item_nota_nota_ix | nota_id | B-tree |
| evento_sefaz | evento_nota_tipo_ix | nota_id, tipo | B-tree |
| pedido | pedido_protheus_uq | filial, numero_protheus | UNIQUE |

O índice **nf_status_emitida_ix** atende a lista do Portal Fiscal, que sempre filtra por status e ordena pela hora da autorização.

# Restrições

| Restrição | Tabela | Regra |
|---|---|---|
| nf_serie_ck | nota_fiscal | serie BETWEEN 1 AND 889; as séries 890 a 999 são do Fisco. |
| nf_numero_uq | nota_fiscal | Número único por filial e série. |
| item_valor_ck | item_nota | valor_unit >= 0 e quantidade > 0. |
| evento_imutavel | evento_sefaz | Gatilho que recusa UPDATE e DELETE. |

# Convenções

- Nomes de tabelas e colunas em português, no singular e em snake_case.
- Toda tabela tem id do tipo uuid, criado_por e atualizado_em, este mantido por gatilho.
- Valores monetários em numeric(14,2); nunca em float.
- Datas e horas em timestamptz, gravadas em UTC.
