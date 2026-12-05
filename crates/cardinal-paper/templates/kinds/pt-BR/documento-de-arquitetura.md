---
title: Documento de arquitetura
description: Contexto, containers, dados, decisões
aesthetic: especime
category: architecture
name: Arquitetura do Faturamento ERP
code: DOC-ARQ-014
version: 0.1
---

::toc

::pagebreak

# Introdução

O Faturamento ERP recebe os pedidos fechados no Protheus 12, emite a NF-e na SEFAZ-SP e guarda o protocolo de cada nota. Atende as três filiais (Campinas, Santos e Recife) e substitui a emissão feita hoje dentro do Protheus, que trava nos fechamentos de mês.

## Objetivos

1. Emitir **12 mil notas por hora** no fechamento sem segurar o pedido no Protheus.
2. Nunca emitir a mesma nota duas vezes, mesmo quando a SEFAZ devolve tempo esgotado.
3. Trocar o emissor ou a fila sem mexer na API nem no banco.

## Partes interessadas

| Papel | Pessoa ou equipe | Expectativa |
|---|---|---|
| Produto | Renata Albuquerque | Fechamento sem fila parada no Protheus |
| Desenvolvimento | Equipe de Plataforma | Contratos estáveis entre API, fila e emissor |
| Operação | Thiago Nogueira Bastos | Reenvio seguro e alarme antes do cliente ligar |
| Fiscal | Cláudia Regina Monteiro | Protocolo e XML guardados por 5 anos |

# Restrições

- O certificado A1 de cada filial fica no datacenter de Campinas e não sai de lá.
- A SEFAZ-SP passa de 40 s de resposta nos fechamentos; nenhuma chamada do portal pode esperar por ela.
- Rust para os serviços novos; PostgreSQL 16 e RabbitMQ 3.13, que a operação já mantém.

# Contexto

O Analista fiscal usa o Portal Fiscal; o Protheus 12 entrega os pedidos SC5 a cada 5 minutos; a SEFAZ-SP autoriza as notas.

::diagram

# Containers

O Portal Fiscal fala só com a API. A API grava a nota e publica a emissão na fila; o Emissor NF-e consome a fila, assina o XML e chama a SEFAZ.

::diagram

| Container | Tecnologia | Responsabilidade |
|---|---|---|
| Portal Fiscal | SPA · React 18 | Consulta e reemissão |
| API de Faturamento | Rust · axum | Pedidos, notas e publicação na fila |
| Fila de emissão | RabbitMQ 3.13 | Emissões pendentes e mensagens mortas |
| Emissor NF-e | Rust · tokio | Assinatura e transmissão à SEFAZ |
| Banco faturamento | PostgreSQL 16 | Pedidos, notas, eventos e protocolos |

# Decisões

> *ADR-007 · Fila de emissão idempotente.* Cada emissão leva uma chave gravada antes da chamada à SEFAZ; um reenvio com a mesma chave consulta o protocolo em vez de emitir de novo. Aceita em 18.11.2026.

> *ADR-011 · Particionar eventos da SEFAZ por mês.* A tabela evento_sefaz passa a ter uma partição por mês, criada 3 meses antes. Proposta em 02.12.2026.

# Riscos e dívidas técnicas

- A filial Recife dobra o volume em fevereiro de 2027; o ensaio de 27 de novembro chegou a 12.400 notas por hora com p95 de 6,2 s.
- O Protheus ainda entrega os pedidos por arquivo a cada 5 minutos; a troca por evento fica para o segundo trimestre.

---

# Glossário

| Termo | Definição |
|---|---|
| NF-e | Nota fiscal eletrônica, autorizada pela SEFAZ do estado |
| SC5 | Tabela de pedidos de venda do Protheus |
| Protocolo | Número que a SEFAZ devolve ao autorizar a nota |
