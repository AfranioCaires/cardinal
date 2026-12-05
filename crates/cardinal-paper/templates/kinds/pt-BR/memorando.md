---
title: Memorando narrativo
description: Resumo primeiro, prosa sem tópicos, notas no fim
aesthetic: especime
category: architecture
kind: Memorando
name: Por que reescrever o emissor de NF-e
code: MEMO-2026-017
version: 0.1
numbering: false
---

| De | Para | Leitura |
|---|---|---|
| Thiago Nogueira Bastos, Plataforma | Comitê de arquitetura e diretoria financeira | 20 minutos, antes da reunião |

**O emissor de NF-e que usamos desde 2014 é um programa que só um fornecedor sabe alterar, roda numa única máquina em Campinas e rejeitou 11,4% das notas de novembro na primeira tentativa (1). Propomos reescrevê-lo como serviço do Faturamento ERP em quatro meses, por cerca de R$ 310 mil (2), e desligar o antigo em 30 de junho de 2027.** O resto deste memorando explica por que remendar custa mais, o que muda para quem emite nota e o que pode dar errado.

# O que temos hoje

O emissor recebe do Protheus um arquivo texto por nota, monta o XML, assina com o certificado A1 instalado na própria máquina e envia à SEFAZ-SP. Quando a SEFAZ demora, o programa espera; quando ela devolve tempo esgotado, ele tenta de novo sem saber se a primeira tentativa foi autorizada. É assim que nascem as rejeições por duplicidade que o Fiscal corrige à mão toda segunda-feira.

Nenhuma dessas falhas é exótica. O que as torna caras é que cada correção passa pelo fornecedor, que cobra por hora e atende em até dez dias úteis (3). O custo que não aparece na fatura é o do Fiscal: em novembro, 214 cargas saíram de Campinas depois do horário combinado por causa de uma nota parada (4).

# Por que agora

Três prazos se encontram no primeiro semestre de 2027: a filial Recife começa a faturar em fevereiro, a nota técnica do IBS e da CBS vale a partir de abril e o contrato com o fornecedor vence em junho (5). Qualquer um deles, sozinho, já pediria uma mudança no emissor; os três juntos fazem do remendo a opção mais cara.

::diagram

# O que muda para quem emite

Para o faturista, quase nada na tela. A diferença aparece quando algo dá errado: a nota rejeitada deixa de sumir num log que só o fornecedor lê e passa a ficar em Rejeitada no Portal Fiscal, com o código e o texto da SEFAZ.

Para o Fiscal, muda a segunda-feira. As duplicidades deixam de existir, porque cada emissão leva uma chave que o serviço consulta antes de reenviar. As cerca de seis horas por semana gastas em corrigir notas à mão passam para a conferência do SPED (6).

# O que pode dar errado

O risco maior não é técnico. Durante quatro meses o emissor antigo e o novo convivem, e o Fiscal precisa saber, nota a nota, qual dos dois a emitiu. Propomos que Recife já comece no serviço novo e que Campinas migre por série, começando pela série 2, que só emite transferências entre filiais.

---

# Notas

1. Rejeições na primeira tentativa, novembro de 2026: 5.931 de 52.024.
2. Orçamento detalhado no anexo B; 62% é gente da casa.
3. Chamados com o fornecedor em 2026: 23 abertos, 14 fechados, mediana de 8 dias úteis.
4. Cargas atrasadas por nota parada, novembro de 2026: 214 de 3.106.
5. Contrato de suporte nº 2019/044, renovado por 12 meses em 30.06.2026.
6. Estimativa de Luíza Fernandes de Carvalho, outubro e novembro de 2026.
