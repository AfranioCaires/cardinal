---
title: Checklist
description: Campos, itens com evidência e assinaturas
aesthetic: especime
category: operations
kind: Checklist
name: Checklist de go-live do Faturamento
code: CHK-FAT-GL
version: 0.1
---

| Campo | Valor |
|---|---|
| Filial | Campinas (CPS1) |
| Janela | 13.01.2027, das 22:00 às 02:00 |
| Versão | 4.19.0 |
| Coordenador | Thiago Nogueira Bastos |
| Plantão fiscal | Luíza Fernandes de Carvalho |
| Mudança | GMUD-2027-0042 |

# Antes da janela

| Nº | Item | Quem | Quando | Evidência |
|---|---|---|---|---|
| 1.1 | Ensaio completo em homologação com a base de 30.12.2026. | MVP | 08.01 16:20 | 3 h 12 min |
| 1.2 | Certificado A1 de CPS1 instalado no Emissor e válido. | TNB | 09.01 10:05 | Vence em 22.09.2027 |
| 1.3 | Comunicado aos vendedores internos e à expedição. | DKS | 09.01 11:40 | E-mail de 09.01 |
| 1.4 | Protheus em modo só leitura a partir das 21:30. | | | |
| 1.5 | Backup completo do banco e teste de restauração. | | | |

# Abertura da janela

| Nº | Item | Quem | Quando | Evidência |
|---|---|---|---|---|
| 2.1 | Fila nfe.emitir vazia e Emissor antigo parado. | | | |
| 2.2 | Migração aplicada; contagem de notas igual nas duas bases. | | | |
| 2.3 | Certificado lido do cofre pelo Emissor novo. | | | |
| 2.4 | Primeira nota de teste autorizada e cancelada. | | | |

# Validação

| Nº | Medir | Valor lido | Esperado |
|---|---|---|---|
| 3.1 | Notas autorizadas na primeira hora. | | ≥ 300 |
| 3.2 | p95 do pedido fechado até a nota autorizada. | | ≤ 10 s |
| 3.3 | Mensagens em nfe.emitir.dlq. | | 0 |
| 3.4 | Rejeições por duplicidade na SEFAZ-SP. | | 0 |

# Critérios de volta

Se **qualquer** item abaixo acontecer até 01:30, o coordenador executa o rollback e o Protheus volta a emitir.

- Mais de 20 notas em Em emissão por mais de 5 minutos.
- Qualquer rejeição por duplicidade ou número repetido.
- Portal Fiscal fora do ar por mais de 10 minutos.
- Protheus recebeu pedido novo depois das 21:30.

# Assinaturas

| Nome | Papel | Data e hora | Ir ou não ir |
|---|---|---|---|
| Thiago Nogueira Bastos | Coordenador do go-live | | |
| Luíza Fernandes de Carvalho | Fiscal e Tributário | | |
| Renata Albuquerque | Arquitetura de Soluções | | |
| Cláudia Regina Monteiro | Gerente financeira, CPS1 | | |

Ir exige as quatro assinaturas. Um não ir basta para voltar.
