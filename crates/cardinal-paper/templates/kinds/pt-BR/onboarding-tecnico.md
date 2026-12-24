---
title: Onboarding técnico
description: Arquitetura, ambiente, primeira semana
aesthetic: especime
category: operations
kind: Guia de onboarding
name: Onboarding na equipe de Faturamento
code: ONB-FAT-001
version: 0.1
---

::toc

::pagebreak

# Boas-vindas

Este guia é para quem chega à equipe de Plataforma. Ao fim da primeira semana você terá o ambiente rodando, saberá onde mora cada peça e terá feito a primeira mudança em produção, acompanhada.

> [!TIP]
> Se algo aqui não funcionar, o erro é do guia. Corrija no mesmo dia: é uma ótima primeira mudança.

# Contexto

O Faturamento ERP recebe os pedidos fechados no Protheus 12, emite a NF-e na SEFAZ-SP e guarda o protocolo de cada nota. Atende Campinas, Santos e Recife, com pico de **12 mil notas por hora** no fechamento do mês. Nota parada é caminhão parado: por isso a fila tem alarme e plantão.

# Arquitetura em uma página

O Portal Fiscal fala só com a API. A API grava a nota e publica a emissão na fila; o Emissor NF-e consome a fila, assina o XML e chama a SEFAZ. O porquê de cada escolha está no DOC-ARQ-014.

::diagram

# Ambiente local

Peça na sexta anterior o acesso ao GitLab, à VPN e ao cofre de homologação. Sem o certificado de teste, o Emissor não sobe.

```sh
git clone git@gitlab.interno:faturamento/fat-infra.git
cd fat-infra && make bootstrap
docker compose up -d postgres rabbitmq sefaz-simulada
```

```sh
cd ../fat-api && cargo run
cd ../emissor-nfe && cargo run -- --sefaz http://localhost:8089
```

Deu certo quando um pedido de exemplo (`fat-ops pedido criar --exemplo`) aparece no Portal como Autorizada em menos de 10 s.

# Mapa de repositórios e serviços

| Repositório | O que é | Linguagem | Dono |
|---|---|---|---|
| fat-api | Pedidos, notas e publicação na fila | Rust · axum | Renata Albuquerque |
| emissor-nfe | Assinatura e transmissão à SEFAZ | Rust · tokio | Thiago Nogueira Bastos |
| portal-fiscal | Consulta e reemissão | React 18 | Felipe Sant’Anna |
| fat-infra | Compose, Kubernetes e alarmes | YAML | Thiago Nogueira Bastos |
| fat-ops | Linha de comando da operação | Rust | Equipe de Plataforma |

| Ambiente | Endereço | Quem pode publicar |
|---|---|---|
| Local | localhost:5173 | Você |
| Homologação | homolog.faturamento.interno | Qualquer pessoa da equipe |
| Produção | faturamento.interno | Pipeline, com uma aprovação |

# Convenções

- Uma mudança por merge request, pequena, com o porquê na descrição.
- Commits no padrão Conventional Commits: `feat(api): …`, `fix(emissor): …`.
- Teste de contrato entre API e Emissor é obrigatório quando a mensagem muda (ver INC-2026-118).
- Decisão difícil de desfazer vira ADR antes do código.
- Sem deploy na sexta depois das 15:00 nem nos três últimos dias do mês.

# Primeira semana

| Dia | Tarefa | Pronto quando |
|---|---|---|
| 1 | Acessos, ambiente local e almoço com a equipe. | A nota de exemplo é autorizada. |
| 2 | Ler DOC-ARQ-014 e o relatório INC-2026-118. | Você explica a fila em cinco minutos. |
| 3 | Acompanhar o plantão e ensaiar o RB-FAT-006. | A fila de homologação volta a zero. |
| 4 | Pegar uma tarefa marcada como primeira-mudança. | Merge request aberto. |
| 5 | Publicar em produção junto com o seu padrinho. | A mudança está no ar e você anotou o que faltou neste guia. |

# A quem perguntar

| Assunto | Pessoa | Onde |
|---|---|---|
| Arquitetura e decisões | Renata Albuquerque | #fat-arquitetura |
| Fila, deploy e plantão | Thiago Nogueira Bastos | #fat-plataforma |
| Regras fiscais | Luíza Fernandes de Carvalho | #fiscal-duvidas |
| Dados e relatórios | Marcos Vinícius Pereira | #fat-dados |
| Acessos e segredos | Felipe Sant’Anna | Chamado de Segurança |

Travou por mais de meia hora? Pergunte no canal, com o comando que rodou e o erro. Ninguém espera que você descubra sozinho.

---

# Glossário

| Termo | Definição |
|---|---|
| NF-e | Nota fiscal eletrônica, autorizada pela SEFAZ do estado |
| SEFAZ | Secretaria da Fazenda estadual |
| SC5 | Tabela de pedidos de venda do Protheus |
| Idempotência | Repetir o envio não emite uma segunda nota |
| Padrinho | Quem acompanha você no primeiro mês |
