---
title: Uma página
description: Oito células numa folha
aesthetic: especime
category: decisions
kind: Canvas de proposta
name: Conciliação de Pix em tempo real
code: CNV-2026-031
version: 0.1
numbering: false
---

Uma página para o comitê de 9 de dezembro: trocar o arquivo do dia seguinte pelos webhooks Pix do banco e baixar cada recebimento em minutos.

## 01 Problema

O Pix recebido só aparece no Faturamento no dia seguinte, quando o arquivo de retorno chega às 06:10. Em novembro, **1.912 de 50.317** recebimentos (3,8%) caíram na fila de divergência.

## 02 Proposta

Receber o webhook Pix na API de Faturamento e casar com a cobrança pelo txid. O que não casar em 15 minutos vai para a divergência com o motivo; o arquivo diário vira conferência.

## 03 Métricas

| Métrica | Hoje | Meta |
|---|---|---|
| Pago até baixado | 18 h | 2 min |
| Divergência | 3,8% | < 1% |
| Liberações manuais por mês | 640 | 0 |

## 04 Riscos

- O banco reenvia o webhook até 5 vezes; sem chave pelo endToEndId a baixa duplica.
- Pix pago por terceiro continua indo para a divergência.
- O certificado mTLS do webhook vence em 14.03.2027.

## 05 Fora do escopo

Devolução de Pix pelo MED, outros bancos e mudanças no portal do cliente.

## 06 Custo e prazo

**3 semanas, 2 pessoas.** Sem licença nova. Piloto em Campinas em 13.01.2027.

## 07 Decisão

- Aprovar como está.
- Aprovar só o piloto em Campinas.
- Rever no 1º trimestre de 2027.

## 08 Donos

| Parte | Dono |
|---|---|
| Proposta | Renata Albuquerque |
| API e webhook | Thiago Nogueira Bastos |
| Regra fiscal | Luíza Fernandes de Carvalho |
| Tesouraria | Débora Kamimura Santos |
