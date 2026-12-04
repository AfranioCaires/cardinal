---
title: Documento de arquitetura
description: Contexto, containers, decisões e riscos de um sistema, com os diagramas do projeto.
aesthetic: especime
---

::toc

::pagebreak

# Introdução

Descreva em poucas linhas **o que o sistema faz**, para quem e por que ele existe. Este documento registra as decisões de arquitetura e deve acompanhar o sistema enquanto ele mudar.

## Objetivos

1. O principal objetivo de negócio que a arquitetura precisa atender.
2. Um objetivo de qualidade, como disponibilidade, desempenho ou segurança.
3. Um objetivo de evolução, como facilidade de manutenção.

## Partes interessadas

| Papel | Pessoa ou equipe | Expectativa |
|---|---|---|
| Produto | | O que precisa saber sobre a arquitetura |
| Desenvolvimento | | O que precisa saber sobre a arquitetura |
| Operação | | O que precisa saber sobre a arquitetura |

# Restrições

- Restrições técnicas: linguagens, plataformas e serviços obrigatórios.
- Restrições da organização: prazos, orçamento e processos.
- Convenções: padrões de código, de documentação e de versionamento.

# Contexto

O sistema e as pessoas e sistemas externos com que ele conversa. Insira abaixo o diagrama de contexto do projeto.

::diagram

# Containers

As aplicações, os bancos de dados e as filas que formam o sistema, com a tecnologia de cada um e como se comunicam.

::diagram

| Container | Tecnologia | Responsabilidade |
|---|---|---|
| | | |

# Decisões

Registre cada decisão importante com o contexto, a alternativa escolhida e as consequências.

> *Decisão 1.* Contexto, opção escolhida, alternativas descartadas e consequências.

# Riscos e dívidas técnicas

- Um risco conhecido, a probabilidade, o impacto e a mitigação prevista.
- Uma dívida técnica e quando ela deve ser paga.

---

# Glossário

| Termo | Definição |
|---|---|
| | |
