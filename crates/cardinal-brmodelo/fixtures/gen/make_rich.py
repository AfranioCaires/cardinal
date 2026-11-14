import itertools
ids = itertools.count(1)
out = []
F = '<Fonte Estilo="1" Nome="Arial" Tamanho="12"/>'

def shape(tag, x, y, w, h, text, extra=""):
    i = next(ids)
    out.append(f'<{tag} ID="{i}"><Bounds Height="{h}" Left="{x}" Top="{y}" Width="{w}"/><Texto>{text}</Texto><Observacao/><Dicionario/>{F}<Ancorado Valor="false"/>{extra}</{tag}>')
    return i, (x, y, w, h)

def entity(x, y, text, assoc=False):
    return shape("Entidade", x, y, 120, 50, text, '<AtributosOcultos Valor=""/>')

def relationship(x, y, text):
    return shape("Relacionamento", x, y, 100, 50, text)

def attr(x, y, text, ident=False, multi=False, opt=False, cmax="n", data_type=""):
    return shape("Atributo", x, y, 70, 14, text,
        f'<DirecaoFromInspector Valor="0"/><Autosize Valor="true"/><Identificador Valor="{str(ident).lower()}"/>'
        f'<Opcional Valor="{str(opt).lower()}"/><Multivalorado Valor="{str(multi).lower()}"/>'
        f'<CardMinFromString Valor="1"/><CardMaxFromString Valor="{cmax}"/><TipoAtributo Valor="{data_type}"/>')

def center(b):
    x, y, w, h = b
    return (x + w // 2, y + h // 2)

def link(a, b, card=None, pa=None, pb=None):
    (ia, ba), (ib, bb) = a, b
    p1 = pa or center(ba)
    p2 = pb or center(bb)
    i = next(ids)
    c = ""
    if card is not None:
        ci = next(ids)
        c = (f'<Cardinalidade ID="{ci}"><Bounds Height="15" Left="{p2[0]}" Top="{p2[1]-18}" Width="35"/><Texto>Cardinalidade_{ci}</Texto>'
             f'<Observacao/><Dicionario/>{F}<Ancorado Valor="false"/><TamanhoAutmatico Valor="true"/><Card Valor="{card}"/>'
             f'<MovimentacaoManual Valor="false"/><Papel Valor=""/></Cardinalidade>')
    out.append(f'<Ligacao ID="{i}"><Tag LinhaMestre="-1"/><Dashed Valor="false"/><Ancorado Valor="false"/><TemSetaPontaA Valor="false"/>'
               f'<TemSetaPontaB Valor="false"/><SetaAberta Valor="true"/><SetaLargura Valor="10"/><Inteligente Valor="false"/><Largura Valor="1"/>'
               f'<Ligacoes PontaA="{ia}" PontaB="{ib}"/><Pontos><Ponto Left="{p1[0]-3}" Top="{p1[1]-3}"/><Ponto Left="{p2[0]-3}" Top="{p2[1]-3}"/></Pontos>{c}</Ligacao>')
    return i

C11, C01, C1N, C0N = 0, 1, 2, 3
customer = entity(100, 300, "Cliente")
order = entity(500, 300, "Pedido")
product = entity(900, 300, "Produto")
link(attr(100, 250, "Código", ident=True, data_type="INT"), customer)
link(attr(180, 250, "Nome", data_type="VARCHAR(80)"), customer)
link(attr(100, 380, "Telefone", multi=True, cmax="n"), customer)
end = attr(200, 380, "Endereço")
link(end, customer)
link(attr(220, 420, "Rua"), end)
link(attr(300, 420, "Cidade"), end)
link(attr(500, 250, "Número", ident=True, data_type="INT"), order)
link(attr(580, 250, "Data", data_type="DATE"), order)
link(attr(900, 250, "Código", ident=True, data_type="INT"), product)
link(attr(980, 250, "Descrição"), product)

places = relationship(300, 300, "Faz")
link(places, customer, C11)
link(places, order, C0N)

contains = relationship(700, 300, "Contém")
link(contains, order, C0N)
link(contains, product, C0N)
link(attr(700, 380, "Quantidade", data_type="INT"), contains)

spec_id = next(ids)
ex, ey, ew, eh = 130, 470, 60, 40
apex = (ex + ew // 2, ey)
out.append(f'<Especializacao ID="{spec_id}"><Bounds Height="{eh}" Left="{ex}" Top="{ey}" Width="{ew}"/><Texto>e</Texto><Observacao/><Dicionario/>{F}<Ancorado Valor="false"/>'
           f'<Direcao Valor="0"/><Parcial Valor="false"/></Especializacao>')
spec = (spec_id, (ex, ey, ew, eh))
natural = entity(40, 600, "Pessoa Física")
legal = entity(220, 600, "Pessoa Jurídica")
link(customer, spec, pa=(160, 350), pb=apex)
link(spec, natural, pa=(ex, ey + eh), pb=(100, 600))
link(spec, legal, pa=(ex + ew, ey + eh), pb=(280, 600))
link(attr(40, 670, "CPF", data_type="CHAR(11)"), natural)
link(attr(220, 670, "CNPJ", data_type="CHAR(14)"), legal)

employee = entity(600, 600, "Funcionário")
link(attr(600, 560, "Matrícula", ident=True, data_type="INT"), employee)
manages = relationship(800, 600, "Gerencia")
link(manages, employee, C01, pb=(720, 615))
link(manages, employee, C0N, pb=(720, 635))

body = "".join(out)
xml = ('<?xml version="1.0" encoding="UTF-8" standalone="no"?>'
       f'<DIAGRAMA ID="0" TIPO="tpConceitual" UniversalUnicID="00-00">{body}</DIAGRAMA>')
open("rich.xml", "w", encoding="utf-8").write(xml)
print(len(out), "elements")
