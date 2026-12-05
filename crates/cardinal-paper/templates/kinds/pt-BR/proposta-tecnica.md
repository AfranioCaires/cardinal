---
title: Proposta técnica (RFC)
description: Problema, proposta, fases
aesthetic: especime
category: architecture
kind: Proposta técnica
name: Conciliação de Pix em tempo real
code: RFC-023
version: 0.1
---

::toc

::pagebreak

# Resumo

Trocar o lote noturno de conciliação (ADR-009) por eventos do PSP, para que o pedido pago vire nota em minutos. Comentários até **12 de dezembro de 2026**; decisão no comitê de 15 de dezembro. Se aceita, esta proposta substitui a ADR-009.

# Problema

O Pix recebido só aparece no Faturamento no dia seguinte, quando o arquivo de retorno do banco chega às 06:10. Até lá o pedido fica em Aguardando pagamento e o Comercial libera na mão.

| Indicador | Hoje | Fonte |
|---|---|---|
| Tempo entre pagamento e baixa | 18 h | Conciliador, nov. 2026 |
| Recebimentos em divergência | 3,8% | Conciliador, nov. 2026 |
| Liberações manuais por mês | 640 | Comercial |

# Proposta

Receber o webhook Pix do banco na API de Faturamento, gravar em pix_recebido e casar com a cobrança pelo txid gerado na emissão. O que não casar em 15 minutos vai para a fila de divergência com o motivo. O arquivo do dia seguinte continua chegando e vira conferência, não fonte.

## Como funciona

::diagram

## O que não muda

- O fechamento contábil diário continua lendo a tabela de baixas.
- O portal do cliente não muda.
- Devoluções pelo MED continuam manuais.

# Plano em fases

| Fase | Quando | O que acontece |
|---|---|---|
| 1. Sombra | jan. 2027, 3 semanas | O webhook grava em paralelo; o lote noturno continua valendo. Medir a divergência. |
| 2. Campinas | fev. 2027, 2 semanas | Conciliação por evento na filial Campinas; o lote vira só conferência. |
| 3. Todas | mar. 2027, 2 semanas | Recife entra; o lote é desligado depois de 30 dias sem divergência. |

# Alternativas

| Alternativa | Por que não |
|---|---|
| Rodar o lote a cada hora | O banco cobra por arquivo e a divergência continua igual. |
| Consultar a API do banco a cada minuto | Limite de 600 chamadas por hora; não cabe no fechamento. |

# Perguntas abertas

| Nº | Pergunta | Quem responde |
|---|---|---|
| 1 | O PSP garante entrega ao menos uma vez? Precisamos de idempotência pelo endToEndId? | Thiago Nogueira Bastos |
| 2 | Pix devolvido depois da nota autorizada vira cancelamento ou nota de devolução? | Luíza Fernandes de Carvalho |
| 3 | Quanto tempo o webhook pode ficar fora antes de o lote voltar a valer? | Thiago Nogueira Bastos |
| 4 | A conciliação por evento muda o fechamento contábil diário? | Cláudia Regina Monteiro |
| 5 | Os segredos do webhook ficam no mesmo cofre do certificado A1? | Felipe Sant’Anna |

# Revisores

| Revisor | Área | Status |
|---|---|---|
| Renata Albuquerque | Arquitetura | Aprovado |
| Luíza Fernandes de Carvalho | Fiscal | Pediu mudanças |
| Marcos Vinícius Pereira | Dados | Aprovado |
| Cláudia Regina Monteiro | Financeiro | Aprovado |
| Felipe Sant’Anna | Segurança | Pendente |
