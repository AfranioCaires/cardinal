# brModelo 3.x – Legacy inventory (Java/Swing → Rust/GPUI port)

Scope: everything under `src/` (about 55k lines of Java 8). The Java sources were only read, never modified. References use `path:line` relative to `src/` (e.g. `controlador/Diagrama.java:501`). Line numbers come from the current `master` (3.31) and may be approximate (±a few lines) in long methods.

Sections: 1 diagram types/elements/connections · 2 user-facing features · 3 persistence (.brM3, XML, Template.brMt, Ajuda.brMh) · 4 known bugs and hacks.

## 1. Diagram types, elements and connections

### 1.1 Diagram types and commands

`controlador.Diagrama.TipoDeDiagrama { tpConceitual, tpLogico, tpFluxo, tpAtividade, tpEap, tpLivre }` (controlador/Diagrama.java:501-503). Each type is a `Diagrama` subclass with a `classesDoDiagrama` array (the whitelist for XML loading) and a `meusComandos` list (the palette).

**Every diagram** (base constructor Diagrama.java:301-304, `Diagrama.RealiseComando` :1507-1564):

| Command | Creates |
|---|---|
| `cmdDesenhador` | `Desenhador` 250×150 (:1515) |
| `cmdLegenda` | `Legenda` 150×45 (:1521) |
| `cmdTexto` | `Texto` 150×36; if clicked on a `SuperLinha`, a 100×18 left-aligned blank label bound to the line via `line.setTag(t)` (:1527-1541) |
| `cmdApagar` | eraser: deletes the clicked element (:1542) |

Dispatch: `Diagrama.mousePressed` → `RealiseComando(point)` while a command is active (:661-672); `ExternalRealiseComando(cmd, pt)` runs one programmatically (:1497); subclasses switch on `getComando()` and fall back to `super`. Two-click tools keep state in `cliq1/cliq2` (`clickForma{forma, ponto}`, :1471). Ctrl keeps the tool active.

| Type | Class / classesDoDiagrama | Commands |
|---|---|---|
| Conceitual | `DiagramaConceitual` (diagramas/conceitual/DiagramaConceitual.java:48-66): `Entidade, Atributo, Cardinalidade, EntidadeAssociativa, Especializacao, Ligacao, Relacionamento, Texto, Uniao, Desenhador, Legenda` | `cmdEntidade, cmdRelacionamento, cmdAutoRelacionamento, cmdEspecializacao, cmdEspecializacao_Exclusiva, cmdEspecializacao_Dupla, cmdUniao, cmdUniao_Entidades, cmdEntidadeAssociativa, cmdAtributo, cmdAtributo_Multivalorado, cmdLinha` |
| Lógico | `DiagramaLogico` (diagramas/logico/DiagramaLogico.java:44-60): `Campo, Tabela, LogicoLinha, Texto, Desenhador, Legenda` | `cmdTabela, cmdCampo, cmdCampo_Key, cmdCampo_Fkey, cmdCampo_KeyFkey, cmdLogicoLinha` |
| Fluxo | `DiagramaFluxo` (diagramas/fluxo/DiagramaFluxo.java:36-52): `FluxIniFim, FluxProcesso, FluxConector, FluxDecisao, FluxDocumento, FluxVDocumentos, FluxNota, FluxLigacao, FluxSeta, FluxTexto, Texto, Desenhador, Legenda` | `cmdFluxIniFim, cmdFluxProcesso, cmdFluxConector, cmdFluxDecisao, cmdFluxDocumento, cmdFluxVDocumentos, cmdFluxNota, cmdFluxLigacao, cmdFluxSeta` |
| Atividade | `DiagramaAtividade` (diagramas/atividade/DiagramaAtividade.java:32-47): `InicioAtividade, EstadoAtividade, DecisaoAtividade, SetaAtividade, LigacaoAtividade, ForkJoinAtividade, RaiaAtividade, FimAtividade, TextoAtividade, Texto, Desenhador, Legenda` | `cmdInicioAtividade, cmdEstadoAtividade, cmdDecisaoAtividade, cmdFimAtividade, cmdSetaAtividade, cmdLigacaoAtividade, cmdForkJoinAtividade, cmdRaiaAtividade` |
| EAP | `DiagramaEap` (diagramas/eap/DiagramaEap.java:37-45): `EapProcesso, EapBarraLigacao, EapLigacao, Texto, Desenhador, Legenda` | `cmdEapProcesso, cmdEapLigacao, cmdEapBarraLigacao` |
| Livre | `DiagramaLivre` (diagramas/livre/DiagramaLivre.java:36-61): `LivreRetangulo, LivreRetanguloArr, LivreComentario, LivreDocumento, LivreVariosDocumentos, LivreNota, LivreTriangulo, LivreCirculo, LivreLosango, LivreSuperTexto, LivreLigacao, LivreLigacaoSimples, LivreJuncao, LivreTextoApenso, TextoAtividade, LivreDrawer, Texto, Desenhador, Legenda` | `cmdLivreRetangulo, …RetanguloArr, …Comentario, …Triangulo, …Ligacao, …LigacaoSimples, …Juncao, …Documento, …VariosDocumentos, …Nota, …SuperTexto, …Losango, …Circulo, …Drawer` |

`cmdFluxTexto` and `cmdTextoAtividade` exist in `Controler.Comandos` (controlador/Controler.java:107-122) but are not in any palette: those labels are only auto-created by arrows. `TextoAtividade` in Livre's list appears to be compatibility-only.

**Conceitual command details** (DiagramaConceitual.java):

| Command | Behaviour |
|---|---|
| `cmdEntidade` (:146) | `Entidade` "Entidade" 120×58 |
| `cmdRelacionamento` (:248) | `Relacionamento` 150×50 |
| `cmdAutoRelacionamento` (:254-320) | needs a click on a `PreEntidade` (else = cmdRelacionamento): `Relacionamento` "AutoRelacionamento" 50 px off the entity side nearest the click (`retorneProximidade` 0 left / 1 top / 2 right / 3 bottom) + **two `Ligacao`s** to that side; first line's card = C01 (:315) |
| `cmdLinha` (:155-244) | two clicks → `Ligacao`; non-smart if an end is a `PreEspecializacao`. If **both ends are entities** (an EA counts only when its outer part, not its inner relationship, was hit): same entity → re-dispatched as `cmdAutoRelacionamento`; different → a `Relacionamento` at the midpoint + two `Ligacao`s |
| `cmdUniao` (:324) / `cmdEspecializacao` (:398) | `Uniao` / `Especializacao` 40×32 |
| `cmdUniao_Entidades` (:332-397) | two clicks on two different `Entidade`s (EA excluded): `Uniao` below them, a new `Entidade` below it, 3 non-smart lines (union→new entity, union→obj1, union→obj2); otherwise plain union |
| `cmdEspecializacao_Exclusiva` (:404-478) | click on an `Entidade`: `Especializacao` below it, line esp→parent, **1** new child entity + line; `cmdEspecializacao_Dupla` = same with **2** children |
| `cmdAtributo` (:482-546) | `Atributo` 72×14 + `Ligacao`; on a shape (EA resolved to its inner relationship via `ProcessaComposicao`) placed on the nearest side (side 0 → direction Right), offset 10 on top/bottom; on empty space a dangling attribute with line |
| `cmdAtributo_Multivalorado` (:547-557) | creates the attribute + **two sub-attributes** above/below it — i.e. a *composite* attribute; it does **not** set `multivalorado=true` |
| `cmdEntidadeAssociativa` (:564) | `EntidadeAssociativa` 158×58 with an inner `Relacionamento` "Relacao" (`ReenquadreInterno`) |

`Relacione(A,B)` (:587-624) — used by the Entidade inspector menu "Relacionar" — runs `cmdLinha` between the facing sides.

**Lógico** (DiagramaLogico.java): `cmdTabela` → `Tabela` 150×100 (:94). `cmdLogicoLinha` (:103-172): two clicks → `LogicoLinha` with automatic FK creation (detailed in 2.4). `cmdCampo*` (:174-194): click a `Tabela` (empty space creates a table first) → adds `Campo` "Campo" with key/fkey per variant. `cmdApagar` override (:196-221) on a table deletes the field/constraint under the cursor, the table only if none is hit.

**Fluxo**: `FluxIniFim` 80×30, `FluxProcesso`/`FluxDocumento`/`FluxVDocumentos` 120×58, `FluxNota` 120×80, `FluxDecisao` 100×40, `FluxConector` 30×30. `cmdFluxLigacao`/`cmdFluxSeta` (:76-114) two clicks; `prepareLinha` (:167-190): the second `FluxSeta` leaving a `FluxDecisao` gets the opposite Sim/Não (`positivo`), label 40×20.

**Atividade**: Início/Fim 20×20, `EstadoAtividade` 120×58, `ForkJoinAtividade` 60×10, `RaiaAtividade` (swimlane) 600×580, `DecisaoAtividade` 100×40; `cmdSetaAtividade`/`cmdLigacaoAtividade` two clicks (:102-132). After **any** create, each lane with `autoCapture` runs `TestAndCapture(newElem)` (:147-154).

**EAP**: `EapProcesso` 120×58, `EapBarraLigacao` 120×10; `cmdEapLigacao` (:76-135) between two different processes auto-inserts an `EapBarraLigacao` at the midpoint with two `EapLigacao`s. CLI command (tag 95) — see 2.9.

**Livre** (:78-211): rectangles/comment/doc/multi-doc 120×58, Nota 120×80, Círculo 60×60, Junção and Triângulo 30×30, Losango 100×40, SuperTexto 120×20, Drawer 250×150. `cmdLivreLigacao`/`…Simples` (:160-204): non-smart if an end is a triangle; a click **on an existing Livre line** splits it (`Emende`, :225-256) by inserting a `LivreJuncao` 30×30. Texto/Desenhador get `setSimplesDezenho(false)` (connectable) on create and on load (:207-211, 262-270).

### 1.2 Element inspector properties

Mechanism (details in 2.2): `FormaElementar.GenerateFullProperty()` = `GenerateProperty()` + `CompleteGenerateProperty(list)` (desenho/FormaElementar.java:434-450); factories in controlador/inspector/InspectorProperty.java:256-391; label `Inspector.obj.<key>`, tooltip `Inspector.dica.<key>`; values applied by reflection on the setter name. Lists (controlador/Configuer.java:130-190): direction [Vertical, Horizontal] for Texto/EapBarraLigacao, [Esquerda, Direita] for Atributo, [Para cima, Direita, Para baixo, Esquerda] for Especialização/União; tipo de texto [Em branco, Nota, Colorido, Colorido arredondado] (= `PreTexto.TipoTexto`); alinhamento [Centro, Esquerda, Direita]; legenda [Cores, Linhas, Objetos].

Shared bases (key "Label" → setter):

* **FormaElementar** (FormaElementar.java:405-422): `id` (read-only, if `cfg.mostrarids`); separator `dimensoes` "Dimensões, cor e etc."; `left` "Esquerda", `top` "Acima", `width` "Largura", `height` "Altura" (int).
* **Forma** (desenho/formas/Forma.java:820-865): + `ancorado` "Ancorar"; `cmdFonte` "Editar fonte" (if `editFonte`); `forecolor` "Cor"; separator `mer` "Diagrama"; `nome` "Nome" → `setTexto`; `observacao` (long); `textoadicional` "Texto adicional" (long; shown as "Dicionário" when `nodic=false` — Atributo, Cardinalidade, Entidade, EA, Especializacao, Relacionamento, Uniao). Complete: section `ligacoes` "Ligações" with a select-link per linked shape; "Organizar ligações" (tag 70) if `showOrgDiag` (PreEntidade, Tabela, PreIniFimAtiv, FluxIniFim). `editFonte=false` for DecisaoAtividade, ForkJoinAtividade, PreIniFimAtiv, EapBarraLigacao, FluxConector, LivreJuncao, LivreTriangulo.
* **FormaNaoRetangularDisformeBase** (:111-117; all `Flux*` and `LivreBase`): `nome` becomes long text "Nome/Texto" unless `mudarParaTextoLongo=false` (FluxConector, FluxDecisao, FluxIniFim).
* **baseDrawerFromForma** (desenho/preDiagrama/baseDrawerFromForma.java:259-280): if `alteraForma` (baseDrawer only) "Cantos arredondados" (`setRoundrect`), "Delimitar título" (`setDelimite`); gradient section: `corborda`, `gradiente.is`, start/end colours, "Opaco em %" (`SetAlfa`), direction [Vertical, Horizontal].
* **SuperLinha** (desenho/linhas/SuperLinha.java:1152-1171): dimensions + `ancorado`; `linha.dashed` "Serrilhada"; if `showConfigSeta` (all but `EapLigacao`): `seta.pontadireita` "Seta a ponta A", `seta.pontaesquerda` "Seta ponta B", `seta.setaaberta` "Forma de flecha", `seta.largura`.
* **PreLigacao** (PreLigacao.java:143-171): + command "Centralizar" (tag 140916) + links to card and end shapes.
* **PreLigacaoSeta** (PreLigacaoSeta.java:64-89; FluxLigacao, LigacaoAtividade, EapLigacao, LivreLigacaoSimples): `linha.auto` "Inteligente" (orthogonal routing), `forecolor`, arrow section, links to ends. **…ComApenso** (FluxSeta, SetaAtividade, LivreLigacao) adds a link to its label (:114-129).
* **PreCardinalidade** (:309-318): `cardinalidade.papel` "Papel" + link to its line.
* **LivreBase** (diagramas/livre/LivreBase.java:347-375, except LivreJuncao): dashed, alpha, gradient on/off (off enables `setBackColor`), start/end colours, direction.
* **FormaArea** (desenho/formas/FormaArea.java:473-527; RaiaAtividade): dashed, alpha, gradient colours/direction; "Comportamento": "Movimentar artefatos" (`setMoverSubs`), "Captura artefatos" (`setAutoCapture`), commands "Fixar artefatos" (tag 99) / "Liberar artefatos" (tag -99), captured count + links; "Área default" (`setAreaDefault`), add lane; per lane i: text (`SetDimensaoTexto`), width (`SetDimensaoLargura`), delete.

Concrete classes:

| Class | Adds |
|---|---|
| **Entidade** (PreEntidade.java:76-183) | "Atributos básicos" (long, `setAtributosOcultos` — hidden attributes, one per line "name [type]", only used by the converter, not drawn); menu "Relacionar" (all entities, `Relacione(int)`); "Organizar atributos" (tag 123); "Editar atributos" (tag 250317 → `EditorDeAtributos`) |
| **EntidadeAssociativa** (EntidadeAssociativa.java:47-147) | Entidade + "Conv. relacionamento" (tag 90816 → `ConverteRel`, refused while linked); section "Relacionamento" editing the inner relationship (`<Inner>.setTexto`, …); organize inner attributes (tag 124) |
| **Relacionamento** (Relacionamento.java:46-84) | read-only "auto relacionamento"; "Conv. entidade ass." (tag 90816 → `ConverteEntAss`, disabled for self-rels); organize attributes |
| **Atributo** (Atributo.java:235-253) | direction [Esquerda, Direita]; `autosize`; section `esquema`: `identificador`, `opcional`, `composto` (read-only, = has sub-attributes), `multivalorado` (enables min/max, disables opcional), "cardinalidade mínima/máxima" (text, "n" = -1), "Domínio/Tipo do valor" (`setTipoAtributo`); drawn text gets " (min, max)" when multivalued (:396) |
| **Cardinalidade** (Cardinalidade.java:36-54) | `tamanhoautmatico`, `movimentacaomanual`; menu `card` [(1,1), (0,1), (1,n), (0,n)]; papel |
| **Ligacao** (Ligacao.java:86-104) | read-only dimensions, `forecolor`, "Inteligente"; if Entidade–Relacionamento: `papel` (forwarded to the card) and "Entidade fraca" (`setDuplaLinha` — double line, visual only); arrow section also shown |
| **Especializacao** (Especializacao.java:42-105) | direction (4); "Mal formatada" if malformed, else `parcial`/`total` and read-only `exclusiva`/`naoexclusiva` (exclusiva = parent has exactly one specialization); "Esp. a partir de" link to parent (`ocupados[0]`) |
| **Uniao** (Uniao.java:54-69) | direction; "Entidade união" link |
| **Texto** (Texto.java:36-107, 235-271) | long text; `titulo`, `painttitulo`; alignment, "Centrar (vertical)", alpha; `tipo` [4], `bkcolor`, `forecolor`; `sombra` + colour; `autosize`; gradient (+ detail colour); "Em relação às linhas": `movimentacaomanual`, menu `linhamestre` ("A <--> B" for every line). Type 0 enables autosize; 1-3 gradient/alpha/background; 2-3 detail and shadow |
| **Tabela** (Tabela.java:212-275) | no sub-selection: `autosize` "Altura automática", `showinplain` "Forma simples", `showddl` "Mostrar DDL", `constraints.mostrar` "Mostrar IR", `ir.plain` "IR simplificada", command "DDL", gradient items. A selected Campo/Constraint replaces the list with its own properties. Quick-select field/constraint entries; editors PK/UNIQUE/FK, fields, types |
| **Campo** (Campo.java:380-418) | `nome`, `tipo`, `complemento`, `dicionario`, `observacao`, `key`, `unique`, `fkey`, origin table/field (FK), delete, up/down |
| **Constraint** (Constraint.java:720-767) | type (read-only), `nomeada` + `nome`, `dicionario`, `observacao`, validation (read-only); FK: origin/destination table, IR origin, fields, `ddlonupdate`, `ddlondelete`; editor, delete, up/down |
| **LogicoLinha** (LogicoLinha.java:107-114, 280-311) | like Ligacao + "Seta automática" (off enables manual arrows A/B); links to CardA/CardB and ends |
| **LogicoCardinalidade** (LogicoCardinalidade.java:33-51) | as Cardinalidade |
| Plain shapes | `FluxIniFim, FluxProcesso, FluxDocumento, FluxVDocumentos, FluxNota, FluxDecisao, FluxConector, InicioAtividade, FimAtividade, EstadoAtividade, DecisaoAtividade, ForkJoinAtividade` — base items only |
| **FluxTexto** (FluxTexto.java:39-66) | text read-only; "Condição" [Sim, Não] (`setPositivoByInt`); alignment; colour; manual movement |
| **TextoAtividade** (:33-56) / **LivreTextoApenso** (:33-107) | text, alignment, colour, autosize, manual movement (Livre version also has Texto's styling set, minus master line) |
| **EapProcesso** (EapProcesso.java:37-56) | long "Nome/Texto" + gradient items (starts roundrect 0, gradient on) |
| **EapBarraLigacao** (EapBarraLigacao.java:143-160) | direction [Vertical, Horizontal], position [Centro, Esquerda, Direita], `distancia`, "Organizar" (`OrganizeEap`), "Organizar tudo" (`FullOrganizeEap`) |
| **LivreTriangulo** (:113-138) | direction (4), dashed, alpha, gradient |
| **LivreDrawer / baseDrawer** (baseDrawer.java:316-342) | ruler: `unidademedida`, `widthunidmedida`, `heightunidmedida`, `proporcaoqtdpixel`, `proporcaomedida`, `margem`, `metricaleft/top/down/rigth`, `corregua`, `mostrartextoregua`; drawer editor (`DrawerEditor`); `pintarborda`, `corborda`; base gradient |
| **Desenhador** (Desenhador.java:354-395) | text; `tipo` [Linha, Imagem, Desenho livre] (confirm on change); line: angle, colour, width, desvio X/Y, arrow at each end; image: load image, alpha, file name, size, "resize to image"; free drawing: drawer editor |
| **Legenda** (Legenda.java:331-380) | border colour; `tipo` [Cores, Linhas, Objetos]; legend editor; add item; "Capturar cores" (tag 124); per item: text, colour, (Objetos) menu of diagram class names, delete |
| **InfoDiagrama** (controlador/apoios/InfoDiagrama.java:62-102) | diagram inspector (see 2.2); `EndProperty` hooks add per-type commands (Conceitual: "Converter" tag 85, "Editar atributos"; Lógico: "Separador SQL", "Prefixo", "Organizar", "Editar campos", "Editar tipos", "Converter p/ físico"; EAP: "CLI" tag 95) |

### 1.3 Connection model

* A `Linha` (desenho/linhas/Linha.java) holds `Pontos : ArrayList<PontoDeLinha>`; ponta A = `Pontos[0]`, ponta B = last (:592-604); `getOutraPonta` (:614-628). Intermediate points are bends; double-click on a segment adds a bend, on a bend removes it (SuperLinha.java:78-115). `IsTopOrBotton` marks the end points.
* **Attachment** is `PontoDeLinha.em : Forma` (PontoDeLinha.java:63-90). `setEm(dest)` detaches from the old shape (`menosLigacao`), asks `dest.CanLiga(this)` and on failure leaves the end **free, silently**; on success registers mutual listeners (`PerformLigacao`, `maisLigacao`). `SetEm` skips the check (used by XML load). A shape finds its lines through its listeners (`getListaDePontosLigados`, Forma.java:623). `lado` (0 left, 1 top, 2 right, 3 bottom; `Forma.retorneProximidade` :590) + `Forma.PosicionePonto(pt)` snap the end to a side.
* Creation: `SuperLinha.Inicie(n, pFim, pIni)` (:63) puts index 0 at `pFim`. Diagrams call `Inicie(Rectangle(pt2, pt1-pt2))` / `SuperInicie(0, pt2, pt1)`, so **ponta A = second click, ponta B = first click**. `PreLigacaoSeta.Inicie` turns on the arrow at B (:50-56), and `SetaB` is drawn at the last point (SuperLinha.CalculeSetas :1097-1127) — read literally the default arrowhead lands on the *first*-clicked shape (verify at runtime before copying the behaviour).
* `Linha.AnexePontos()` (:292-327) hit-tests each end (`CaptureBaseFromPoint`, then `ProcessaComposicao` so a point inside an EA resolves to its inner relationship) and calls `setEm`. `Linha.FormasALigar` (:333, transient) is meant to force targets via `Ligar()` (:340) but is effectively never applied (see section 4). Dropping a dragged end re-runs the hit-test (PontoDeLinha.mouseReleased :113-138); dragging a whole unanchored line re-attaches both ends (Linha.java:470-500).
* `inteligente` = orthogonal auto-routing (`SuperLinha.OrganizeLinha` :119+).

**Who may connect to whom** (`Forma.CanLiga(Forma other, Linha)`; default refuses only self, Forma.java:611-621):

| Class | Rule |
|---|---|
| `Legenda` (:423), `RaiaAtividade` (:32) | never |
| `FormaTextoBase` (Texto, cardinalities, apenso texts), `Desenhador` | only if `simplesDezenho == false` (Livre) (FormaTextoBase.java:124, Desenhador.java:418) |
| `PreEntidade` (PreEntidade.java:63-71) | refuses another `PreEntidade`; otherwise delegates to `other.CanLiga(this)` |
| `PreRelacionamento` (PreRelacionamento.java:58-84) | accepts entities and attributes only; refuses an entity if already a self-relationship or if it is its own EA; a second link to the same entity allowed only while it is the only entity (forms a self-relationship) |
| `PreAtributo` (PreAtributo.java:89, 390-416) | one "principal" link on the side matching its direction; non-attributes only through it; attribute↔attribute forms composite attributes |
| `PreEspecializacao`/`PreUniao` (:123-140) | only `Entidade` (EA excluded); turns smart routing off |
| `EapProcesso` (:77-82) | only `EapBarraLigacao` |
| `EapBarraLigacao` (:208-216) | anything not already linked to it |
| `DecisaoAtividade`, `PreIniFimAtiv` | always — even to themselves (:39, :63) |

Net effect: Conceitual allows Entidade–Relacionamento, Entidade–Atributo, Relacionamento–Atributo, Atributo–Atributo, Entidade–Especialização/União (Entidade–Entidade gets an auto-relationship); Lógico, Fluxo, Atividade, Livre allow anything but self; EAP only Processo–Barra.

**Auto-created / attached objects**

* **Cardinalidade** on a conceptual `Ligacao` (`Ligacao.PrepareCardinalidade` ~Ligacao.java:225-262, run on `reSetBounds`/`AnexePontos`): when one end is a `PreEntidade` and the other a `PreRelacionamento`, a `Cardinalidade` is created (if missing) and fixed to the **entity-side** end (`Fixe`); free end → hidden; other combinations → removed. Not deletable on its own (deleting deletes the line, `AskToDelete` :297). Values `TiposCard`: C11 "(1,1)", C01 "(0,1)", C1N "(1,n)", C0N "(0,n)" (default C0N; unknown "(?,?)", PreCardinalidade.java:95-162). `papel` (role) is shown after the card (`FullCard`, :168).
* **LogicoLinha** cards: CardA (C01) and CardB (C0N), each fixed to its end; `AlterCard` forbids n:n; `ajusteSeta` places arrows from the ordinals (LogicoLinha.java:46-56, 224-245, 313-374).
* **EntidadeAssociativa**: inner `PreRelacionamento interno`, non-selectable sub-item removed from the diagram list and placed in `subItens`, inset by `distSelecao*4` (`ReenquadreInterno`); moves/resizes/z-order propagate; hit-tests inside it return the inner relationship (PreEntidadeAssociativa.java:21-209).
* **Texto bound to a line**: `SuperLinha.tag` ↔ `Texto.LinhaMestre` (SuperLinha.java:894-923); positioned at the line's middle unless moved manually (Texto.java:235-268).
* **Arrow labels** (`PreLigacaoSetaComApenso.PrepareTexto`, :57-77): `FluxSeta`→`FluxTexto`, `SetaAtividade`→`TextoAtividade`, `LivreLigacao`→`LivreTextoApenso` "..." 50×30; centred above the line; not deletable on its own (`PreTextoApenso.AskToDelete` :156).
* **FormaArea capture** (FormaArea.java:600-728): membership = the area's listener list; capturable = strictly inside and not a line; moving the area drags its members if `moverSubs`; auto-capture only on creation in Atividade.
* **EapBarraLigacao**: snaps ends to the top-centre (parent) or along the bottom/sides (children) (`PosicionePonto` :163-197); `OrganizeEap`/`FullOrganizeEap` lay out the tree (:829-850, :1018); parent = top-most linked shape (:817).
* **Especialização/União**: `ocupados[3]`, `ocupados[0]` = apex = parent/result entity (PreEspecializacao.java:42-60).

### 1.4 Validation while drawing and special behaviours

* Forbidden links are silent (PontoDeLinha.java:77-80). Composite commands fall back to the simple one when their precondition fails. Messages: EA conversion refused while linked (`Controler.MSG_INFO_TEM_LIGACAO`, EntidadeAssociativa.java:137); "Não há seleção hábil a editar…" (DiagramaConceitual.java:653); "Não há tabelas no diagrama selecionado!" (DiagramaLogico.java:454,470,686). Malformed specialization only shown in the inspector. Cardinalities and apenso texts cannot be deleted directly (`Diagrama.Remove` :1404-1412).
* **Organize attributes** (`CONST_DO_ORGATTR = 123`, PreEntidade.java:73, PreRelacionamento.java:97, Atributo.java:255; `PreEntidade.DoAnyThing(123)` :159-183): linked attributes are placed 40 px left/right (direction flipped) or stacked 20 px above/below by side; then sub-attributes are organized.
* **Ancorador** buttons (desenho/Ancorador.java:184-206; codes from `getAncorasCode()`, run via `runAncorasCode`): 0 anchor toggle and 1 delete (all, FormaElementar.java:636-680); 2 organize attributes (PreEntidade, PreRelacionamento, Atributo); 4 attribute editor (PreEntidade :265); Tabela: 3 field editor, 5 field-type editor, 6 DDL, 7/8 move field/constraint up/down, 9 delete selected field/constraint (Tabela.java:76, 1172-1256).
* **Realce** (highlight, Diagrama.java:2492-2562; `cmdRealcar`): everything outside {selection + linked shapes + lines} is painted grey (221,221,221) via `setDisablePainted(true)`; conceptual overrides pull in a relationship's entities, a line's cardinality, an EA's inner links (DiagramaConceitual.java:668-698). Persisted in InfoDiagrama XML (`Realce`) and, as `Elementar.disablePainted`/`Diagrama.realce`, in .brM3.
* "Ancorado" also stops a dragged line from re-attaching (Linha.java:479). Livre lines thicken on hover (`fator_largura=2`).

## 2. User-facing features

### 2.1 Menus, toolbars, actions, canvas input

"props" = `principal/Propriedades_pt_BR.properties`.

**Action model.** Two enums (controlador/Controler.java:107-132): `Comandos` (one drawing tool per artifact type + `cmdDesenhador`, `cmdTexto`, `cmdLegenda`, `cmdApagar`) and `menuComandos` (edit/file/micro-adjust/align/size). Each becomes an `Acao` (controlador/Acao.java; name/icon/tooltip from props `diagrama.<Name>`, `.img`, `Controler.comandos.<lower>.descricao`; icons 16 px with white made transparent, :32-46). `Acao.normal` routes to `Editor.DoAction` (tool) or `Editor.DoActionExtender` (command) (:71-77). Accelerators `Controler.comandos.<cmd>.tecla` / mnemonics `.mtecla` are attached only in `Controler.PopuleMenus` (Controler.java:277-413). Enablement in one place, `Controler.makeEnableComands` (:432-507): Cut/Copy/CopyImg/Del/CopyFormat/MicroAjuste need ≥1 selected; SelProx/SelAnt/BringToFront/SendToBack/SelectAllByType need exactly 1; SelectAll/Export need items beyond `Diagrama.totalInicialDeItens`; DimPast*/DimAlign* need >1; PasteFormat needs a copied format; Save needs the diagram modified, SaveAll any modified.

**Menu bar** (principal/FramePrincipal.java:827-917): Arquivo, Editar, Diagrama, Repositório, Ajuda.

| Menu | Item | Shortcut (props line) | Behaviour |
|---|---|---|---|
| Arquivo | Novo ▸ (one per type) | Shift+Ctrl+C/L/F/A/E/I (374-379) | `Editor.Add` (Editor.java:1124-1135, 1350-1362), name `<Type>_<n>` (:1709-1720) |
| | Abrir | Ctrl+A (500) | `ShowDlgLoadDiagrama` → `AbrirDiagramaFromFile` (:1137-1141) |
| | Arquivos recentes ▸ | – | first 10 + "Limpar recentes" (FramePrincipal.java:239-266, Editor.java:873-908) |
| | Fechar / Fechar todos | Ctrl+F (501) / – | Editor.java:1145-1164; `Fechador(true)` FramePrincipal.java:104-112,1192-1252 |
| | Imprimir... | Ctrl+P (502) | `fmImpressao` (FramePrincipal.java:957-968) |
| | Exportar... | Ctrl+E (503) | image export (2.5) |
| | Salvar / Salvar Como / Salvar Todos | Ctrl+B / Ctrl+1 / Ctrl+2 (504-506) | `Diagrama.Salvar` |
| | Sair | Ctrl+Q (596) | `Fechador(false)` |
| Editar | Desfazer / Refazer | Ctrl+Z / Ctrl+R (475-476) | history (2.4) |
| | Recortar / Copiar / Copiar como imagem / Colar | Ctrl+X / C / I / V | XML clipboard, image clipboard (2.6) |
| | Copiar formatação / Colar formatação | Ctrl+M (473) / Ctrl+F (472) | `util/CopFormatacao` |
| | Destacar (Realçar) | Ctrl+W (474) | `Diagrama.setRealce`: show only selection + attached items (Diagrama.java:2502-2532) |
| | Selecionar próximo / anterior | Ctrl+O / Ctrl+E (465-466) | cycle `ListaDeItens` (Diagrama.java:1317-1369) |
| | Selecionar todos deste tipo / Selecionar tudo | Ctrl+N (464) / Ctrl+T (463) | same Java class as primary (:1379-1388) |
| | Trazer para frente / Enviar para trás | Ctrl+B / Ctrl+D (467-468) | primary only |
| | Apagar | DELETE (478) | `deleteSelecao()` |
| Diagrama | Comandos ▸ | (shortcuts `Controler.interface.Diagrama.Command.*.tecla` never read) | per type via `Diagrama.populeComandos` (Diagrama.java:455, Editor.java:1448): Conceitual "Converter para lógico", "Editar atributos"; Lógico "Organizar tabelas", "Editar campos", "Editar tipos", "Converter para físico"; EAP "CLI" (DiagramaEap.java:155-165) (props 637-667) |
| | one item per drawing tool | – | `Controler.AjusteBarra` (Controler.java:509-541) |
| Repositório | Exibir repositório / Adicionar seleção / Salvar repositório | – | 2.8 (FramePrincipal.java:847-883,1114-1138) |
| Ajuda | Ajuda / Verificar atualização / Sobre | F1 / – / – | 2.8 (FramePrincipal.java:885-913) |

The canvas right-click popup reuses the Editar actions (FramePrincipal.java:113). `cmdDelToSel` is declared but unimplemented; `cmdTreeNavegador`/`cmdTreeSelect` are internal tree-sync signals (FramePrincipal.java:969-1014).

**Toolbar** (FramePrincipal.java:491-696, bound at :135-209): Abrir, Salvar, Fechar, Imprimir | Desfazer, Refazer | Anterior, Próximo | Frente, Trás | micro-adjust ←↑↓→ (b0-b3) | Zoom − / % / + | Copiar/Colar formatação | DimPastLeft/Top/Right/Bottom/Width/Height, DimAlignH, DimAlignV (b6-b13). Also: diagram-type bar (one button per "Novo"); the **artifact palette** tab "Artefatos" (pointer toggle + one 40×40 toggle per tool of the current type + Delete; every type has Desenhador, Legenda, Texto, Apagar/eraser; Controler.java:209-246,509-529, Diagrama.java:301-304,1542-1550); custom **diagram tab strip** (controlador/Mostrador.java: 130 px tabs, `*` when modified, hover close icon, :308-353); status bar (last error in red from BrLogger, opens Logs; blinking autosave text, Editor.java:1969-1975).

**Canvas input.** `QuadroDeEdicao` (4096×4096 at zoom 1, 50 px margin) forwards to `Diagrama`; coordinates divided by zoom (`tradutorZoom`, Diagrama.java:744-764).
* Tool + press: create at point; tool resets unless **Ctrl** is held (Diagrama.java:661-673, 1555-1559). Hover with a tool highlights the target (`ProcessaOverDraw` :819-847).
* Press on empty space: rubber band (`controlador/Selecionador.java`); release selects every item **intersecting** it, primary = closest to release point; Shift/Ctrl adds (Diagrama.java:913-939). Shift/Ctrl+click toggles (:1019-1061). First selected = primary; others get differently coloured handles (:1071-1099). Dragging moves all selected (:1142-1150). Double-click forwarded to the element (:651-659).
* Ctrl+wheel zooms; plain wheel scrolls (vertical/horizontal depending on pointer near right/bottom edge) (Diagrama.java:941-950, Editor.java:811-831).
* Keys (Editor.java:361-425; `Diagrama.ProcesseTeclas` :1196-1315): arrows move 3 px (Ctrl: 1 px), Shift+arrow resizes the primary, anchored items don't move; Delete; Esc cancels tool; Enter focuses the Inspector `setTexto` row; Ctrl+Tab / Ctrl+Shift+Tab next/previous; typing a printable char starts editing the text in the Inspector (replace vs append per `cfg.apagartextoaoeditar`, :362-390). Modifier state tracked via `WHEN_IN_FOCUSED_WINDOW` input maps with an AltGr workaround (:98-245).
* Selecting an item shows the **Ancorador** floating button strip next to it (`Diagrama.superAncorador`, `cfg.ancorador`).

**Align / size** (util/CopFormatacao.java:51-164, Editor.java:1057-1075): reference = first selected; each other alignable `Forma`: DimPastLeft/Top/Right/Bottom align that edge; DimPastWidth/Height copy size; DimAlignH chains items left→right with gap `InfoDiagrama.alinhamento_h` (60) centred vertically; DimAlignV chains top→bottom with gap `alinhamento_v` (50) centred horizontally (InfoDiagrama.java:170, editable :86-88). Micro-adjust buttons call `ProcesseTeclas(VK_*)` honouring global Ctrl/Shift (Editor.java:1014-1025).

### 2.2 Inspector and navigation tree

* Left pane tabs: **Inspector** (selected element, or the diagram when nothing is selected), **Navegação** (JTree), **Configuração** (app settings) + `InspectorDicas` help text below (FramePrincipal.java:390-424).
* `InspectorProperty.TipoDeProperty` (controlador/inspector/InspectorProperty.java:53-64): `tpNothing, tpSeparador, tpApenasLeituraTexto, tpApenasLeituraCor, tpTextoNormal, tpTextoLongo, tpNumero, tpBooleano, tpMenu, tpCor, tpSelecObject, tpCommand`; factories `PropertyFactorySN/Texto/TextoL/Numero/Menu/Cor/Separador/ApenasLeitura*/Command/CommandPlain/ActionSelect`; caption `Inspector.obj.<key>`, tip `Inspector.dica.<key>` (:40-51); `Tag` distinguishes commands. Widgets (`InspectorItemBase.SuperFactory` :317-357): checkbox, colour (JColorChooser + extra tab with legend colours, util/PainelSelecaoCor.java), long text "..." (`DlgExecutor`), read-only, select-object link, command "..." (→ `Editor.ProcesseCmdFromInspector`, Editor.java:1501-1603: load image, legend editor, drawer editor, font chooser, add/delete sub-item, `cmdDoAnyThing(Tag)`), collapsible separators, combo (value = index), text field.
* Navigation: Up/Left previous editable row, Down/Right next (menus skipped); Enter commits, Esc reverts; combos/checkboxes commit on change (Inspector.java:79-154, 294-420); rows reused when the property list shape is unchanged (:471-516).
* Conditional enabling (`InspectorPprtAgrupador`; `AddCondicao/AddCondicaoForTrue/ForFalse`, InspectorProperty.java:207-228; disable wins, InspectorPprtAgrupador.java:81-100).
* Applying (`Diagrama.AceitaEdicao`, Diagrama.java:1601-1727): setter called by **reflection** (name = property key; arg boolean / Color from "r,g,b,a" / int / String); dotted `Sub.setX` edits sub-items (`processeEdicaoSubItem`). Multi-selection: applied to every selected item of **exactly the primary's class** (primary only for InfoDiagrama, non-FormaElementar, or parts); `setLeft/Top/Width/Height` applied as deltas; font command likewise (Editor.java:1557-1581). The Configuração tab uses the same path on `Editor` setters and persists via `SetAndSaveIfNeed` (:638-681).
* Diagram inspector (`InfoDiagrama`, controlador/apoios/InfoDiagrama.java:62-102): read-only version, name, unique ID (if `cfg.mostrarids`), file, type, width, height; editable authors, notes, zoom (index into `zoonsd`), alignment gaps, font.
* Navigation tree: root = diagram, one node per `Forma` (`MostreSeParaExibicao`, Forma.java:930-933; Diagrama.java:392-409; icon by class name, FramePrincipal.java:211-231), sub-nodes call `DoSubItemSel`; click selects, double-click selects + scrolls (:1017-1046); follows canvas selection; rebuilt only when the item count changes (Editor.java:783-790).


### 2.3 Conceptual → Logical conversion

`CCL` = `controlador/conversor/conversorConceitualParaLogico.java`; `P:n` = line in `principal/Propriedades_pt_BR.properties`. Cardinalities are `PreCardinalidade.TiposCard` ordinals: `0=C11 (1,1)`, `1=C01 (0,1)`, `2=C1N (1,N)`, `3=C0N (0,N)` (PreCardinalidade.java:95-98; `setCard(int)` falls back to C0N on a bad index incl. -1, :112-118). `LinkTable(A, B, cardO, cardD)` (CCL:438-444) creates a `LogicoLinha` with ponta A on A carrying `cardO`, ponta B on B carrying `cardD`, then `ajusteSeta()`; `Ligue` (CCL:446-486) picks anchors from `Forma.MapaPosi` (8 sectors).

#### Entry point and phases

* Menu "Converter para lógico" (P:642, command `COMM_CONV="convlogico"`, DiagramaConceitual.java:73,77-86) or inspector button (`ATAG=85`, :109-126). `rodaComando` (:97-103) creates a new empty logical diagram (`Editor.AddAsAtual(tpLogico)`, Editor.java:1371-1375) and calls `beginConvert(this, destino)`.
* `beginConvert` (CCL:64-106) sets `destino.isCarregando = true` (suppresses IR auto-processing and DoMuda), then a short-circuit `&&` chain (70-79) — any `false` (cancel/error) stops; **nothing is rolled back**:
  1. `perguntaCaracteres` (108-120) — Q1
  2. `converterEntidades` (132-145)
  3. `converterAtributos` (147-283)
  4. `converterEspecializacao` (623-807)
  5. `converterUniao` (1347-1446)
  6. `converterAutoRelacionamento` (511-608)
  7. `converterRelacionamento` (891-941) — incl. associative entities' internal relationships
  8. `converterEntidadeAssossiativa` (943-959)
  9. `exportarAssessorios` (1297-1345) — Q8
  10. `processeConstraints` (1537-1568, 1576-1620, 1625-1643, 1645-1686)
* On success (84-95): `renomeieFKs` (1483-1508), `organizeDiagrama` (502-507), report. On failure (97-101): warning box only.
* Not handled at all: weak entities / identifying relationships (`Ligacao.LigaComEntFraca`, Ligacao.java:57, never called), UNIQUE constraints, `ON UPDATE` (commented out, CCL:1578, 1605-1617).
* Bookkeeping: `Links` (conceptual shape → logical shapes, conversorLink.java:91-118; one shape may map to several tables), `camposOrigem: HashMap<Campo,Campo>` (FK field → referenced field, 1517-1525), `origemLigacao: HashMap<LogicoLinha,Tabela>` (FK holder per line, 1531-1535), `frutoAutoRelacionamento` (509), `campoTipoJaSetado` (673), `directFK/directPK` (1261-1262).

#### Naming and helpers

* `removerCaracteresEspeciais` (1510-1515) applies `Utilidades.textoParaCampo` (util/Utilidades.java:203-223: strip accents, ç→c, ñ→n, delete `!`, map ``[´`?@#$%¨*()={}~^].;-+'ªº:/`` to `_`, whitespace runs → `_`) only if the user chose so in Q1.
* Keys: `msgcov.fk.prefix=FK_` (P:691), `msgcov.fk.sufix=_FK` (P:692), `msgcov.pk.prefix=PK_` (P:693, unused), `msgcov.pk.sufix=_PK` (P:694), `msgcov.conceitual.sufixo.tipo=_TIPO` (P:682), `msg15=INT` (generated field type, P:708). FK prefix is `FK_` if the reference name is all upper-case else `fk_` (`Utilidades.IsUpper`, :98-100).
* `Tabela.Add(name)` de-dups via `NomeieCampo` (Tabela.java:386-394, 912-927) but callers then `setTexto(name)` back (bug B1).
* Field-copy helpers: `ImportaComoCampo(tb, Atributo)` (285-295: name, `key=isIdentificador`, `tipo=tipoAtributo`, observação, dicionário); `ImportaCampo(tb, Campo, pre)` (297-308, copies key/fkey); `ImportaCampoIgnoreConstrais` (310-320); `ImportaCampoChave(ori, dest, pre)` (322-338: copy of each key of ori as `fkey` non-key, records camposOrigem); `ImportaCampoChaveKFK` (340-355: key+fkey); `ImportaCampo(ori, dest)` table→table (357-381, skips identical duplicates, copies camposOrigem).
* Types: only `Atributo.tipoAtributo` → `Campo.tipo`; FK copies take the referenced type; generated PK/`_TIPO` fields are `INT`; hidden-attribute types come from their text.
* Placement: `CriarTabela(T)` (610-615) at `(T.right + 120, T.top)`, nudged down by 24 while another item sits at exactly that point (`EspacoOcupado` 489-500); entity tables at the entity's location (135). Final `DiagramaLogico.OrganizeTabelas()` (DiagramaLogico.java:253-321) pushes tables apart (≥80 px vertical, ≥160 px horizontal) and re-anchors lines.

#### Rules per pattern

* **Entity** (132-145): one table per `PreEntidade` (incl. `EntidadeAssociativa`), name `rm(texto)`. No PK created here.
* **Entity attributes** (147-283): direct attributes = lines whose other end is an `Atributo`. Entity must map to exactly one table, else error `"MSG_CONVERT_ERROR: QTD TBL n"` and abort (158-171). Plain attributes → `ImportaComoCampo`. Composite / optional / multivalued (max >1 or n) → **Q2** (210-211). Leaves collected by `captureAtributos` (406-434): multivalued "limited" if max <0 or >10 (copies = limited ? 1 : max), recurse into children, >50 leaves → limited; composite parent never becomes a field.
  * Q2 answer 0 "create table" (250-273): new table `ntb` named `rm(a)`; `LinkTable(tb, ntb, cardO, cardD)` with cardO = (1,1) if optional/multivalued else (0,1), cardD = (0,N) if limited else (0,1); `ntb` gets PK `a_PK` INT NOT NULL; **entity table** gets FK `a_FK` → ntb PK (direction: entity references attribute table); leaves into `ntb`.
  * Q2 answer 1: leaves as fields in `tb` (k copies for multivalued max k).
  * Hidden attributes (`atributosOcultos`, 176-200): one field per line `"name [type]"`, non-key. Not processed for relationships.
* **Specialization** (623-807, only `Especializacao`): malformed → "Especialização mal formulada ID %d" (P:719) and skipped; processed parent-first (deferral loop, cycles silently skipped, 640-671). In code "exclusiva" = parent has exactly one specialization triangle (Especializacao.java:55-68); parcial/total from the shape. **Q4**; `pretx = FK_|fk_ + principal + "_"` (731).
  * 0 one table per entity (734-741): `LinkTable(principal, s, (1,1), (0,1))`, `ImportaCampoChaveKFK(principal, s, pretx)` → subtype PK = parent key (+ own identifiers, composite).
  * 1 single table (742-768): `MoverLigacoes(s, principal)` (809-843) + `RemovaLigacoesIguais` (871-882, 1286-1295), copy fields, `NormaliseImportacaoKeys` (1448-1478), retarget Links, delete s; if exclusive add `principal_TIPO` INT with observation "Campo criado no processo de conversão: tipo de [<principal>]:" (P:734).
  * 2 only subtypes (769-803, only when single specialization): each parent line is re-created to every subtype (cardinalities reoriented), parent fields copied into every subtype, parent table deleted.
* **Union** (1347-1446): malformed → "União mal formulada ID %d" (P:774). **Q5**. 0 one table per entity: `LinkTable(principal, s, -1→(0,N), (1,1))`, `ImportaCampoChave(principal, s, prefix)`. 1 single table: `CloneLigacoes` (845-869), copy fields, retarget, normalise keys, delete members.
* **Self-relationship** (511-608; exactly two legs to the same entity, PreRelacionamento.java:49-55): `Card2 = max`, `Card1 = min` ordinal. Both ≤(0,1) → recursive FK column automatically; both N → relationship table automatically; else **Q6**. Recursive FK: `T_<key>` fkey fields in T, no line. Table: `T2 = rm(R [+ "_i"])`, `LinkTable(T, T2, (1,1), Card2)`, fields `T_A_<key>` and `T_B_<key>` (fkey only, no PK). `ProcesseFrutoAutoRel` (1645-1686) later splits the merged FK into two constraints with a second line. Relationship attributes go to T2 (or T) via `recebaEConvertaAtributos` (598-603, may ask Q2).
* **Relationships** (891-941): list = all `Relacionamento` + each associative entity's internal one; self-rels skipped; <2 entities → "Relacionamento mal formulado [%s]" (P:735). All legs (1,1) → **merge** (any arity, no question); >2 legs → **n-ary**; else **binary**.
  * Merge (961-1001): first table absorbs the others (move lines, copy fields, delete), renamed `prin_t` for each t, moved to the average position; relationship attributes via `ImportaComoCampo` (no Q2).
  * N-ary (1003-1042): new table `rm(re)` at the relationship's location; per table t: `LinkTable(prin, t, card2, card)` with card2 = (0,1) if leg is optional else (1,1); `ImportaCampoChave(t, prin, t_)` (non-key FKs → no PK); renamed `Rel_T1_T2_...`. Relationship attributes **lost** (B7).
  * Binary (1044-1259): sides ordered so `card1 ≤ card2`. **Q7** when 1:N or (1,1)-(0,1) (1103); (0,1)-(0,1) and N:N always get a new table.
    * 0 "add keys of ent1 to ent2" (1123-1140, 1159-1207): `ImportaCampoChave(tab1, tab2, pf+ent1_)`, `LinkTable(tab1, tab2, card1, card2)`; same table both sides → `AdicionarChaveEstrangeira` self-FK (1264-1279); relationship attributes go to the FK side.
    * 1 when card2 == (0,1): merge (1208-1209).
    * otherwise new table (1213-1258): name `rm(re)` or `ent1_ent2`; per side `LinkTable(prin, t, card, c1)` + non-key FK copies `pf+t_<key>` (no PK); attributes into `prin`.
* **Associative entity** (943-959): merge the entity's table with its internal relationship's table (`principal_secundaria`), no null check (B8).
* **Constraints** (`processeConstraints` 1537-1568): PK per table via `Tabela.direct_ProcesseIrKey` (Tabela.java:1273-1293); one FK constraint per (FK table, referenced PK) grouping composite keys, line = one whose recorded FK holder matches; `Valide()`; self-rel split; `processeConstraintsDirect` (1625-1643).
* **RI actions** (`condicaoIR` 1576-1620), only `ON DELETE`:

  | PK-end card | FK end optional ((0,N)/(0,1)) | FK end mandatory |
  |---|---|---|
  | (0,1) | SET NULL | CASCADE |
  | (1,1) | CASCADE | RESTRICT |
  | (1,N)/(0,N) | NO ACTION | NO ACTION |

* **`renomeieFKs`** (1483-1508): every FK field becomes `rm(pf + originTable + "_" + originField)` (duplicates get `_` appended; in self-rel tables `_<table>`), overriding all earlier FK names. Constraints are never named.

#### Interactive questions

Dialog (`conversorDialogo.java`, `conversorDrawer.Escreve` 115-144): modal; bold info lines, radio options (some disabled, one pre-selected), "Observação:" lines; background = cropped conceptual diagram at 30 % opacity (91-111); "Origem"/"Destino" toggles switch the editor (83,96,228-234). Buttons: **"Continuar"** (Enter) → chosen index; **"Aceitar todas as sugestões a partir de agora"** → default now and for **all** remaining questions of the run (`Questione`, CCL:384-403; conversorOpcoes.java:38-58); **"Cancelar conversão"** (Esc) → abort. Window position remembered.

| ID | Trigger | Text | Options (★ default) |
|---|---|---|---|
| Q1 | always first (108-120) | "Início do processo de conversão do modelo conceitual para o modelo lógico" (P:679) | 0★ "Substituir caracteres especiais (ç, +, ã, é e etc) por \"_\"" (P:680); 1 "Não substituir caracteres especiais - manter como está." (P:681) |
| Q2 | composite / optional / multivalued attribute (entities, relationships, self-rels) (210-248) | "Atributo composto / opcional / multivalorado: <name>" (P:686,688,697-700) | 0 "Criar uma tabela para acomodar os atributos" (P:704); 1 "Incluir o(s) atributo(s) como campo(s) na futura tabela \"%s\"" (P:705/706). Default 0 if multivalued with useful max else 1. "Limited" → option 1 disabled + observation P:707, P:709-710 |
| Q4 | every specialization (678-720) | "Conversão de especialização/generalização parcial|total e exclusiva|não exclusiva" (P:720-725), "Uma entidade especializada encontrada partindo de %s" / "%d entidades especializadas partindo de %s" (P:726-727) | 0 "Uso de uma tabela para cada entidade." (P:728); 1 "Uso de uma única tabela para toda hierarquia." (P:729); 2 "Uso de tabela apenas para entidade(s) especializada(s)" (P:730, + "(desaconselhado em especialização parcial)" P:731; only with one specialization). Default 0 if partial else 1; multiple inheritance → default 0, option 1 disabled (P:733) |
| Q5 | every union (1368-1381) | "Conversão de união de entidades referente a " (P:721) + P:727 | 0★ one table per entity; 1 single table |
| Q6 | self-rel not both ≤(0,1) and not both N (528-553) | "Auto relacionamento com cardinalidade %s e %s encontrado!" (P:711), "Entre \"%s\" e \"%s\"" (P:713) | 0 "Criar relacionamento recursivo na(s) tabela(s) resultante(s) de %s" (P:715); 1 "Criar uma tabela para o auto relacionamento." (P:716). Default 0 if Card2==(1,N) else 1; (1,1)+(1,1|1,N) disables 0 (P:717) — but the default can still be the disabled option (B2) |
| Q7 | binary 1:N or (1,1)-(0,1) (1103-1122) | "Relacionamento com cardinalidade %s e %s. Observações:" (P:736), P:713, P:737 | 0★ "Adicionar a(s) chave(s) de \"%s\" à \"%s\"." (P:741); if card2==(0,1): 1 "Fundir as tabelas relacionadas com \"%s\" a \"%s\"." (P:744), 2 "Criar uma tabela para o relacionamento." (P:745); else 1 = create table |
| Q8 | diagram has Texto/Desenhador/Legenda (1297-1345) | "Copia de objetos assessórios ao modelo (textos, desenhos e legendas" (P:764) | 0★ "Copiar objetos assessórios: %s" (P:772; copy+paste via XML clipboard); 1 "Não copiar" (P:773) |

(A per-attribute question Q7b, P:742-743/762-763, at 1160-1181 is unreachable.)

#### Errors and report

Inline only: malformed specialization/union/relationship messages and the QTD TBL error go to `Erros`. Success: INFORMATION box "Diagrama convertido" (P:778) / "Processo de conversão concluído" (P:776) + "\nHouve erros:" (P:777) and the error list. Cancel/abort: WARNING "Diagrama parcialmente convertido" (P:780) / "Processo de conversão cancelado" (P:779) — collected errors are not shown.

### 2.4 Logical model and SQL/DDL generation

Paths: `L/` = `diagramas/logico/`, `E/` = `controlador/editores/`. UI text from `principal/Propriedades_pt_BR.properties` (inspector keys `Inspector.obj.<key>` / `Inspector.dica.<key>`) and `principal/Formularios_pt_BR.properties`.

#### Data model

**Campo** (`L/Campo.java`)

| Field | Line | Meaning |
|---|---|---|
| `texto` | 118 | Column name; setter repaints and calls `Tabela.RefreshPosNovoTexto` (217-223). |
| `tipo` | 236 | Free-text SQL type, "" = none. Setter notifies `MSG_CMP_CHANGE_TIPO`, which propagates the type across linked constraints (`DiagramaLogico.ReciveNotifiqueIR` 567-594). |
| `complemento` | 237 | Free text after the type in DDL ("Complemento (ex. NOT NULL)"). |
| `dicionario` | 239 | Free text; saved/edited, never output. |
| `observacao` | 238 | Free text, not part of the model. |
| `separador` | 240 | Legacy: set only when an XML `<Campo>` has no `<Texto>` (`LoadFromXML` 335-337); DDL does not skip it. |
| `key` / `fkey` / `Unique` | 241/242/248 | PK / FK / in-some-UNIQUE. Setters call `Tabela.ProcesseIrKey` (185-191), `ProcesseIrFK` (169-175), `ProcesseIrUnique` (254-261); raw `SetKey/SetFkey/SetUnique(bool)` (177,193,263) skip side effects. `SetUnique(isadd, constr)` (267-278) targets one UNIQUE. |

Derived: `getCampoOrigem()` (120-131) = source column of the FK where this column is destination; `getTabelaOrigem()` (288-294); display `name + ": " + tipo` (107-109).

**Tabela** (`L/Tabela.java`): ordered `Campos` (83) and `Constraints` (116); flags `autosize` (973), `showInPlain` (400), `showDDL` (401), `plainIR` (432), `mostrarConstraints` (1440); separator/prefix read from the diagram (1428,1433); `NomeieCampo` de-dups names with `_1`, `_2` (912-927). Constraint sync (skipped while loading): at most one PK created/removed automatically (`direct_ProcesseIrKey` 1273-1293, `AnaliseAndRemove` 826-832); UNIQUE flag adds to first UNIQUE / removes from all (1328-1356); FK flag adds the column as destination (null source) to the first invalid FK or a new one (1383-1407). `RemoveCampo` (799-824) and `InternalRemoveConstraint` (839-867) clean up and send `MSG_IR_PREDELETE` to detach dependent FKs (`DiagramaLogico` 635-646).

**Constraint** (`L/Constraint.java`): owner `tabela` (37, auto-added in ctor 43-45); `enum CONSTRAINT_TIPO { tpPK, tpUNIQUE, tpFK }` (305-307, default tpPK 316, XML stores ordinal 606); `nomeada`/`nome` (310-311), `getNomeFormatado()` falls back to "IR chave primária" / "IR único (UNIQUE)" / "IR chave estrangeira" (421-423). Parallel lists `camposDeOrigem`/`camposDeDestino` (313-314): PK/UNIQUE use origem = own columns, destino = nulls; FK uses destino = own FK columns, origem = referenced columns (may be null). `Add(origem, destino)` (446-474) copies the source type to the FK column. `constraintOrigem` (318; `setConstraintOrigem` 343-372 resets origins; `LigacaoDireta` 324-341 keeps compatible ones), `ligacao: LogicoLinha` (544), `ddlOnUpdate`/`ddlOnDelete` (843-844, free text, suggested "CASCADE, RESTRICT, NO ACTION, SET NULL"), `validado`/`motivoValidade` (542,226).

Validation reasons (213-219, messages 46-54 keys `Inspector.obj.constraint.validacao.*`): 0 OK "Validada"; 1 CONS_ORIGEM "* sem IR de origem"; 2 QTD_CMP "* qtd. campos"; 3 TIPO "* tipos de dados"; 4 CAMPO_REP "* repetição de campo"; 5 NAO_LIGADO "* informar ligação"; 6 KEY_AND_UNIQUE "* PK é sempre ÚNICO".

**DataBaseModel** (`L/DataBaseModel.java`): `nome`, `versao`, `descricao`, `reservedWords`, `dataTypesToJava`, cached `getDataTypes()` (60-67). Hard-coded `InicieAnsi2011` (93-464): "SQL Ansi 2011 - w3c" 1.0.0, ~340 reserved words (+ "FOREIGN KEY", "PRIMARY KEY"), 19 types (BIT, BLOB, BOOLEAN, CHAR, CHARACTER, CLOB, DATE, DECIMAL, DOUBLE, FLOAT, INTEGER, NCHAR, NUMERIC, REAL, SMALLINT, TIME, TIMESTAMP, VARCHAR, XML). Never loaded from file (TODO 467-468); used only for type-combo suggestions and highlighting; serialized in .brM3 but **not** in XML.

**DiagramaLogico**: `separatorSQL` (653, ";") and `prefixo` (670, "", since 3.2) edited under "SQL/DDL" in the diagram inspector (391-393). Commands: Organizar tabelas (`orgtab` 253-322), Editar campos, Editar tipos, Converter para físico (menu 330-361, inspector buttons 394-400; Ctrl+O/C/T/S, properties 647-665).

#### DDL generation

`Constraint.getDDL()` (786-833), `sepa` = separator, `P` = prefix; column lists via `getCamposStr` (190-197: `(a, b)`, null entry `[]`, blank name `?`):
* PK named: `ALTER TABLE <tbl> ADD CONSTRAINT <P><nome> PRIMARY KEY (cols)<sepa>`; unnamed: `PRIMARY KEY (cols)`.
* UNIQUE named: `ALTER TABLE <P><tbl> ADD CONSTRAINT <nome> UNIQUE (cols)<sepa>`; unnamed: `UNIQUE (cols)`.
* FK (always ALTER): name = `P+nome` or `P + "FK_" + tbl + "_" + (index among all table constraints + 1)`; missing pieces rendered as `???` (199-211, 813-818):
  ```
  ALTER TABLE <P><tbl> ADD CONSTRAINT <name>
  FOREIGN KEY (<dest cols>)
  REFERENCES <P><origTbl> (<orig cols>)      -- "REFERENCES ??? (???)" if no source
  [ON DELETE x ON UPDATE y | ON DELETE x | ON UPDATE y]<sepa>
  ```

`Tabela.DDLGenerate(out, mode)` (689-761), modes (683-687): 0 TABELAS, 1 INTEGRIDADE (unused), 2 TUDO, 3 INTEGRIDADE_PK_UN_NOMEADAS, 4 INTEGRIDADE_FK. CREATE TABLE: `CREATE TABLE <P><tbl> (`; columns indented 4: `name [tipo] [complemento]` + ` PRIMARY KEY` if single-column unnamed PK + ` UNIQUE` per unnamed single-column UNIQUE; table-level `PRIMARY KEY (a, b)` for composite unnamed PK and `UNIQUE (x, y)` for unnamed multi-column UNIQUEs; `)` + separator. Named PK/UNIQUE and FKs follow, each preceded by a `" "` line; continuation lines indented 4 (`AddSubsDDL` 763-770).

Shown in: table shape when "Mostrar DDL" (616-645); table command `tabela.printddl` / anchor `CODE_DDL` (dialog with `/* brModelo: */` + TUDO, 1259-1264); constraint editors' previews; **Converter para físico** (`ConverterParaFisico`, DiagramaLogico 500-543): loops the EditorDeTipos until every column has a type (Cancel aborts), then `/* <name>: */`, per table (ListaDeItens order) TABELAS + named PK/UNIQUE, then all FKs at the end (no dependency sort), shown in MostradorDeCodigo.

Sample:
```
/* Diagrama: */

CREATE TABLE Cliente (
    id INTEGER PRIMARY KEY,
    nome VARCHAR(50) NOT NULL,
    email VARCHAR(80) UNIQUE
);

CREATE TABLE Pedido (
    id INTEGER PRIMARY KEY,
    fk_Cliente_id INTEGER
);
 
ALTER TABLE Pedido ADD CONSTRAINT FK_Pedido_2
    FOREIGN KEY (fk_Cliente_id)
    REFERENCES Cliente (id)
    ON DELETE CASCADE;
```

#### FK ↔ line ↔ cardinality linkage, validation

* Drawing a `LogicoLinha` (`DiagramaLogico.RealiseComando` 103-171): `SuperInicie(0, pt2, pt1)` so ponta A = second click (FK/destination table), ponta B = first click (source). If the clicked source column is key/unique, an FK is auto-created: destination column added if none clicked (name `fk_`/`FK_` + srcTable + `_` + srcCol, uppercase if table name is all-caps), marked fkey, target = UNIQUE containing it else PK, existing FK to that constraint reused; then `ajusteSeta()`.
* Line/constraint sync: `Tabela.maisLigacao`→`ReLiga` (1455-1471), `menosLigacao`/`Desligacao` (1410-1426), `LogicoLinha.Destroy` (256-277); `PerformLigacao` registers the two tables so deleting the source clears `constraintOrigem` (`Tabela.ReciveNotificacao` 776-791).
* Cardinalities: `TiposCard { C11, C01, C1N, C0N }` → `(1,1) (0,1) (1,n) (0,n)` (PreCardinalidade 95-98); defaults CardA=C01, CardB=C0N (`InitLCC` 49-56); not deletable; `setaAutomatica` (341) + `ajusteSeta` (358-374) put the arrow at the end with the "smaller" ordinal (both if equal); setting one end to (0,n)/(1,n) forces the other to (0,1)/(1,1) (`AlterCard` 314-325). Purely visual — they never feed DDL.
* `Constraint.Valide()` (232-288): PK/UNIQUE invalid only for single-column key+unique (KEY_AND_UNIQUE). FK checks in order: no line and not self-ref → NAO_LIGADO; no source → CONS_ORIGEM; column count mismatch → QTD_CMP; null source or type mismatch → TIPO; repeated source → CAMPO_REP. Invalid shown as rounded rectangle around the icon (Constraint 100-102,162-164; Campo 77-80), inspector "Situação" (732), and `???` in DDL.

#### Data dictionary

**No data-dictionary report exists.** `Campo.dicionario`, `Constraint.dicionario` and `Forma.textoAdicional` (XML `<Dicionario>`, Forma 878/903; labelled "Dicionário" only when `nodic=false`, i.e. conceptual shapes, else "Texto adicional", Forma 812/836) are free text. The converter copies attribute dictionary/observação into Campos (conversorConceitualParaLogico.java 293, 305, 318, 336, 353, 377, 1473). Never drawn, exported or put in DDL.

#### Editors (all modal; refuse with "Não há tabelas no diagrama selecionado!")

* **EditorDeCampos** (`E/EditorDeCampos.java`): table combo + rename (448-472); add column; "Adicionar em série" parses lines `name [type [complement...]]` (203-228); per row: name, type combo (existing + DataBaseModel types), PK/FK/Único checkboxes (full setters), delete. Complement only in inspector.
* **EditorDeTipos**: tree of tables with ok/error icon (369-379), per-column type combo; "Continuar..." mode from Converter (OK/Cancel/Esc) vs "Editar tipos" mode (DiagramaLogico 693-698, 426-445).
* **EditorDeIR** (PK): "IR nomeada" + name, per-column key checkbox + type + FK/Único + delete, DDL preview.
* **EditorDeIrUnique**: list of UNIQUE constraints with add/delete/up/down (363-421), name, preview, per-column membership (517-529).
* **EditorDeIrFK**: list of FKs (add/delete/up/down), name, preview; "Tabela de origem" (linked tables, `[AUTO]` self, `*` stale; 724-729, 778-790), "Integridade referencial" (source PK/UNIQUEs, 818-822), "Ligações" (lines with cardinality text, 823-838), "Editar" source constraint (448-458); per-column include + "Origem:" source column (used ones in red, 1097-1114). ON UPDATE/ON DELETE only in the inspector (Constraint 745-746).
* **Inspector**: Campo (380-419), Constraint (720-768), move up/down; double-click a constraint opens its editor (Tabela 1484-1495).
* **MostradorDeCodigo** ("Exibição de modelo físico"): HTML JLabel with `<ol>` line numbers, types blue / reserved words red (327-386, not HTML-escaped); zoom 1-72; Copy (247-251, Ctrl+C); Edit in `EditorTexto` (not read back); Save `.sql` defaulting to `<diagram dir>/<name>.sql`, platform default encoding (260-282); "Limpar caracteres especiais" ASCII-folds (Utilidades.textoParaTabela 225-240); close Esc/Ctrl+Enter.

Bugs in this area are folded into section 4.

### 2.5 Undo/redo, autosave, recent files, open/save, multiple diagrams

* **Undo/redo** (controlador/apoios/Historico.java): per diagram a list of **full serialized snapshots** appended on every `DoMuda` (Editor.java:1410-1416), redo tail discarded (:80-95), `MAX = 500` (:28); undo/redo **replace the Diagrama object** with a deserialized copy, keeping name/path, marking modified, restoring zoom (:70-78, Editor.java:1459-1481). The history list is also the list of open diagrams (:137-146).
* **Autosave** (Editor.java:1731-1956): `cfg.autosalvarintervalo` minutes (default 5, 0 = off, inspector accepts 0-29, :1742-1748); `java.util.Timer`; only if something changed; writes `ArrayList<byte[]>` of GuardaPadraoBrM streams to `<user.dir>/autosave.chc` (format in 3.1); status blinks "Auto-salvando..."; save/close rewrite it; clean exit writes an empty list; at startup `LoadAutoSave` (:1914-1955, called FramePrincipal.java:271-273) asks (props 589-590) and restores each as a modified tab.
* **Recent files**: `cfg.recentes`, `;`-separated absolute paths, MRU (`Editor.addLastOpened` :857-861), menu shows 10, list never trimmed.
* **Open/Save dialogs** (util/Dialogos.java, util/Arquivo.java:15-18): extensions `brM3`, `xml`, `png`, `bmp`. Open filter "BrModelo" (brM3+xml) / bin / xml / all (Dialogos.java:294-326); already-open file → message + activate tab (Editor.java:833-844); an untouched current diagram is replaced in place (:1194-1214). Save As filters "BrModelo(bin)" (default) / "BrModelo(xml)", appends extension, remembers last folder, confirms overwrite (Dialogos.java:172-211, Diagrama.java:2163-2168).
* **Multiple diagrams**: tabbed; always at least one open (closing the last creates a new default, Editor.java:1645-1647, 1722-1729); per-diagram zoom and scroll (`ScrPosicao`); close of a modified diagram asks Yes/No/Cancel; exit / "Fechar todos" show `principal/Salvar.java` (checklist of modified diagrams; any failed save aborts); exit also offers to save repository and help (FramePrincipal.java:1192-1252).

### 2.6 Printing and image export

* Print dialog (principal/fmImpressao.java + controlador/Impressor.java): 512×512 overview with page grid; **Colunas** (default 3) / **Linhas** (default 2), 1-20, each recomputing the other from the page aspect (Impressor.java:113-151); only pages covering the drawn extent count (:217-237); **"Proporcional"** prints 1:1 (:192-215); **"Mostar área de impressão"** draws page boundaries on the canvas (`Diagrama.PaintAI` :365-379); "Config. Impressora" = `PrinterJob.printDialog` (util/PrintControler.java:110-139); "Total de páginas: N [L*C]".
* Printing renders the diagram into one big `BufferedImage` (`ImageGenerate.geraImagemForPrn`), splits into tiles and stretches each to the imageable area (PrintControler.java:23-95; job name "brModelo", portrait).
* Preview (principal/fmImpressaoPreview.java + controlador/ImpressorPreview.java): one page at paper size with margins; first/prev/next/last, "Imprimir esta página", "Imprimir tudo"; label "Pg. x de y".
* **Export** (Editor.java:1165-1176): whole diagram from (0,0) to drawn extent + 4 px, diagram background, PNG (or BMP by extension).
* **Copy as image** (Editor.java:1030-1048): selected items only, no handles, cropped with 2 px border, `DataFlavor.imageFlavor` (util/TransferableImage.java).

### 2.7 Zoom, grid, copy/paste, copy format

* Zoom steps `zoonsd = {0.125, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0, 5.0}` (Editor.java:727-729); +/− step only when the current zoom equals a step (:731-760); `setZoom` accepts 0.1-8 (:696-711); stored per diagram (XML `Zoom` percent).
* Grid: colour (241,246,251), spacing `cfg.gradelargura` (default 20, 0-600), `cfg.mostrargrade` (Diagrama.java:336-356). **No snap-to-grid.**
* Copy = selection XML (3.3) as plain text (Diagrama.java:2251-2256). Paste (:2264-2349): text → parse XML, `LoadFromXML(doc, colando=true)`, translate pasted items to the visible top-left (+2×`distSelecao`), half-attached lines move only free points, pasted items selected; image → new `Desenhador` with the image at visible top-left + 4 px. `InfoDiagrama.IsTheShame()` detects pasting into the same diagram.
* Copy format (util/CopFormatacao.java:68-108): copies `setGradiente`, `setGradienteStartColor`, `setGradienteEndColor`, `setGradientePinteDetalhe`, `setGradienteCorDetalhe`, `setGDirecao`, `setForeColor`, `setAlfa`, `setDashed` + font from the primary; paste applies whichever of those each target exposes (font only if `Forma.editFonte`), via reflection (`Diagrama.ColeFormatacao`); one format buffer per editor.

### 2.8 Dictionary of data

See 2.3/2.4: there is **no data-dictionary report**; only free-text `dicionario` fields.

### 2.9 Repository, help, about/update, logs, CLI

* **Repository / "partes prontas"** (partepronta/): `<user.dir>/Template.brMt` (format 3.4), created empty if missing. "Adicionar seleção" asks a title and captures PNG + selection XML (`GerenciadorPartes.Add`/`ImagemDaSelecao` :53-82; FramePrincipal.java:1114-1126). Window `FormPartes` (JFrame): toggle buttons for parts **of the current diagram type** (`Popule` :478-493), preview image, edit title, delete, up/down, insert (also double-click) = `diagramaAtual.doPaste(xml)` (:375-385). Saved via its menu or on exit.
* **Help** (helper/): `<user.dir>/Ajuda.brMh` (format 3.4); F1 opens `FormHelp` (FramePrincipal.java:1141-1146, FormHelp.java:1136-1188). Reading: topic tree, HTML view, image, breadcrumb of last 5 topics (:805-824), related links, text search (:939-953), "to diagram" opens the topic's example XML as a new diagram (:997-1006). Editing (toggle `btnEditar`, no protection): add/delete/move topics, title, raw HTML, parent, links, "from diagram" stores current diagram XML + image (:1008-1027), save. Root topic (ID 0) HTML is replaced by `RepositorioHtml.generateSobre()` (:1139-1147).
* **About** (`FrameSobre.Inicie`, :104-142): root help topic HTML ("BrModelo 3.31", authors, "Setembro de 2020").
* **Update check** (principal/FormAtualizar.java:151-226): synchronous HTTP GET `http://www.sis4.com/brModelo/versao.htm` on the EDT; lines joined by `|`, field 0 = latest version, field 1 = download URL; compared by string equality with `"3.3.1"` (principal/Aplicacao.java:47-49); link opened with `Desktop.browse`. Only other URL: `http://www.sis4.com/brModelo/Ajuda.html` (display only, RepositorioHtml.java:42).
* **Logs** (util/BrLogger.java): in-memory list of `{Tipo, Valor, Complemento}`; last shown in the status bar; nothing written to disk; `principal/FormaLogs.java` table (Nr / Tipo / Complemento / Exception) with "Limpar".
* **CLI (EAP only)**: Diagrama › Comandos › CLI or inspector "cli" (tag 95) (DiagramaEap.java:155-190) → non-modal `FormCli` with `EapCLI` (FormCli.java:211-232). Console `principal/cli/MasterCli.java`: prompt `# `, continuation `.>` while braces/parens are unbalanced (CliDiagramaProcessador.java:139-167), history ↑/↓, Tab completion, Ctrl+V multi-line paste, Ctrl+Q exit, Ctrl+D cancel (MasterCli.java:168-208, 413-430). Parsing (CliDiagramaProcessador.java:263-325): each `{...}`/`(...)` group replaced by `$$var_N` placeholders, split on spaces, keyword aliases from props `Controler.cli.exp.*` (818-838), case-insensitive, grammar tree of `Sintaxe` nodes (`variavel` = `{...}`, `variavelnum` = `(...)`).

  | Command | Syntax |
  |---|---|
  | exit | `SAIR\|QUIT\|Q\|EXIT` |
  | help / list | `LISTAR\|LIST\|LST\|LI\|?\|AJUDA\|HELP\|H` |
  | clear | `CLEAR\|CLE\|CLS\|LIMPAR` |
  | set ambient | `SET AMBIENT\|AMB\|AMBIENTE\|AM <SCREEN.X\|SCR.X\|S.X \| SCREEN.Y… \| OBJECT.W\|OBJ.W\|O.W \| OBJECT.H…> (n)`; defaults 200/200/120/58 (:36-41, 444-464) |
  | new process | `NOVO\|NO\|NOV\|NV PROCESSO\|PROC\|PR (x,y) {text}` → `EapProcesso` obj.w×obj.h; text `GET(n)` reuses process ID n (EapCLI.java:91-122) |
  | vertical EAP | `NOVO EAP VERTICAL\|VER\|VERT\|VERTI\|VERTIC\|VE {lines}` |
  | horizontal EAP | `NOVO EAP HORIZONTAL\|HOR\|HZ\|HORIZ\|HORI\|HO CENTRO\|CEN\|CENT\|CE \| ESQUERDA\|ESQ\|ESQU\|ES \| DIREITA\|DIRE\|DIR\|DI {lines}` |

  EAP body (EapCLI.java:134-341): first line = root, following lines = children, a line with a nested `{...}` = sub-tree; ≥2 lines; placed at amb.scr.x/y with `EapBarraLigacao` bars and `EapLigacao` lines, then `PreOrganizeEap`/`FullOrganizeEap`. `EapFormManual` (EapFormManual.java:288-341) is a wizard that builds such a command (X, Y, orientation, root text, children) and pastes it into the CLI.

### 2.10 Configuration and i18n

* `<user.dir>/config.chc`, `java.util.Properties` (Configuer.java:40,107). Translation bundle and user settings share **one HashMap**: bundle keys win on load (:45-66); on save keys starting `Inspector.`, `diagrama.`, `Linha.cmd.`, `Controler.` are skipped (:113-118); `setValor` rewrites the file on every call (:88-91); `getValor(k)` returns `k` itself when missing (callers compare to the key, Editor.java:278-332).

  | Key | Default | Meaning |
  |---|---|---|
  | cfg.mostrardimensoesaomover | true | dimension hints while dragging (Forma.java:436, PontoDeLinha.java:454) |
  | cfg.mostrargrade / cfg.gradelargura | true / 20 (0-600) | grid |
  | cfg.ancorador | true | floating action strip |
  | cfg.propaguedeletetolines | true | deleting a shape deletes its lines (Forma.java:1211) |
  | cfg.location.salvar, cfg.location.x/.y | false / – | restore window position |
  | cfg.tipodefault | 0 | default diagram type ordinal |
  | cfg.mostrarids | false | show IDs in inspector |
  | cfg.mostrartooltips | false | tooltips on inspector rows |
  | cfg.autosalvarintervalo | 5 | autosave minutes (0 off) |
  | cfg.apagartextoaoeditar | true | typing replaces text (never reloaded at startup) |
  | cfg.recentes | "" | MRU list |

  Configuração tab layout: Editor.java:587-621.
* **i18n**: `ResourceBundle.getBundle("principal/Propriedades", new Locale("pt","BR"))` hard-coded (Configuer.java:202-208); NetBeans forms load `principal/Formularios_pt_BR` by literal name (21 files). **Only pt_BR exists** (`Propriedades_pt_BR.properties` 1527 lines, `Formularios_pt_BR.properties` 255 lines); many strings are hard-coded Portuguese in Java.

## 3. Persistence

There are four on-disk formats plus two internal ones:

| Format | Ext / file | Writer | Reader | Encoding |
|---|---|---|---|---|
| Native diagram | `*.brM3` | `Diagrama.Salvar(File,boolean)` controlador/Diagrama.java:2160-2223 | `Diagrama.LoadFromFile` controlador/Diagrama.java:1919-1969 | Java serialization, **two nested streams** |
| XML diagram | `*.xml` | `XMLGenerate.GeraXMLtoSaveFrom` util/XMLGenerate.java:74-111 | `Diagrama.LoadFromXML(Document,boolean)` controlador/Diagrama.java:1992-2072 | DOM XML (see 3.3) |
| Templates ("partes prontas") | `Template.brMt` (cwd) | `GerenciadorPartes.SaveData` partepronta/GerenciadorPartes.java:126-139 | `GerenciadorPartes.LoadData` :101-114 | Java serialization; each part embeds XML text + PNG bytes |
| Help | `Ajuda.brMh` (cwd) | `AjudaManager.SaveData` helper/AjudaManager.java:61-72 | `AjudaManager.LoadData` :47-59 | Java serialization |
| Autosave | `autosave.chc` (cwd) | `Editor.AutoSalveToFile` controlador/Editor.java:1815-1826 | `Editor.LoadAutoSave` controlador/Editor.java:1912-1956 | Java serialization of `ArrayList<byte[]>`, each `byte[]` a full `.brM3` stream |
| Config | `config.chc` (cwd) | `Configuer.SaveCfg` controlador/Configuer.java | `Configuer.LoadCfg` | `java.util.Properties` text (NOT serialization) |
| Clipboard copy/paste | system clipboard | `Diagrama.doCopy` → `SaveToXml(this,true)` Diagrama.java:2244-2249 | `Diagrama.doPaste` :2257 | same XML, selection only, root has `FIRST_SEL` |
| Undo history (memory only) | — | `Diagrama.SaveToStream` Diagrama.java:1866-1878 | `Diagrama.LoadFromStream` :1899-1911 | raw serialized `Diagrama` (no wrapper), up to 500 snapshots/diagram (controlador/apoios/Historico.java:28-32) |

All files under "cwd" are resolved against `System.getProperty("user.dir")` (Configuer.java `LoadCfg`/`getAutoSaveFile`, GerenciadorPartes.java:117, AjudaManager.java:42).

### 3.1 `.brM3` container layout

Save path (controlador/Diagrama.java:2181-2192):

```java
this.setArquivo("");                       // path is NOT persisted (transient anyway)
GuardaPadraoBrM seg = new GuardaPadraoBrM(this); // runs Diagrama.SaveToStream(this) -> byte[]
seg.versaoDiagrama = versaoA + "." + versaoB + "." + versaoC;   // "3.2.0" today
out.writeObject(seg);                      // outer ObjectOutputStream on the FileOutputStream
```

So a `.brM3` file is:

```
OUTER stream:  AC ED 00 05  TC_OBJECT  classdesc controlador.apoios.GuardaPadraoBrM (SUID 1138331722566089686)
                 fields (stream order = sorted, see below):
                   Tag            : String  -> Diagrama.getVersao() e.g. "3.2.0"  (autosave: diagram name)
                   autor          : String  -> "Carlos Henrique Cândido" (constant default)
                   data           : String  -> "13-02-2012"            (constant default)
                   diagrama       : byte[]  -> INNER stream (complete, own AC ED 00 05 header)
                   versao         : String  -> "1.0.0"                 (constant default)
                   versaoDiagrama : String  -> "3.2.0"
INNER stream:  AC ED 00 05  TC_OBJECT  classdesc diagramas.<tipo>.Diagrama<Tipo> -> super controlador.Diagrama
                 ... whole object graph (all shapes, lines, points, fonts, colors, shapes, enums, Class objects)
```

`GuardaPadraoBrM(Diagrama dg)` (controlador/apoios/GuardaPadraoBrM.java:16-20) serializes the diagram into a separate `ByteArrayOutputStream` and stores the bytes; `getDiagrama()` (:37-48) opens a second `ObjectInputStream` on them. A Rust reader therefore has to parse the outer stream, pull the `[B` array value of field `diagrama`, and run a second, independent parse on it (handle tables are not shared between the two streams).

Load path (controlador/Diagrama.java:1933-1947): read `GuardaPadraoBrM`, call `getDiagrama()`, `setMaster(editor)`, **regenerate** `InfoDiagrama.diagramaUniversalUnicID` (`ReGeraUniversalUnicID`, :476-478; random 10-byte hex "AB-CD-EF..." from `InfoDiagrama.geraUnicDiagramaID`, controlador/apoios/InfoDiagrama.java:37-44), set the file path and set the diagram name from the file name (the name itself is transient). Then `Editor.ProcessePosOpen` (controlador/Editor.java:1194-1214) calls `Diagrama.OnAfterLoad(isXml)` — the only override is `DiagramaLogico.OnAfterLoad` (diagramas/logico/DiagramaLogico.java:713-718) which replaces a `null` `prefixo` with `""` (evidence that old files lack fields added later; see 3.2.6).

The `versaoDiagrama`/`Tag` strings are never checked on load. The serialVersionUIDs are explicit on every model class (listed below), so the stream itself is the only "versioning".

Autosave (controlador/Diagrama.java:2225-2241, controlador/Editor.java:1800-1826): every `autoSaveInterval` minutes (Editor.java:1767-1786), each *modified* diagram is wrapped exactly like a `.brM3` (but `Tag` = diagram name) into a `byte[]`, all collected in an `ArrayList<byte[]>` and written as one stream to `autosave.chc`. Nesting is therefore three levels: `ArrayList` stream → `byte[]` (GuardaPadraoBrM stream) → `byte[]` (Diagrama stream). On clean exit (`EndAutoSave`, Editor.java:1831-1837) an empty list is written (the 58-byte `autosave.chc` committed in the repo is exactly that: `ArrayList` size 0). On startup `LoadAutoSave` asks the user and restores each entry via `Diagrama.LoadFromBrm` (Diagrama.java:1978-1990), name taken from `Tag`.

### 3.2 Java-serialization object graph (inner stream)

#### 3.2.1 General rules a Rust parser must honour

* **Field order in the stream**: `ObjectStreamClass` writes a class's serializable fields sorted *primitives first, then references*, each group sorted by name with `String.compareTo` (uppercase before lowercase: `ID` < `Selecionavel` < `ancorado`). Instance data is written per class **from the top-most serializable superclass down** (e.g. `Elementar` → `FormaElementar` → `Forma` → `FormaRetangular` → `PreEntidade` → `Entidade`), each class's slot containing only its own declared fields. The tables below list fields in *source* order with line numbers; the parser should key by (class, field name), not by position — the stream is self-describing.
* **`final` instance fields are serialized** (only `static` and `transient` are skipped). Many `final int`/`final String` "constants" (`CONST_DO_ORGATTR`, `COMM_*`, `EDITOR_*`, `TIPOSETA`...) are therefore present in every object and must be read and ignored.
* **No model class has `writeObject`/`readObject`/`readResolve`/`writeReplace`/`Externalizable`** (grep over src: the only serialization calls are the `ObjectOutputStream.writeObject` call sites listed in 3.0). Custom serialization appears only in JDK classes reached by the graph (3.2.4).
* **The graph is heavily cyclic** and uses back-references (`TC_REFERENCE`) everywhere: every `Elementar.master` points back to the root `Diagrama`; `PontoDeLinha.linhaDona` → line → `Pontos` → points; `Elementar.listeners` is a bidirectional list between linked shapes and lines; `Campo.tabela`/`Constraint.tabela` → `Tabela`; `baseDrawerItem.dono` → owner; `Legenda$ItemDeLegenda.this$0` → `Legenda`; `ParteAjuda.master/superior` (help). Objects are often first encountered deep inside another object's field (e.g. a `Tabela` first reached through `PontoDeLinha.em`). The parser needs a handle table and must build objects lazily / with arena indices, and must not recurse unboundedly in Rust (diagrams with thousands of points produce deep nesting: Java's own writer recurses).
* **UI/runtime state is serialized** along with the model: selection (`Diagrama.itensSelecionados`, `FormaElementar.selecionado`, `Campo.selecionado`, `Constraint.selecionado`, `Tabela.campoSelecionado`, `constraintSelecionado`), hover (`Diagrama.overDraw`, `PontoDeLinha.overDraw`), mouse state (`Diagrama.isMouseDown`, `DiagramaDownPos`, `draging`, `PontoDeForma.down/isMouseDown`, `PontoElementar.inidown`, `DimensionadorArea.down/inidown/isMouseDown`), the anchor overlay (`Diagrama.superAncorador`), cached geometry (`Forma.pontoPosi0..7`, `Linha.PontosParaDesenho/pontosParaDesenhoX/Y`, `FormaNaoRetangularBase.Regiao`, `SuperLinha.SetaA/SetaB`, `Campo.area`, `Constraint.area`, `FormaLosangular.SubPointos`, `FormaTriangular.PontosDoTriangulo`, `Ancorador.areas`), and `java.awt.Cursor` objects. The port should read and discard these.
* **Redundant geometry**: `Elementar` stores `left/top/width/height` *and* `size: Dimension` *and* `clientRectangle: Rectangle` (desenho/Elementar.java:37-45). Use `left/top/width/height` as the source of truth.
* **Java `Class` objects are serialized**: every `Diagrama` subclass has `private final Class[] classesDoDiagrama` (and `controlador.Diagrama` itself has its own empty one at controlador/Diagrama.java:92). The stream therefore contains a `[Ljava.lang.Class;` array of `TC_CLASS` entries, each carrying a full class descriptor (including descriptors for classes that have no instance in the file, e.g. `diagramas.logico.Campo` is listed for logical diagrams even though `Campo` is not a `FormaElementar`).
* **Inner class**: `desenho.formas.Legenda$ItemDeLegenda` is a non-static inner class (desenho/formas/Legenda.java:137) with **no explicit serialVersionUID** and a synthetic field `this$0 : Ldesenho/formas/Legenda;` in the stream.
* **Enums** are written as `TC_ENUM` with the constant name (list in 3.2.5).
* **Schema evolution**: old files written by earlier 3.x builds may miss fields added later (e.g. `DiagramaLogico.prefixo`, handled in `OnAfterLoad`), and Java fills missing fields with defaults (`null`/0/false — *not* the field initializer). The Rust side must default every field and never assume presence.

#### 3.2.2 Class hierarchy reached from a `Diagrama`

Serializable roots: `controlador.Diagrama implements Serializable, ClipboardOwner` (controlador/Diagrama.java:85), `desenho.Elementar implements ElementarListener, Serializable` (desenho/Elementar.java:26), `desenho.preDiagrama.baseDrawerItem implements Serializable, IObjetoPintavel` (desenho/preDiagrama/baseDrawerItem.java:38), `diagramas.logico.Campo` (Campo.java:28), `diagramas.logico.Constraint` (Constraint.java:33), `diagramas.logico.DataBaseModel` (DataBaseModel.java:29), `util.DesenhadorDeTexto` (util/DesenhadorDeTexto.java:24), `desenho.formas.Legenda$ItemDeLegenda` (Legenda.java:137). None of them extends a non-serializable class with state.

```
controlador.Diagrama (SUID 21212121212121)
 ├─ diagramas.conceitual.DiagramaConceitual (-3835903539927031392)
 ├─ diagramas.logico.DiagramaLogico         (5042110897774875283)
 ├─ diagramas.fluxo.DiagramaFluxo           (8966014390922983766)
 ├─ diagramas.atividade.DiagramaAtividade   (-4112112303506516169)
 ├─ diagramas.eap.DiagramaEap               (-2209832873627630709)
 └─ diagramas.livre.DiagramaLivre           (1440265007689102490)

desenho.Elementar (2103191058069777)
 ├─ desenho.PontoElementar (7864045481197956704)
 │   ├─ desenho.formas.PontoDeForma (-238630331092502618)          resize handles
 │   └─ desenho.linhas.PontoDeLinha (-8695206427443411236)         line vertices/ends
 ├─ desenho.formas.DimensionadorArea (-625690746882991181)          lane dividers of FormaArea
 └─ desenho.FormaElementar (-1032848572397943975)
     ├─ desenho.Ancorador (7623942990410762612)                      floating action buttons
     ├─ desenho.linhas.Linha (2744377223700872067)
     │   └─ desenho.linhas.SuperLinha (-6648325468968978514)
     │       ├─ desenho.preAnyDiagrama.PreLigacao (4654449532952974461)
     │       │   └─ diagramas.conceitual.Ligacao (-8105972246347830149)
     │       ├─ desenho.preAnyDiagrama.PreLigacaoSeta (-8546091399978837981)
     │       │   ├─ diagramas.fluxo.FluxLigacao (1122443174297288831)
     │       │   ├─ diagramas.atividade.LigacaoAtividade (-621549876042127360)
     │       │   ├─ diagramas.eap.EapLigacao (6205513013521266652)
     │       │   ├─ diagramas.livre.LivreLigacaoSimples (-9220433713787957517)
     │       │   └─ desenho.preAnyDiagrama.PreLigacaoSetaComApenso (-2754545357698771189)
     │       │       ├─ diagramas.fluxo.FluxSeta (-2743241381072752114)
     │       │       ├─ diagramas.atividade.SetaAtividade (3550303368965697341)
     │       │       └─ diagramas.livre.LivreLigacao (3699704445132677421)
     │       └─ diagramas.logico.LogicoLinha (250742280172172228)
     └─ desenho.formas.Forma (632178864799887969)
         ├─ controlador.apoios.InfoDiagrama (4149452269833523526)     hidden diagram-metadata shape
         ├─ desenho.formas.Desenhador (-6675432580840672702)           image/arrow/drawing
         ├─ desenho.formas.Legenda (-706529994751090967)  (+ Legenda$ItemDeLegenda, no SUID)
         ├─ desenho.formas.FormaArea (4366780837704194852)
         │   └─ diagramas.atividade.RaiaAtividade (3142806418501291919)
         ├─ desenho.formas.FormaRetangular (-9002399542594756137)
         │   ├─ desenho.preAnyDiagrama.PreEntidade (6302631403788417883)
         │   │   ├─ diagramas.conceitual.Entidade (-7107006599560243972)
         │   │   └─ desenho.preAnyDiagrama.PreEntidadeAssociativa (7744242295858549314)
         │   │       └─ diagramas.conceitual.EntidadeAssociativa (7518332308924246293)
         │   └─ diagramas.atividade.ForkJoinAtividade (8001639822305503977)
         ├─ desenho.formas.FormaTextoBase (5374766439117842226)
         │   ├─ desenho.preAnyDiagrama.PreCardinalidade (7310412510571815118)
         │   │   ├─ diagramas.conceitual.Cardinalidade (-9219630166211153571)
         │   │   └─ diagramas.logico.LogicoCardinalidade (1456264234125393022)
         │   └─ desenho.preAnyDiagrama.PreTexto (101922832291188735)
         │       ├─ diagramas.conceitual.Texto (-8327102253638096870)   (used by ALL diagram types)
         │       └─ desenho.preAnyDiagrama.PreTextoApenso (6920592210168176051)
         │           ├─ diagramas.fluxo.FluxTexto (-757285006393666224)
         │           ├─ diagramas.atividade.TextoAtividade (1364161501841228409)
         │           └─ diagramas.livre.LivreTextoApenso (2640523135001628941)
         ├─ desenho.formas.FormaNaoRetangularBase (8190306678762122439)
         │   ├─ desenho.preAnyDiagrama.PreAtributo (7136642795302925356)
         │   │   └─ diagramas.conceitual.Atributo (-5223581706365131753)
         │   ├─ desenho.formas.FormaCircular (-452954710335094585)
         │   │   ├─ diagramas.atividade.EstadoAtividade (-3283778296478726591)
         │   │   └─ diagramas.atividade.PreIniFimAtiv (-499379874848514932)
         │   │       ├─ diagramas.atividade.InicioAtividade (5679101297671037972)
         │   │       └─ diagramas.atividade.FimAtividade (-209450608909519046)
         │   ├─ desenho.formas.FormaLosangular (8855549220259709835)
         │   │   ├─ desenho.preAnyDiagrama.PreRelacionamento (-361853607881278277)
         │   │   │   └─ diagramas.conceitual.Relacionamento (260085365330070656)
         │   │   └─ diagramas.atividade.DecisaoAtividade (3967982872321626365)
         │   ├─ desenho.formas.FormaTriangular (-582124975126214085)
         │   │   ├─ desenho.preAnyDiagrama.PreEspecializacao (4701897775925018386)
         │   │   │   ├─ diagramas.conceitual.Especializacao (3595682719755602909)
         │   │   │   └─ desenho.preAnyDiagrama.PreUniao (-3414008491237272878)
         │   │   │       └─ diagramas.conceitual.Uniao (8765681402109033957)
         │   │   └─ diagramas.livre.LivreTriangulo (1879344171165195360)
         │   └─ desenho.formas.FormaNaoRetangularDisformeBase (4979116307999403371)
         │       ├─ desenho.preAnyDiagrama.PreMergeLigacoes (-1543607393468216991)  (not in any classesDoDiagrama)
         │       ├─ diagramas.fluxo.FluxFormaBaseComplementar (6541937677078308606)
         │       │   ├─ FluxIniFim (-2307344882941774598), FluxProcesso (4191424730638062945),
         │       │   ├─ FluxConector (-6407281252916876141), FluxDecisao (7228459112937871606),
         │       │   ├─ FluxDocumento (-4209546284523864373), FluxVDocumentos (-1672607296106370076),
         │       │   └─ FluxNota (-7379680056945455946)
         │       └─ diagramas.livre.LivreBase (634717196393984568)
         │           ├─ LivreRetangulo (3740634104066034638), LivreRetanguloArr (-2712462959374650168),
         │           ├─ LivreComentario (-2762375162776817796), LivreDocumento (3465943528995307046),
         │           ├─ LivreVariosDocumentos (1699623308177437273), LivreNota (-8978661788500185689),
         │           ├─ LivreCirculo (-4320967864621147459), LivreLosango (531349171884606537),
         │           ├─ LivreSuperTexto (5883576226863251810), LivreJuncao (-6937144218354697754)
         └─ desenho.preDiagrama.baseDrawerFromForma (4532072927400419827)
             ├─ diagramas.logico.Tabela (-8275314691624584199)
             ├─ diagramas.eap.EapProcesso (7455235988018549136)
             └─ desenho.preDiagrama.baseDrawer (-5417641185054502949)
                 └─ diagramas.livre.LivreDrawer (8822609460359454495)
         └─ diagramas.eap.EapBarraLigacao (1939864565434922497)   (extends Forma directly)

Other serializable leaves: desenho.preDiagrama.baseDrawerItem (7929621219268376814),
diagramas.logico.Campo (2099779589753765643), Constraint (2017041120493765643),
DataBaseModel (2017041613233765643), util.DesenhadorDeTexto (-1504310755614588296).
```

(Classes with no own fields — e.g. `Entidade`, `Relacionamento`, `FormaRetangular`, `FormaCircular`, all `Flux*` leaves except `FluxDocumento`/`FluxVDocumentos`/`FluxTexto`, most `Livre*` leaves — still appear as a class descriptor with 0 fields in the chain.)

Ownership/containment, i.e. *where* each object is reachable from:

* `Diagrama.subItens : ArrayList<Elementar>` — everything painted, incl. points/handles (controlador/Diagrama.java:273).
* `Diagrama.ListaDeItens : ArrayList<FormaElementar>` — the model elements (shapes + lines + the hidden `InfoDiagrama`), in creation/z order (:278). This is what XML iterates.
* `Diagrama.infoDiagrama : FormaElementar` (an `InfoDiagrama`) — diagram metadata (authors, notes, font, alignment grid) (:103).
* `FormaElementar.subItens : List<Elementar>` — children: e.g. `PreEntidadeAssociativa` puts its internal `Relacionamento` here (PreEntidadeAssociativa.java:58-65).
* `Forma.Pontos : PontoElementar[8]` — 8 `PontoDeForma` resize handles (Forma.java:46,66).
* `Linha.Pontos : ArrayList<PontoDeLinha>` — vertices; first = ponta A, last = ponta B (Linha.java:35). `PontoDeLinha.em : Forma` = shape the end is attached to (PontoDeLinha.java:89), `linhaDona` = owning line (:110), `lado` = side of the shape (0..3) (:402).
* `PreLigacao.Card : PreCardinalidade` (conceptual line's cardinality label) (PreLigacao.java:51); `LogicoLinha.CardA/CardB : LogicoCardinalidade` (LogicoLinha.java:59-60); `PreCardinalidade.Fixo : PontoDeLinha`, `ligadoA : Linha` (PreCardinalidade.java:275,285).
* `PreLigacaoSetaComApenso.texto : PreTextoApenso` (label riding on an arrow) (PreLigacaoSetaComApenso.java:61) ↔ `PreTextoApenso.LinhaMestre` (PreTextoApenso.java:111).
* `SuperLinha.tag : PreTexto` (a free `Texto` bound to a line) (SuperLinha.java:894) ↔ `Texto.LinhaMestre : SuperLinha` (Texto.java:205).
* `PreEspecializacao.ocupados : PontoDeLinha[3]` (which line ends occupy the 3 triangle vertices) (PreEspecializacao.java:40).
* `Tabela.Campos : ArrayList<Campo>`, `Tabela.Constraints : ArrayList<Constraint>` (Tabela.java:83,116); `Constraint.camposDeOrigem/camposDeDestino : ArrayList<Campo>`, `constraintOrigem : Constraint` (referenced PK/UNIQUE in the other table), `ligacao : LogicoLinha` (Constraint.java:313-318,544).
* `DiagramaLogico.dataModel : DataBaseModel` (DiagramaLogico.java:545).
* `FormaArea.regioes : ArrayList<DimensionadorArea>` (lanes) (FormaArea.java:67); captured children are tracked only via `Elementar.listeners`.
* `Desenhador.Itens`, `baseDrawer.Itens : ArrayList<baseDrawerItem>` (Desenhador.java:614, baseDrawer.java:556); raw images in `Desenhador.byteImage`, `baseDrawerItem.byteImage : byte[]` (PNG produced by `util.TratadorDeImagens.toByteArray`, TratadorDeImagens.java:108-120, or whatever bytes were pasted).
* `Legenda.Itens : ArrayList<Legenda$ItemDeLegenda>` (Legenda.java:178).
* `Forma.TextoFormatado : util.DesenhadorDeTexto` (text layout helper with its own `Font`) (Forma.java:100).
* `Elementar.listeners : List<ElementarListener>` (ArrayList, created lazily) — symmetric "linked with" relation created by `PerformLigacao` (desenho/Elementar.java:740-805); contains other `Elementar`s only.
* `Elementar.criador : FormaElementar` — who created this element (Elementar.java:388).

#### 3.2.3 Per-class serialized instance fields

Non-`static`, non-`transient` instance fields, in source order (the stream orders them as described in 3.2.1). Line numbers are the declaration lines. `final` fields are included because they are serialized. Transient fields are omitted (they are listed in 3.2.7 for completeness).


#### `Diagrama` - `controlador/Diagrama.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `classesDoDiagrama` final | `Class[]` | `{} (empty)` | 92 |
| `baseRecuo` | `int` | `3` | 99 |
| `draging` | `boolean` | `false` | 100 |
| `pontoCor` | `Color` | `Color.BLACK` | 101 |
| `pontoCorMultSel` | `Color` | `Color.GREEN` | 102 |
| `infoDiagrama` | `FormaElementar` | `null` | 103 |
| `versaoA` | `String` | `Diagrama.VERSAO_A` | 107 |
| `versaoB` | `String` | `Diagrama.VERSAO_B` | 108 |
| `versaoC` | `String` | `Diagrama.VERSAO_C` | 109 |
| `tipo` | `TipoDeDiagrama` | `TipoDeDiagrama.tpConceitual` | 110 |
| `font` | `Font` |  | 114 |
| `foreColor` | `Color` | `Elementar.defaultColor` | 115 |
| `heigth` | `int` | `4096` | 116 |
| `width` | `int` | `4096` | 117 |
| `zoom` | `double` | `1.0` | 118 |
| `superAncorador` | `Ancorador` | `null` | 120 |
| `subItens` | `ArrayList<Elementar>` | `new ArrayList<>()` | 273 |
| `ListaDeItens` | `ArrayList<FormaElementar>` | `new ArrayList<>()` | 278 |
| `itensSelecionados` | `ArrayList<FormaElementar>` | `new ArrayList<>()` | 283 |
| `meusComandos` final | `ArrayList<String>` | `new ArrayList<>()` | 311 |
| `_tick` | `int` | `0` | 316 |
| `overDraw` | `FormaElementar` | `null` | 806 |
| `DiagramaDownPos` | `Point` | `new Point(0, 0)` | 910 |
| `isMouseDown` | `boolean` | `false` | 911 |
| `mudou` | `boolean` | `false` | 959 |
| `TotalID` | `int` | `0` | 963 |
| `ScrPosicao` | `Point` | `new Point(0, 0)` | 964 |
| `realce` | `boolean` | `false` | 2492 |
| `v300` final | `String` | `"3.0.0"` | 2563 |
| `v310` final | `String` | `"3.1.0"` | 2564 |

#### `GuardaPadraoBrM` - `controlador/apoios/GuardaPadraoBrM.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `versao` | `String` | `"1.0.0"` | 27 |
| `versaoDiagrama` | `String` | `null` | 28 |
| `data` | `String` | `"13-02-2012"` | 29 |
| `autor` | `String` | `"Carlos Henrique Cândido"` | 30 |
| `Tag` | `String` | `""` | 34 |
| `diagrama` | `byte[]` |  | 35 |

#### `InfoDiagrama` - `controlador/apoios/InfoDiagrama.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `autores` | `String` | `""` | 119 |
| `realDiagramaUniversalUnicID` | `String` | `""` | 141 |
| `diagramaUniversalUnicID` | `String` |  | 147 |
| `alinhamento_v` | `int` | `50` | 170 |
| `alinhamento_h` | `int` | `60` | 170 |

#### `Ancorador` - `desenho/Ancorador.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `Regiao` | `Shape` | `null` | 143 |
| `areas` final | `ArrayList<Rectangle>` | `new ArrayList<>()` | 208 |
| `ancorasCode` | `ArrayList<Integer>` | `null` | 294 |

#### `Elementar` - `desenho/Elementar.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `master` | `Diagrama` |  | 33 |
| `visible` | `boolean` | `true` | 34 |
| `font` | `Font` |  | 35 |
| `backColor` | `Color` | `Color.LIGHT_GRAY` | 36 |
| `left` | `int` | `0` | 37 |
| `top` | `int` | `0` | 38 |
| `width` | `int` | `20` | 39 |
| `height` | `int` | `20` | 40 |
| `size` | `Dimension` | `new Dimension(20, 20)` | 41 |
| `foreColor` | `Color` | `Elementar.defaultColor` | 43 |
| `cursor` | `Cursor` | `Cursor.getDefaultCursor()` | 44 |
| `clientRectangle` | `Rectangle` | `new Rectangle(0, 0, 20, 20)` | 45 |
| `stopRaize` | `boolean` | `false` | 50 |
| `canPaint` | `boolean` | `true` | 51 |
| `canBeDeleted` | `boolean` | `true` | 57 |
| `criador` | `FormaElementar` |  | 388 |
| `listeners` | `List<ElementarListener>` |  | 740 |
| `destruido` | `boolean` | `false` | 817 |
| `disabledColor` | `Color` | `new Color(221, 221, 221)` | 851 |
| `disablePainted` | `boolean` | `false` | 856 |

#### `FormaElementar` - `desenho/FormaElementar.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `subItens` | `List<Elementar>` | `null` | 67 |
| `selecionado` | `boolean` | `false` | 70 |
| `PontosIsHide` | `boolean` | `false` | 71 |
| `Selecionavel` | `boolean` | `true` | 72 |
| `ID` | `int` | `-1` | 73 |
| `raiseMuda` | `boolean` | `true` | 74 |
| `AceitaAjusteAutmatico` | `boolean` | `true` | 79 |
| `ancorado` | `boolean` | `false` | 144 |
| `distSelecao` final | `int` | `2` | 219 |
| `propriedadesAdicinais` | `ArrayList<InspectorProperty>` | `null` | 427 |
| `snDisablePainted` | `boolean` | `false` | 478 |

#### `PontoElementar` - `desenho/PontoElementar.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `recuo` | `int` |  | 33 |
| `isHide` | `boolean` | `false` | 50 |
| `inidown` | `Point` | `new Point(0, 0)` | 101 |

#### `Desenhador` - `desenho/formas/Desenhador.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `TIPOSETA` final | `int` | `0` | 47 |
| `TIPOIMG` final | `int` | `1` | 48 |
| `TIPODEZ` final | `int` | `2` | 49 |
| `tipo` | `int` | `1` | 50 |
| `alfa` | `float` | `1f` | 53 |
| `imgName` | `String` | `""` | 54 |
| `anguloSeta` | `int` | `0` | 144 |
| `setaPontaDireita` | `boolean` | `true` | 145 |
| `setaPontaEsquerda` | `boolean` | `true` | 146 |
| `setaLargura` | `int` | `2` | 147 |
| `desvioX` | `int` | `0` | 148 |
| `desvioY` | `int` | `0` | 149 |
| `setaCor` | `Color` | `Color.BLACK` | 150 |
| `simplesDezenho` | `boolean` | `true` | 400 |
| `byteImage` | `byte[]` | `null` | 481 |
| `Itens` | `ArrayList<baseDrawerItem>` | `new ArrayList<>()` | 614 |

#### `DimensionadorArea` - `desenho/formas/DimensionadorArea.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `regiao` final | `FormaArea` |  | 34 |
| `isHide` | `boolean` | `false` | 36 |
| `inidown` | `Point` | `new Point(0, 0)` | 62 |
| `down` | `Point` | `new Point(0, 0)` | 119 |
| `isMouseDown` | `boolean` | `false` | 120 |
| `AllwaysHide` | `boolean` | `false` | 121 |
| `largura` | `int` | `10` | 129 |
| `texto` | `String` | `""` | 142 |

#### `Forma` - `desenho/formas/Forma.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `Pontos` | `PontoElementar[]` |  | 66 |
| `Texto` | `String` | `""` | 90 |
| `TextoFormatado` | `DesenhadorDeTexto` |  | 100 |
| `observacao` | `String` | `""` | 126 |
| `textoAdicional` | `String` | `""` | 127 |
| `needRecalPts` | `boolean` | `true` | 514 |
| `pontoPosi4` | `Point` |  | 515 |
| `pontoPosi5` | `Point` |  | 515 |
| `pontoPosi6` | `Point` |  | 515 |
| `pontoPosi7` | `Point` |  | 515 |
| `pontoPosi0` | `Point` |  | 516 |
| `pontoPosi1` | `Point` |  | 516 |
| `pontoPosi2` | `Point` |  | 516 |
| `pontoPosi3` | `Point` |  | 516 |
| `principal` | `Forma` | `null` | 751 |
| `nodic` | `boolean` | `true` | 812 |
| `editFonte` | `boolean` | `true` | 817 |
| `CONST_ORG_DIAG` final | `int` | `70` | 863 |
| `showOrgDiag` | `boolean` | `false` | 946 |
| `INI_ORGDIAG` | `int` | `0` | 1091 |

#### `FormaArea` - `desenho/formas/FormaArea.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `regioes` | `ArrayList<DimensionadorArea>` | `new ArrayList<>()` | 67 |
| `dashed` | `boolean` | `false` | 208 |
| `gradiente` | `boolean` | `true` | 210 |
| `gradienteEndColor` | `Color` | `Color.white` | 211 |
| `gradienteStartColor` | `Color` | `Color.LIGHT_GRAY` | 212 |
| `gdirecao` | `int` | `HORIZONTAL` | 243 |
| `alfa` | `float` | `0.4f` | 245 |
| `areaDefault` | `String` | `""` | 337 |
| `autoCapture` | `boolean` | `true` | 529 |
| `moverSubs` | `boolean` | `true` | 598 |

#### `FormaLosangular` - `desenho/formas/FormaLosangular.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `SubPointos` | `Point[]` | `null` | 56 |

#### `FormaNaoRetangularBase` - `desenho/formas/FormaNaoRetangularBase.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `Regiao` | `Shape` | `null` | 56 |
| `Tipo` | `TipoDePontos` | `TipoDePontos.tp4Pontos` | 100 |
| `direcao` | `Direcao` | `Direcao.Up` | 113 |

#### `FormaNaoRetangularDisformeBase` - `desenho/formas/FormaNaoRetangularDisformeBase.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `reposicionePonto` | `Point[]` | `{(0,0)x4}` | 45 |
| `ptsToMove` | `int[]` | `{-1,-1,-1,-1}` | 52 |
| `mudarParaTextoLongo` | `boolean` | `true` | 100 |

#### `FormaTextoBase` - `desenho/formas/FormaTextoBase.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `Alinhamento` | `AlinhamentoTexto` | `AlinhamentoTexto.alCentro` | 33 |
| `centrarVertical` | `boolean` | `false` | 35 |
| `simplesDezenho` | `boolean` | `true` | 106 |

#### `FormaTriangular` - `desenho/formas/FormaTriangular.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `PontosDoTriangulo` | `Point[]` | `null` | 66 |
| `toPaintTxt` | `String` | `""` | 250 |

#### `ItemDeLegenda` - `desenho/formas/Legenda.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `tag` | `int` | `0` | 145 |
| `texto` | `String` |  | 146 |
| `cor` | `Color` |  | 147 |
| `selecionada` | `boolean` | `false` | 165 |

#### `Legenda` - `desenho/formas/Legenda.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `Itens` final | `ArrayList<ItemDeLegenda>` | `new ArrayList<>()` | 178 |
| `BorderColor` | `Color` | `Color.LIGHT_GRAY` | 201 |
| `tipo` | `TipoLegenda` | `TipoLegenda.tpCores` | 232 |
| `altura` | `int` | `22` | 254 |
| `alturaTitulo` | `int` | `22` | 255 |

#### `PontoDeForma` - `desenho/formas/PontoDeForma.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `posicao` | `int` | `-1` | 25 |
| `down` | `Point` | `new Point(0, 0)` | 76 |
| `isMouseDown` | `boolean` | `false` | 78 |
| `AllwaysHide` | `boolean` | `false` | 79 |

#### `Linha` - `desenho/linhas/Linha.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `largura` | `float` | `1f` | 28 |
| `fator_largura` | `float` | `1f` | 29 |
| `larguraBase` final | `float` | `1f` | 30 |
| `Pontos` | `ArrayList<PontoDeLinha>` | `new ArrayList<>()` | 35 |
| `PontosParaDesenho` | `Point[]` | `null` | 40 |
| `pontosParaDesenhoX` | `int[]` | `null` | 41 |
| `pontosParaDesenhoY` | `int[]` | `null` | 42 |
| `dashed` | `boolean` | `false` | 156 |

#### `PontoDeLinha` - `desenho/linhas/PontoDeLinha.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `IsTopOrBotton` | `boolean` |  | 41 |
| `posicao` | `int` | `-1` | 42 |
| `em` | `Forma` | `null` | 89 |
| `linhaDona` | `Linha` |  | 110 |
| `overDraw` | `Forma` | `null` | 195 |
| `lado` | `int` | `0` | 402 |
| `entrou` | `boolean` | `false` | 504 |

#### `SuperLinha` - `desenho/linhas/SuperLinha.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `inteligente` | `boolean` | `false` | 37 |
| `showConfigSeta` | `boolean` | `true` | 43 |
| `tag` | `PreTexto` | `null` | 894 |
| `temSetaPontaA` | `boolean` | `false` | 979 |
| `temSetaPontaB` | `boolean` | `false` | 992 |
| `setaLargura` | `int` | `10` | 1005 |
| `SetaA` | `Shape` | `null` | 1044 |
| `SetaB` | `Shape` | `null` | 1045 |
| `setaAberta` | `boolean` | `true` | 1047 |

#### `PreAtributo` - `desenho/preAnyDiagrama/PreAtributo.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `autosize` | `boolean` | `true` | 174 |
| `identificador` | `boolean` | `false` | 175 |
| `opcional` | `boolean` | `false` | 176 |

#### `PreCardinalidade` - `desenho/preAnyDiagrama/PreCardinalidade.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `papel` | `String` | `""` | 81 |
| `Card` | `TiposCard` | `TiposCard.C0N` | 99 |
| `TamanhoAutmatico` | `boolean` | `true` | 204 |
| `MovimentacaoManual` | `boolean` | `false` | 205 |
| `Fixo` | `PontoDeLinha` | `null` | 275 |
| `ligadoA` | `Linha` | `null` | 285 |

#### `PreEntidade` - `desenho/preAnyDiagrama/PreEntidade.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `CONST_DO_ORGATTR` final | `int` | `123` | 73 |
| `mudouAtributos` | `boolean` | `false` | 135 |
| `COMM_EDT_ATTR` final | `String` | `(string const)` | 137 |
| `EDITOR_ATTR` final | `int` | `250317` | 139 |
| `atributosOcultos` | `String` | `""` | 257 |
| `CODE_EDT_ATR` final | `int` | `4` | 270 |

#### `PreEntidadeAssociativa` - `desenho/preAnyDiagrama/PreEntidadeAssociativa.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `interno` | `PreRelacionamento` |  | 41 |

#### `PreEspecializacao` - `desenho/preAnyDiagrama/PreEspecializacao.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `ocupados` | `PontoDeLinha[]` | `{null,null,null}` | 40 |
| `parcial` | `boolean` | `false` | 162 |
| `paintParcial` | `boolean` | `false` | 163 |

#### `PreLigacao` - `desenho/preAnyDiagrama/PreLigacao.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `Card` | `PreCardinalidade` |  | 51 |

#### `PreLigacaoSetaComApenso` - `desenho/preAnyDiagrama/PreLigacaoSetaComApenso.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `texto` | `PreTextoApenso` | `null` | 61 |

#### `PreRelacionamento` - `desenho/preAnyDiagrama/PreRelacionamento.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `CONST_DO_ORGATTR` final | `int` | `123` | 97 |
| `mudouAtributos` | `boolean` | `false` | 99 |

#### `PreTexto` - `desenho/preAnyDiagrama/PreTexto.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `autosize` | `boolean` | `false` | 30 |
| `Tipo` | `TipoTexto` | `TipoTexto.tpNota` | 55 |
| `sombra` | `boolean` | `true` | 60 |
| `corSombra` | `Color` | `new Color(51, 51, 51)` | 89 |
| `gradiente` | `boolean` | `false` | 101 |
| `gradienteEndColor` | `Color` | `new Color(204, 204, 204, 255)` | 102 |
| `gradienteStartColor` | `Color` | `Color.BLACK` | 103 |
| `gradientePinteDetalhe` | `boolean` | `true` | 104 |
| `gradienteCorDetalhe` | `Color` | `new Color(102, 102, 102)` | 123 |
| `roundRectSize` final | `int` | `6 * distSelecao` | 310 |
| `gdirecao` | `int` | `VERTICAL` | 311 |
| `titulo` | `String` | `""` | 312 |
| `paintTitulo` | `boolean` | `false` | 313 |
| `alfa` | `float` | `0.8f` | 315 |

#### `PreTextoApenso` - `desenho/preAnyDiagrama/PreTextoApenso.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `MovimentacaoManual` | `boolean` | `false` | 78 |
| `LinhaMestre` | `PreLigacaoSetaComApenso` | `null` | 111 |

#### `baseDrawer` - `desenho/preDiagrama/baseDrawer.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `mostrarTextoRegua` | `boolean` | `true` | 47 |
| `margem` | `int` | `24` | 61 |
| `largTraco` final | `int` | `4` | 138 |
| `corRegua` | `Color` | `new Color(0, 204, 204)` | 139 |
| `unidadeMedida` | `String` | `""` | 402 |
| `proporcaoQtdPixel` | `int` | `1` | 416 |
| `proporcaoMedida` | `int` | `1` | 433 |
| `metricaLeft` | `boolean` | `true` | 450 |
| `metricaTop` | `boolean` | `true` | 464 |
| `metricaDown` | `boolean` | `true` | 478 |
| `metricaRigth` | `boolean` | `true` | 492 |
| `Itens` | `ArrayList<baseDrawerItem>` | `new ArrayList<>()` | 556 |

#### `baseDrawerFromForma` - `desenho/preDiagrama/baseDrawerFromForma.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `margemTitulo` | `int` | `10` | 39 |
| `L` | `int` | `0` | 50 |
| `T` | `int` | `0` | 50 |
| `W` | `int` | `0` | 50 |
| `H` | `int` | `0` | 50 |
| `blankPaint` | `boolean` | `false` | 61 |
| `pintarBorda` | `boolean` | `true` | 63 |
| `gradiente` | `boolean` | `false` | 125 |
| `VERTICAL` final | `int` | `0` | 126 |
| `HORIZONTAL` final | `int` | `1` | 127 |
| `gdirecao` | `int` | `VERTICAL` | 128 |
| `gradienteEndColor` | `Color` | `new Color(204, 204, 204, 255)` | 129 |
| `gradienteStartColor` | `Color` | `new Color(0, 0, 0, 255)` | 130 |
| `roundrect` | `int` | `22` | 131 |
| `delimite` | `boolean` | `true` | 132 |
| `alfa` | `float` | `0.5f` | 133 |
| `alteraForma` | `boolean` | `false` | 134 |
| `corBorda` | `Color` | `Color.BLACK` | 135 |

#### `baseDrawerItem` - `desenho/preDiagrama/baseDrawerItem.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `dono` final | `iBaseDrawer` |  | 42 |
| `cor` | `Color` | `Color.BLACK` | 274 |
| `invertido` | `boolean` | `false` | 275 |
| `path` | `String` | `(string const)` | 276 |
| `fill` | `boolean` | `true` | 277 |
| `recivePaint` | `boolean` | `false` | 278 |
| `retangulo` | `String` | `(string const)` | 279 |
| `curva` | `String` | `(string const)` | 280 |
| `elipse` | `String` | `(string const)` | 281 |
| `arco` | `String` | `(string const)` | 282 |
| `posiImagem` | `String` | `(string const)` | 283 |
| `byteImage` | `byte[]` | `null` | 320 |
| `tipo` | `tipoDrawer` | `tipoDrawer.tpRetangulo` | 431 |
| `left` | `int` | `0` | 433 |
| `top` | `int` | `0` | 434 |
| `width` | `int` | `50` | 435 |
| `height` | `int` | `50` | 436 |
| `gradiente` | `boolean` | `false` | 437 |
| `gradienteEndColor` | `Color` | `new Color(204, 204, 204, 255)` | 438 |
| `gradienteStartColor` | `Color` | `Color.BLACK` | 439 |
| `vertical` | `boolean` | `VERTICAL` | 440 |
| `direcaogradiente` | `int` | `PreTexto.VERTICAL` | 441 |
| `disabledColor` | `Color` | `new Color(221, 221, 221)` | 740 |
| `disablePainted` | `boolean` | `false` | 745 |

#### `Atributo` - `diagramas/conceitual/Atributo.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `cardMaxima` | `int` | `-1` | 177 |
| `multivalorado` | `boolean` | `false` | 178 |
| `tipoAtributo` | `String` | `""` | 179 |
| `cardMinima` | `int` | `1` | 180 |
| `CONST_DO_ORGATTR` final | `int` | `123` | 255 |

#### `DiagramaConceitual` - `diagramas/conceitual/DiagramaConceitual.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `classesDoDiagrama` final | `Class[]` | `11 classes` | 62 |
| `COMM_CONV` final | `String` | `(string const)` | 73 |
| `COMM_EDT_ATTR` final | `String` | `(string const)` | 74 |
| `ATAG` final | `int` | `85` | 109 |
| `EDITOR_ATTR` final | `int` | `250317` | 110 |

#### `Texto` - `diagramas/conceitual/Texto.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `MovimentacaoManual` | `boolean` | `false` | 181 |
| `LinhaMestre` | `SuperLinha` | `null` | 205 |

#### `DiagramaEap` - `diagramas/eap/DiagramaEap.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `classesDoDiagrama` final | `Class[]` | `6 classes` | 42 |
| `COMM_CLI` final | `String` | `"xxx"` | 152 |
| `ATAG` final | `int` | `95` | 175 |

#### `EapBarraLigacao` - `diagramas/eap/EapBarraLigacao.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `LARG_ALT` final | `int` | `10` | 45 |
| `VERTICAL` final | `int` | `0` | 46 |
| `HORIZONTAL` final | `int` | `1` | 47 |
| `HCENTRO` final | `int` | `0` | 48 |
| `HESQUERDA` final | `int` | `1` | 49 |
| `HDIREITA` final | `int` | `2` | 50 |
| `direcao` | `int` | `HORIZONTAL` | 52 |
| `posicao` | `int` | `HCENTRO` | 53 |
| `CONST_ORG_FULL` final | `int` | `060316` | 140 |
| `distancia` | `int` | `LARG_ALT` | 224 |

#### `FluxDocumento` - `diagramas/fluxo/FluxDocumento.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `ptToMove` final | `int` | `3` | 54 |

#### `FluxTexto` - `diagramas/fluxo/FluxTexto.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `positivo` | `boolean` | `true` | 68 |

#### `FluxVDocumentos` - `diagramas/fluxo/FluxVDocumentos.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `ptToMove` final | `int` | `3` | 79 |

#### `LivreBase` - `diagramas/livre/LivreBase.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `tipoDesenho` | `TipoDraw` | `TipoDraw.tpRetangulo` | 53 |
| `dashed` | `boolean` | `false` | 112 |
| `noNewProperty` | `boolean` | `false` | 344 |
| `gradiente` | `boolean` | `true` | 378 |
| `gradienteEndColor` | `Color` | `Color.WHITE` | 379 |
| `gradienteStartColor` | `Color` | `Color.BLACK` | 380 |
| `gdirecao` | `int` | `VERTICAL` | 411 |
| `alfa` | `float` | `0.8f` | 413 |

#### `LivreTriangulo` - `diagramas/livre/LivreTriangulo.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `dashed` | `boolean` | `false` | 182 |
| `gradiente` | `boolean` | `true` | 185 |
| `gradienteEndColor` | `Color` | `new Color(204, 204, 204, 255)` | 186 |
| `gradienteStartColor` | `Color` | `Color.BLACK` | 187 |
| `gdirecao` | `int` | `VERTICAL` | 218 |
| `alfa` | `float` | `0.8f` | 220 |

#### `Campo` - `diagramas/logico/Campo.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `tabela` final | `Tabela` |  | 32 |
| `area` | `Rectangle` | `null` | 43 |
| `texto` | `String` | `""` | 118 |
| `tipo` | `String` | `""` | 236 |
| `complemento` | `String` | `""` | 237 |
| `observacao` | `String` | `""` | 238 |
| `dicionario` | `String` | `""` | 239 |
| `separador` | `boolean` | `false` | 240 |
| `key` | `boolean` | `false` | 241 |
| `fkey` | `boolean` | `false` | 242 |
| `selecionado` | `boolean` | `false` | 243 |
| `Unique` | `boolean` | `false` | 248 |
| `DESCE_CAMPO` final | `int` | `1` | 377 |
| `SOBE_CAMPO` final | `int` | `-1` | 378 |

#### `Constraint` - `diagramas/logico/Constraint.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `tabela` final | `Tabela` |  | 37 |
| `area` | `Rectangle` | `null` | 57 |
| `V_MOTIVO_OK` final | `int` | `0` | 213 |
| `V_MOTIVO_CONS_ORIGEM` final | `int` | `1` | 214 |
| `V_MOTIVO_QTD_CMP` final | `int` | `2` | 215 |
| `V_MOTIVO_TIPO` final | `int` | `3` | 216 |
| `V_MOTIVO_CAMPO_REP` final | `int` | `4` | 217 |
| `V_MOTIVO_NAO_LIGADO` final | `int` | `5` | 218 |
| `V_MOTIVO_KEY_AND_UNIQUE` final | `int` | `6` | 219 |
| `getMotivoValidade` | `String[]` | `null` | 221 |
| `motivoValidade` | `int` | `0` | 226 |
| `nomeada` | `boolean` | `false` | 310 |
| `nome` | `String` | `""` | 311 |
| `camposDeOrigem` final | `ArrayList<Campo>` | `new ArrayList<>()` | 313 |
| `camposDeDestino` final | `ArrayList<Campo>` | `new ArrayList<>()` | 314 |
| `tipo` | `CONSTRAINT_TIPO` | `CONSTRAINT_TIPO.tpPK` | 316 |
| `constraintOrigem` | `Constraint` | `null` | 318 |
| `observacao` | `String` | `""` | 539 |
| `dicionario` | `String` | `""` | 540 |
| `selecionado` | `boolean` | `false` | 541 |
| `validado` | `boolean` | `true` | 542 |
| `ligacao` | `LogicoLinha` | `null` | 544 |
| `DESCE_CONSTAN` final | `int` | `+110417` | 717 |
| `SOBE_CONSTAN` final | `int` | `-110417` | 718 |
| `ddlOnUpdate` | `String` | `""` | 843 |
| `ddlOnDelete` | `String` | `""` | 844 |

#### `DataBaseModel` - `diagramas/logico/DataBaseModel.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `reservedWords` | `ArrayList<String>` | `new ArrayList<>()` | 37 |
| `nome` | `String` | `""` | 39 |
| `versao` | `String` | `""` | 40 |
| `descricao` | `String` | `""` | 41 |
| `String> dataTypesToJava` | `HashMap<String,` | `new HashMap<>()` | 42 |
| `dataTypes` | `List<String>` | `null` | 60 |

#### `DiagramaLogico` - `diagramas/logico/DiagramaLogico.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `classesDoDiagrama` final | `Class[]` | `6 classes` | 56 |
| `CONS_DISTANCIA_LEFT` final | `int` | `160` | 250 |
| `CONS_DISTANCIA_TOP` final | `int` | `80` | 251 |
| `COMM_ORG` final | `String` | `(string const)` | 324 |
| `COMM_EDT_CMPS` final | `String` | `(string const)` | 325 |
| `COMM_EDT_CMPS_TP` final | `String` | `(string const)` | 326 |
| `COMM_COV_FISICO` final | `String` | `(string const)` | 327 |
| `ATAG` final | `int` | `86` | 383 |
| `EDITOR_CAMPOS` final | `int` | `200317` | 384 |
| `EDITOR_CAMPOS_TP` final | `int` | `180717` | 385 |
| `CONV_FISICO` final | `int` | `310317` | 386 |
| `dataModel` | `DataBaseModel` | `new DataBaseModel()` | 545 |
| `separatorSQL` | `String` | `";"` | 653 |
| `prefixo` | `String` | `""` | 670 |

#### `LogicoLinha` - `diagramas/logico/LogicoLinha.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `CardA` | `LogicoCardinalidade` |  | 59 |
| `CardB` | `LogicoCardinalidade` |  | 60 |
| `setaAutomatica` | `boolean` | `true` | 341 |

#### `Tabela` - `diagramas/logico/Tabela.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `Campos` | `ArrayList<Campo>` | `new ArrayList<>()` | 83 |
| `campoSelecionado` | `Campo` | `null` | 88 |
| `Constraints` | `ArrayList<Constraint>` | `new ArrayList<>()` | 116 |
| `constraintSelecionado` | `Constraint` | `null` | 121 |
| `COMM_EDT_CMPS` final | `String` | `(string const)` | 196 |
| `COMM_EDT_CMPS_TP` final | `String` | `(string const)` | 197 |
| `EDITOR_CAMPOS` final | `int` | `200317` | 198 |
| `EDITOR_CAMPOS_TP` final | `int` | `180717` | 199 |
| `PRINT_DDL` final | `int` | `310317` | 200 |
| `DESCE_CONSTAN` final | `int` | `110417` | 201 |
| `SOBE_CONSTAN` final | `int` | `-110417` | 202 |
| `DESCE_CAMPO` final | `int` | `1` | 203 |
| `SOBE_CAMPO` final | `int` | `-1` | 204 |
| `COMM_RI` final | `String` | `(string const)` | 206 |
| `COMM_RI_PK` final | `String` | `(string const)` | 207 |
| `COMM_RI_FK` final | `String` | `(string const)` | 208 |
| `COMM_RI_UN` final | `String` | `(string const)` | 209 |
| `cmpAltura` | `int` | `22` | 396 |
| `cmpAlturaPadrao` final | `int` | `22` | 398 |
| `showInPlain` | `boolean` | `false` | 400 |
| `showDDL` | `boolean` | `false` | 401 |
| `plainIR` | `boolean` | `true` | 432 |
| `DDL_PEGAR_TABELAS` final | `int` | `0` | 683 |
| `DDL_PEGAR_INTEGRIDADE` final | `int` | `1` | 684 |
| `DDL_PEGAR_TUDO` final | `int` | `2` | 685 |
| `DDL_PEGAR_INTEGRIDADE_PK_UN_NOMEADAS` final | `int` | `3` | 686 |
| `DDL_PEGAR_INTEGRIDADE_FK` final | `int` | `4` | 687 |
| `alturaDDL` | `int` | `0` | 772 |
| `altura` | `int` | `0` | 773 |
| `imgk` final | `String` | `(string const)` | 929 |
| `imgfk` final | `String` | `(string const)` | 930 |
| `imgkfk` final | `String` | `(string const)` | 931 |
| `imgunfk` final | `String` | `(string const)` | 932 |
| `imgun` final | `String` | `(string const)` | 933 |
| `piso` final | `int` | `(6 * distSelecao)` | 949 |
| `autosize` | `boolean` | `true` | 973 |
| `CODE_EDT_CMP` final | `int` | `3` | 1172 |
| `CODE_EDT_CMP_TP` final | `int` | `5` | 1173 |
| `CODE_DDL` final | `int` | `6` | 1174 |
| `CODE_SOBE` final | `int` | `7` | 1175 |
| `CODE_DESCE` final | `int` | `8` | 1176 |
| `CODE_DEL_CMP_CONST` final | `int` | `9` | 1177 |
| `mostrarConstraints` | `boolean` | `true` | 1440 |

#### `AjudaManager` - `helper/AjudaManager.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `mudou` | `boolean` | `false` | 86 |

#### `ParteAjuda` - `helper/ParteAjuda.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `links` final | `ArrayList<Integer>` | `new ArrayList<>()` | 44 |
| `ID` | `int` | `0` | 45 |
| `subs` | `ArrayList<ParteAjuda>` | `new ArrayList<>()` | 46 |
| `superior` | `ParteAjuda` | `null` | 47 |
| `html` | `String` | `""` | 48 |
| `master` | `AjudaManager` | `null` | 58 |

#### `GerenciadorPartes` - `partepronta/GerenciadorPartes.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `lista` final | `ArrayList<GerenciadorSubParte>` | `new ArrayList<>()` | 42 |
| `mudou` | `boolean` | `false` | 91 |

#### `GerenciadorSubParte` - `partepronta/GerenciadorSubParte.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `titulo` | `String` | `""` | 31 |
| `byteImage` | `byte[]` | `null` | 37 |
| `XMLCopiado` | `String` | `""` | 38 |
| `versaoDiagrama` | `String` | `""` | 39 |
| `tipoDeDiagrama` | `Diagrama.TipoDeDiagrama` | `Diagrama.TipoDeDiagrama.tpConceitual` | 40 |

#### `DesenhadorDeTexto` - `util/DesenhadorDeTexto.java`

| Field | Java type | Default | Line |
|---|---|---|---|
| `CentrarTextoHorizontal` | `boolean` | `false` | 38 |
| `CentrarTextoVertical` | `boolean` | `false` | 51 |
| `AlinharEsquerda` | `boolean` | `true` | 60 |
| `AlinharDireita` | `boolean` | `false` | 73 |
| `CorretorPosicao` | `Point` | `new Point(0, 0)` | 87 |
| `Texto` | `String` | `""` | 88 |
| `Textos` | `String[]` |  | 89 |
| `font` | `Font` |  | 106 |
| `LimitarAreaDePintura` | `boolean` | `true` | 117 |
| `MaxWidth` | `int` | `0` | 118 |
| `MaxHeigth` | `int` | `0` | 123 |



Diagram subclasses not shown above have no own fields except their `private final Class[] classesDoDiagrama` (DiagramaFluxo.java:47, 13 entries; DiagramaAtividade.java:42, 12 entries; DiagramaLivre.java:55, 19 entries). Exact contents of every `classesDoDiagrama` are in section 1.1.

Notes on specific fields:

* `Forma.principal : Forma` (Forma.java:751) — set on "parts" of a composite (e.g. the internal `Relacionamento` of an `EntidadeAssociativa` has `principal` = the associative entity). `EapBarraLigacao` declares its own *transient* `principal` (EapBarraLigacao.java:815) that shadows it.
* `Forma.Texto` is the main caption; `Forma.textoAdicional` is what XML calls `Dicionario`; `Forma.observacao` is free notes (Forma.java:90-127).
* `FormaElementar.ID : int` (FormaElementar.java:73) is the per-diagram element id; `Diagrama.TotalID` (Diagrama.java:963) is the id counter. The diagram's own id (`Diagrama.getID()`, :468) is `infoDiagrama.ID`.
* `FormaElementar.propriedadesAdicinais : ArrayList<InspectorProperty>` (FormaElementar.java:427) — `InspectorProperty` is **not** Serializable; the field is never assigned, so it is always `null` in the stream (if it were ever set, saving would throw).
* `Atributo.cardMinima/cardMaxima : int`, `-1` means "n" (Atributo.java:177-180, 187-203).
* `PreCardinalidade.Card : TiposCard` (PreCardinalidade.java:99), `papel` = role text (:81).
* `Desenhador.tipo : int` with `TIPOSETA=0`, `TIPOIMG=1`, `TIPODEZ=2` (Desenhador.java:47-50; the three are `final int` instance fields, so they are also in the stream).
* `baseDrawerItem` geometry is stored as **strings** (`path`, `retangulo`, `curva`, `elipse`, `arco`, `posiImagem`, baseDrawerItem.java:276-283) parsed at paint time by `controlador/apoios/ProcessadorExprSimples` (simple expressions over the owner's L/T/W/H); `left/top/width/height` ints (:433-436) are the item bounds.
* `Constraint.getMotivoValidade : String[]` (Constraint.java:221, filled in the constructor at :46-54) — the *localized* validation messages are persisted inside every constraint.
* `DataBaseModel.dataTypes : List<String>` (DataBaseModel.java:60, package-private, serialized) — `Collectors.toList()` result (an `ArrayList`) once computed, else `null`.

#### 3.2.4 JDK classes that appear in the stream

| JDK class | Where | Serialized form a parser must handle |
|---|---|---|
| `java.lang.String` | everywhere | `TC_STRING` / `TC_LONGSTRING`, **modified UTF-8** (non-ASCII text such as "Cândido", accented entity names; `\u0000` encoded as `C0 80`; supplementary chars as surrogate pairs). |
| `java.lang.Integer` (→ `java.lang.Number`) | `Ancorador.ancorasCode : ArrayList<Integer>` (Ancorador.java:294), `ParteAjuda.links` | field `value:int` |
| `java.lang.Enum` subclasses | 3.2.5 | `TC_ENUM` + classdesc (super `java.lang.Enum`) + constant-name string |
| `java.lang.Class` | `classesDoDiagrama` | `TC_CLASS` + classdesc; `[Ljava.lang.Class;` array |
| arrays | `[B` (images, nested streams), `[I` (`Linha.pontosParaDesenhoX/Y`, `FormaNaoRetangularDisformeBase.ptsToMove`, `Polygon.xpoints/ypoints`), `[F` (Color, unlikely), `[Ljava.lang.String;` (`DesenhadorDeTexto.Textos`, `Constraint.getMotivoValidade`), `[Ljava.awt.Point;` (`Linha.PontosParaDesenho`, `FormaLosangular.SubPointos`, `FormaTriangular.PontosDoTriangulo`, `reposicionePonto`), `[Ldesenho.PontoElementar;` (`Forma.Pontos`), `[Ldesenho.linhas.PontoDeLinha;` (`PreEspecializacao.ocupados`) | `TC_ARRAY` |
| `java.util.ArrayList` | all lists | **custom writeObject**: field `size:int`, then block data `int capacity(=size)`, then `size` objects, `TC_ENDBLOCKDATA` |
| `java.util.HashMap` | `DataBaseModel.dataTypesToJava : HashMap<String,String>` | **custom writeObject**: fields `loadFactor:float`, `threshold:int`; block `int buckets`, `int size`; then key/value object pairs |
| `java.util.Hashtable` | only possibly inside `Font.fRequestedAttributes` | custom writeObject: fields `loadFactor`, `threshold`; block `int capacity`, `int count`; pairs |
| `java.awt.Color` | `Elementar.backColor/foreColor/disabledColor`, many gradient/border colors, `Legenda$ItemDeLegenda.cor`, `Diagrama.pontoCor/pontoCorMultSel/foreColor` | fields `value:int` (ARGB, `0xAARRGGBB`), `falpha:float`, `frgbvalue:[F`, `fvalue:[F`, `cs:ColorSpace`. All colors are created via `new Color(r,g,b[,a])`, `Color.X` constants or `Utilidades.StringToColor` (util/Utilidades.java:29-36), so `frgbvalue/fvalue/cs` are expected `null`; only `value` matters. |
| `java.awt.Font` | `Elementar.font`, `Diagrama.font`, `DesenhadorDeTexto.font` | has **writeObject/readObject** (flag `SC_WRITE_METHOD`, terminated by `TC_ENDBLOCKDATA`); fields `fontSerializedDataVersion:int`, `pointSize:float`, `size:int`, `style:int`, `fRequestedAttributes:Hashtable`, `name:String`. Fonts are always built with `new Font(name, style, size)` (`Elementar.CloneFont`, Elementar.java:489-491; `XMLGenerate.getValorFonte`, util/XMLGenerate.java:236-245; `JFontChooser.getSelectedFont`, util/JFontChooser.java:322-327) and `deriveFont` is only called on temporary copies (baseDrawer.java:285-286, baseDrawerItem.java:653-654), so `fRequestedAttributes` should be `null`; a robust parser should still accept a `Hashtable` of `java.awt.font.TextAttribute` (`readResolve` by `name`) → value. `style`: 0 plain, 1 bold, 2 italic, 3 bold+italic. |
| `java.awt.Point` | many | fields `x:int`, `y:int` |
| `java.awt.Dimension` | `Elementar.size` | fields `width:int`, `height:int` |
| `java.awt.Rectangle` | `Elementar.clientRectangle`, `Campo.area`, `Constraint.area`, `Ancorador.areas`, `Ancorador.Regiao`, `Polygon.bounds`, `FormaNaoRetangularBase.Regiao` (default `Forma.getArea()` returns `Rectangle`, Forma.java:498) | fields `x,y,width,height:int` (super `java.awt.geom.Rectangle2D`/`RectangularShape` have no serial fields) |
| `java.awt.Cursor` | `Elementar.cursor` (Elementar.java:44; set to `HAND_CURSOR`, resize cursors, etc.) | fields `type:int`, `name:String` (pure UI state; ignore) |
| `java.awt.Polygon` | `Regiao` of `FormaLosangular`, `FormaTriangular`, `FluxDecisao`, `LivreBase` (losango) | fields `npoints:int`, `xpoints:[I`, `ypoints:[I`, `bounds:Rectangle` (may be null) |
| `java.awt.geom.Ellipse2D$Float` | `Regiao` of `FormaCircular`, `FluxConector`, `LivreBase`, `LivreJuncao` | fields `x,y,width,height:float` |
| `java.awt.geom.RoundRectangle2D$Float` | `Regiao` of `EstadoAtividade`, `FluxIniFim`, `FluxProcesso`, `LivreBase` | fields `x,y,width,height,arcwidth,archeight:float` |
| `java.awt.geom.Rectangle2D$Float` | `Regiao` of `LivreBase` (retângulo) | fields `x,y,width,height:float` |
| `java.awt.geom.GeneralPath` (→ `Path2D$Float` → `Path2D`) | `Regiao` of `FluxDocumento`, `FluxNota`, `FluxVDocumentos`, `LivreBase` (doc/nota/vários/comentário) | **custom writeObject** in `Path2D$Float` (no serial fields; everything in block data): byte `0x30` (float storage), `int numTypes`, `int numCoords`, byte `windingRule`, then per segment a type byte (`0x40` MOVETO, `0x41` LINETO, `0x42` QUADTO, `0x43` CUBICTO, `0x60` CLOSE) followed by 1/1/2/3/0 float pairs, terminated by byte `0x61`; then `TC_ENDBLOCKDATA`. (Constants from JDK 8 `Path2D.java`; verify against the JDK used.) |
| `java.awt.geom.Path2D$Double` | `SuperLinha.SetaA/SetaB` (arrow heads, result of `AffineTransform.createTransformedShape`, SuperLinha.java:1113-1145) | same as above with storage byte `0x31` and segment bytes `0x50..0x53` + doubles |

All the `Shape`-typed fields (`Regiao`, `SetaA`, `SetaB`) are derived caches recomputed on paint (`getRegiao()` lazily rebuilds when `null`; `DestruaRegiao`/`setRegiao(null)` on resize, FormaNaoRetangularBase.java:62-80) — the port must be able to *skip* them but never needs their values.

No `javax.swing.*` class is reachable from the graph: `Diagrama.master` (the `Editor` JPanel) is transient, colors/fonts are plain `java.awt` instances (no `ColorUIResource`/`FontUIResource`, because fonts are cloned with `new Font` and the editor background is `Color.WHITE`, controlador/QuadroDeEdicao.java:35).

#### 3.2.5 Enums in the stream

| Enum (binary name) | Constants (ordinal order) | Source |
|---|---|---|
| `controlador.Diagrama$TipoDeDiagrama` | `tpConceitual, tpLogico, tpFluxo, tpAtividade, tpEap, tpLivre` | controlador/Diagrama.java:501-503 |
| `desenho.formas.FormaNaoRetangularBase$TipoDePontos` | `tp4Pontos, tp3Pontos, tp2Pontos` | FormaNaoRetangularBase.java:83-88 |
| `desenho.formas.FormaNaoRetangularBase$Direcao` | `Up, Right, Down, Left, Horizontal, Vertical` | :90-98 |
| `desenho.formas.FormaTextoBase$AlinhamentoTexto` | `alCentro, alEsquerda, alDireita` | FormaTextoBase.java:29-31 |
| `desenho.formas.Legenda$TipoLegenda` | `tpCores, tpLinhas, tpObjetos` | Legenda.java:227-230 |
| `desenho.preAnyDiagrama.PreCardinalidade$TiposCard` | `C11, C01, C1N, C0N` → "(1,1)", "(0,1)", "(1,n)", "(0,n)" | PreCardinalidade.java:95-98, 120-140 |
| `desenho.preAnyDiagrama.PreTexto$TipoTexto` | `tpEmBranco, tpNota, tpRetangulo, tpRetanguloArred` | PreTexto.java:51-54 |
| `desenho.preDiagrama.baseDrawerItem$tipoDrawer` | `tpRetangulo, tpElipse, tpCurva, tpArco, tpPath, tpImagem, tpMedida` | baseDrawerItem.java:237-240 |
| `diagramas.livre.LivreBase$TipoDraw` | `tpTexto, tpRetangulo, tpRetanguloArred, tpCirculo, tpLosango, tpDocSimples, tpNota, tpVariosDocumentos, tpComentario` | LivreBase.java:48-51 |
| `diagramas.logico.Constraint$CONSTRAINT_TIPO` | `tpPK, tpUNIQUE, tpFK` | Constraint.java:305-307 |

(The XML format stores the same enums by **ordinal**, so the order above is part of the XML contract too.)

#### 3.2.6 Versioning / compatibility notes

* Current version constants: `VERSAO_A="3"`, `VERSAO_B="2"`, `VERSAO_C="0"` (Diagrama.java:104-106); known older ones `"3.0.0"`, `"3.1.0"` (:2563-2564). README/commit log mention 3.31 / 3.3.2 builds but the constants say 3.2.0.
* Because there are no `readObject` hooks, any field added after a file was written comes back as Java default (`null`/0/false), **not** its initializer. Known case: `DiagramaLogico.prefixo` (3.2, patched in `OnAfterLoad`). The `Constraint`/`DataBaseModel` serialVersionUIDs (`2017041120493765643`, `2017041613233765643`) and `Campo` (`2099779589753765643`) look like dates (April 2017), suggesting the logical model was reworked then; files predating that may contain different `Campo` field sets. A Rust reader must treat all fields as optional with sensible defaults (e.g. `Constraint.ddlOnUpdate` = "", `Tabela.mostrarConstraints` = true, `DiagramaLogico.separatorSQL` = ";").
* A class that no longer exists (or renamed) makes Java's `readObject` fail → `getDiagrama()` returns `null` → `LoadFromFile` NPEs and logs `ERROR_DIAGRAMA_LOAD_FILE_BRM` (Diagrama.java:1948-1950). A Rust reader can do better by skipping unknown classes generically.

#### 3.2.7 Transient (not persisted) fields, for reference

`Diagrama`: `master` (Editor), `nome`, `Arquivo`, `TreeNavegacao`, `elementarSobMouse`, `IsStopEvents`, `isCarregando`, `isLoadCreate`, `comando`, `cliq1/cliq2` (Diagrama.java:98,111,112,384,894,956-958,1439,1505). `InfoDiagrama.diagramaOldUniversalUnicID` (:156). `Ancorador.overRNow` (:275). `FormaElementar.down/inidown/isMouseDown` (:314-321). `Forma.overMe/dragging/jaSel/z` (:75,270,302,476). `FormaArea.alturaTexto/z` (:103,323). `FormaTriangular.z` (:252). `Legenda$ItemDeLegenda.Area` (:175). `Linha.FormasALigar/jaSel/dragging` (:333,435,487). `PontoDeLinha.down/isMouseDown/dragging` (:54,55,172). `PreAtributo.z`, `PreCardinalidade.z`, `PreEntidade.lastL1/lastL3`, `PreEntidadeAssociativa.z`, `PreRelacionamento.lastL1/lastL3`, `PreTexto.fonteH`, `PreTextoApenso.z`, `TextoAtividade.z`, `LivreSuperTexto.z`, `LivreJuncao.isover`. `Desenhador.imgSeta/imagem/imgres` and `baseDrawerItem.imgres/imagem/outroPintor` (decoded images; the PNG bytes in `byteImage` are persisted). `Campo.roqued`, `Constraint.roqued/novalide`, `DiagramaLogico.organizou`, `Tabela.ddl_desenhador/needRecalc/constraintRoqued`, `DesenhadorDeTexto.lbmTexto`, `EapBarraLigacao.principal`.

### 3.3 XML format

#### 3.3.1 Document / root

Written by `XMLGenerate.GeraXMLtoSaveFrom(diagrama, apenasSelecao)` (util/XMLGenerate.java:74-111) through a JAXP `Transformer` with `INDENT=yes` (default output: `<?xml version="1.0" encoding="UTF-8" standalone="no"?>`). The file is then written with `new BufferedWriter(new FileWriter(fileName))` (Diagrama.java:2207) — i.e. in the **platform default charset** (cp1252 on Windows) while the prolog claims UTF-8. Non-ASCII text in XML files saved on Windows is therefore mis-encoded; a Rust reader should try UTF-8 and fall back to Windows-1252/ISO-8859-1 when invalid.

```xml
<DIAGRAMA TIPO="tpConceitual" ID="<infoDiagrama.ID>" UniversalUnicID="A3-1F-..."  [FIRST_SEL="<id>" — clipboard only]>
  <InfoDiagrama ID="..."> ... </InfoDiagrama>
  <Entidade ID="1"> ... </Entidade>
  <Ligacao ID="7"> ... </Ligacao>
  ...
</DIAGRAMA>
```

* Root tag `DIAGRAMA` (`Diagrama.nodePrincipal`, Diagrama.java:1879). `TIPO` = `TipoDeDiagrama.name()`; on load `Diagrama.GetTipoOnXml` (:1881-1891) picks the diagram class from it (`master.Novo(tp)`).
* Children = one element per item of `Diagrama.ListaDeItens` (or of the selection when copying), in list order, **skipping** items whose `getIsLoadedFromXML()` is false (`XMLGenerate.CarregueItens`, :122-136): `PreCardinalidade` (both `Cardinalidade` and `LogicoCardinalidade`, PreCardinalidade.java:324-326) and `PreTextoApenso` (`FluxTexto`, `TextoAtividade`, `LivreTextoApenso`, PreTextoApenso.java:195-197) — these are nested inside their owning line instead.
* Element tag = `obj.getClass().getSimpleName()` (`Editor.getClassTexto`, Editor.java:1336-1338; `FormaElementar.ToXlm`, FormaElementar.java:486-494). Attribute `ID` (`ToXmlAtributos`, :556-558) is the only attribute on element nodes.
* On load (`Diagrama.runCriadorFromXml`, Diagrama.java:2110-2133) the tag is matched by **`String.hashCode()`** against `InfoDiagrama` and the simple names in the diagram's `classesDoDiagrama`; the class is instantiated reflectively via its `(Diagrama)` constructor (`ReflectionObj`, :2092-2108). Unknown tags are logged and skipped. Whitespace-only text nodes are stripped first with XPath (:1999-2010).
* Load is two-pass: pass 1 creates each object and calls `LoadFromXML(element, colando)`, building `HashMap<Element, FormaElementar> link`; `OnLoadingXMLitem` lets `DiagramaConceitual` also register the nested internal `Relacionamento` element of an `EntidadeAssociativa` (DiagramaConceitual.java:626-638). Pass 2 calls `CommitXML(element, link)` on every object to resolve references (Diagrama.java:2045-2049). `TotalID` = max ID read (not when pasting).
* When **pasting** (`colando=true`), IDs from the XML are *not* applied (new IDs are allocated), but references still resolve through the element map, and `InfoDiagrama` is not reloaded.

#### 3.3.2 Value encodings (util/XMLGenerate.java)

| Helper | Output | Lines |
|---|---|---|
| `ValorInteger(prop, v)` | `<prop Valor="123"/>` | 138-142 |
| `ValorBoolean` | `<prop Valor="true"/>` | 157-161 |
| `ValorString` | `<prop Valor="text"/>` (attribute; single-line values) | 178-182 |
| `ValorText` | `<prop>text</prop>` (text content; multi-line values) | 205-209 |
| `ValorColor` | `<prop Valor="r,g,b,a"/>` decimal, via `Utilidades.ColorToString`/`StringToColor` (util/Utilidades.java:21-36) | 144-146 |
| `ValorPoint` | `<prop Left="x" Top="y"/>` | 163-168 |
| `ValorRect` | `<prop Left="" Top="" Width="" Height=""/>` | 170-176 |
| `ValorFonte` | `<Fonte Nome="Arial" Estilo="0" Tamanho="12"/>` (style int as in `java.awt.Font`) | 211-217 |
| `ValorRefFormElementar(prop, fe)` | `<prop ID="<fe.ID or -1>"/>` | 184-195 |
| `ValorLegenda` | `<ItemLegenda Texto="" Cor="r,g,b,a" Tag="n"/>` | 148-155 |
| images | `<Image>hex</Image>` lowercase hex, 2 chars/byte, PNG bytes (`Utilidades.Hexadecimal`/`HexadecimalToByteArr`, util/Utilidades.java:106-127) | — |

Reading (`FindByNodeName`, :219-233) only considers **direct children** with that tag name. Missing ints read as `-1`, missing booleans as `false`, missing strings/colors as `null`.

**Reference resolution** (`XMLGenerate.FindWhoHasID`, :336-361): an ID string is looked up first among top-level elements' `ID` attribute; if not found, among the *direct children with an `ID` attribute* of each top-level element, returning `owner.getSub(i)` where `i` is the index of that child among ID-bearing children (used for the internal `Relacionamento` of an `EntidadeAssociativa` and nested cardinalities). `""` or `"-1"` → null.

#### 3.3.3 Element content per class (append order)

Each class appends after its superclass (`super.ToXmlValores` first unless noted).

* **FormaElementar** (FormaElementar.java:545-548): `Bounds` (Rect), `DisablePainted` (bool). Load: `ID` attribute, `Bounds` (`SetBounds`), `DisablePainted` (:567-582). Commit: `reSetBounds(); BringToFront()` (:591-595).
* **Forma** (Forma.java:874-888 / 891-922): `Texto` (text), `Observacao` (text), `Dicionario` (text = `textoAdicional`), `Fonte`, `ForeColor` (only if ≠ `Elementar.defaultColor` black; on load, absent → diagram fore color), `Ancorado` (bool).
* **InfoDiagrama** (controlador/apoios/InfoDiagrama.java:173-189 — does **not** call super, so no `Bounds`/`Texto`): `Versao` (string "3.2.0"), `Autores` (text), `Observacao` (text), `Width`, `Height` (diagram size, written but **not read back**), `Alinhamento_v`, `Alinhamento_h`, `Zoom` (int, percent), `Fonte`, `Localizacao` (Point = scroll position), `Realce` (bool), then `Diagrama.InfoDiagrama_ToXmlValores` (base: nothing, Diagrama.java:2481; `DiagramaLogico`: `SeparatorSQL`, `Prefixo` strings, DiagramaLogico.java:404-418). Load (:192-213) also reads `UniversalUnicID` from the *InfoDiagrama* element (where it is never written — see section 4).
* **Desenhador** (Desenhador.java:539-560): `Tipo` (int 0 seta/1 imagem/2 desenho), `SetaLargura`, `SetaCor`, `AnguloSeta`, `DesvioX`, `DesvioY`, `SetaPontaDireita`, `SetaPontaEsquerda`, `ImagemAlpha` (int %), `ImagemNome` (string), `DrawerItens Valor="<count>"` containing `baseDrawerItem` children, optional `Image` (hex PNG).
* **baseDrawerItem** (baseDrawerItem.java:172-198): `<baseDrawerItem Valor="<tipoDrawer ordinal>">` with `Cor`, `GradienteEndColor`, `GradienteStartColor`, `Invertido`, `Fill`, `RecivePaint`, `Gradiente`, `Vertical` (bools), `Path`, `Retangulo`, `Curva`, `Elipse`, `Arco`, `PosiImagem` (expression strings), `Bounds` (Rect), `Direcaogradiente` (int), optional `Image`.
* **Legenda** (Legenda.java:428-446): `Diagrama` (text = formatted diagram-type name), `Tipo` (TipoLegenda ordinal), `Itens` containing `ItemLegenda` (Texto, Cor, Tag). Load skips items when type is `tpObjetos` and the diagram type differs (:457-459).
* **FormaArea** (FormaArea.java:404-427): `MoverSubs`, `autoCapture` (bool), `areaDefault` (string), `Dimensoes` containing `Dimensao` (`Texto` string, `Largura` int; DimensionadorArea.java:152-163), `Listener` (list of `<SimpleClassName ID="n"/>` for every linked/captured `FormaElementar`, `FormaElementar.SerializeListener` :501-512; restored with `PerformLigacao` in `CommitXML` :729-732 / `UnSerializeListener` :522-538), `Dashed`, `GradienteStartColor`, `GradienteEndColor`, `GDirecao` (int), `Alfa` (int %). Used by `RaiaAtividade`.
* **SuperLinha** (SuperLinha.java:937-951 / 954-977): `Tag LinhaMestre="<ID of bound Texto or -1>"`, `Dashed`, `Ancorado`, and if `showConfigSeta`: `TemSetaPontaA`, `TemSetaPontaB`, `SetaAberta`, `SetaLargura`. Commit binds the Texto only if it is a `Texto` instance.
* **PreLigacaoSeta** (FluxLigacao, LigacaoAtividade, EapLigacao, LivreLigacaoSimples, and the *Seta* subclasses) (PreLigacaoSeta.java:92-180): removes `Bounds`, then `Inteligente` (bool), `ForeColor` (if ≠ black), `Largura` (int), `Ligacoes PontaA="<ID>" PontaB="<ID>"`, `Pontos` containing `Ponto Left Top` for **every** vertex (first = A, last = B). Load creates `n-2` intermediate points (`Inicie`) then sets each location; Commit attaches ends (`SetEm`), `PosicionePonto`, `OrganizeLinha`.
* **PreLigacaoSetaComApenso** (FluxSeta, SetaAtividade, LivreLigacao) (PreLigacaoSetaComApenso.java:92-103): after the above, the nested label element (`FluxTexto` / `TextoAtividade` / `LivreTextoApenso`, full element with its own `ID`). Loaded by the subclass `LoadFromXML` (FluxSeta.java:61-76, SetaAtividade.java:49-64, LivreLigacao.java:54-69).
* **PreTextoApenso** (PreTextoApenso.java:39-75): Forma content minus `Dicionario`, plus `Alinhamento` (ordinal), `CentrarVertical`, `Tipo` (TipoTexto ordinal), `Autosize`, `MovimentacaoManual`. Load also tries `GDirecao`/`BackColor` (never written). **FluxTexto** adds `Positivo` (FluxTexto.java:92-104 — written from `isAutosize()`, a bug).
* **Ligacao** (conceptual line) (Ligacao.java:107-201): same shape as PreLigacaoSeta (removes `Bounds`; `Inteligente`, `ForeColor`, `Largura`, `Ligacoes`, `Pontos`) + nested `<Cardinalidade ID=..>` element if the line has one. Commit additionally calls `PrepareCardinalidade()`.
* **Cardinalidade** (Cardinalidade.java:57-80): Forma content + `TamanhoAutmatico`, `Card` (TiposCard ordinal), `MovimentacaoManual`, `Papel` (string).
* **LogicoLinha** (LogicoLinha.java:118-216): removes `Bounds`; `Inteligente`, `SetaAutomatica`, `ForeColor`, `Largura`, `Ligacoes`, `Pontos`, then nested `LogicoCardinalidade` for CardA and CardB (loaded positionally: first = A, second = B).
* **LogicoCardinalidade** (LogicoCardinalidade.java:56-81): + `TamanhoAutmatico`, `Card`, `MovimentacaoManual`, `Papel`, `Fonte` (a second `Fonte` element).
* **PreEntidade** (Entidade, EntidadeAssociativa) (PreEntidade.java:105-120): + `AtributosOcultos` (string).
* **EntidadeAssociativa** (EntidadeAssociativa.java:82-119): + nested `<Relacionamento ID=..>` (the internal relationship, with its `Bounds` removed).
* **Atributo** (Atributo.java:258-296): + `DirecaoFromInspector` (int), `Autosize`, `Identificador`, `Opcional`, `Multivalorado` (bools), `CardMinFromString`, `CardMaxFromString` (strings, `"n"` = -1), `TipoAtributo` (string).
* **PreEspecializacao** (Especializacao, Uniao) (PreEspecializacao.java:200-224): + `Direcao` (int), `Ocupado01/02/03 ID=".."` (shape at each vertex — **written but never read**), `Parcial` (bool).
* **Texto** (conceptual free text, used in every diagram) (Texto.java:110-177): Forma content minus `Dicionario`, + `Titulo` (text), `PaintTitulo`, `Alinhamento` (ordinal), `CentrarVertical`, `Tipo` (TipoTexto ordinal), `BackColor`, `Sombra`, `CorSombra`, `Gradiente`, `GradienteStartColor`, `GradienteEndColor`, `GradientePinteDetalhe`, `GradienteCorDetalhe`, `GDirecao`, `Alfa`, `Autosize`, `MovimentacaoManual`.
* **baseDrawerFromForma** (Tabela, EapProcesso, baseDrawer) (baseDrawerFromForma.java:283-324): + `Delimite`, `Roundrect` (int), `Gradiente`, `GradienteStartColor`, `GradienteEndColor`, `CorBorda`, `GDirecao`, `Alfa`.
* **baseDrawer** / LivreDrawer (baseDrawer.java:345-400): + `UnidadeMedida` (string), `ProporcaoQtdPixel`, `ProporcaoMedida`, `MetricaLeft/Top/Down/Rigth` (bools), `Margem`, `CorRegua`, `CorBorda` (second copy), `PintarBorda`, `MostrarTextoRegua`, `DrawerItens` (as in Desenhador).
* **Tabela** (Tabela.java:279-384): + `Autosize`, `Gradiente`, `GradienteStartColor`, `GradienteEndColor`, `GDirecao`, `Alfa` (duplicates of the base ones), `ShowDDL`, `ShowInPlain`, `MostrarConstraints`, `PlainIR`, `Campos` (children `Campo`), `Constraints` (children `Constraint`). Commit runs each `Constraint.CommitXML` in order.
* **Campo** (Campo.java:304-338): `<Campo>` with either `Separador` only, or `Texto`, `Tipo`, `Complemento`, `Dicionario`, `Observacao` (texts), `Key`, `Fkey`, `Unique` (bools). No ID — columns are referenced **by index within their table**.
* **Constraint** (Constraint.java:602-681): `<Constraint>` with `Nome` (string), `Nomeada`, `Tipo` (CONSTRAINT_TIPO ordinal), `Dicionario`, `Observacao`, `DdlOnUpdate`, `DdlOnDelete` (texts), `LigacaoParaOrigem ID="<LogicoLinha ID>"`, and `<ConstraintOrigem ID="<tableID>,<constraintIndex>" CamposOrigem="[0, 2]" CamposDestino="[1, -1]">formatted name</ConstraintOrigem>` (`GeraCodToLocalise` :885-890 → `"-1,-1"` when none; `LocaliseFomCod` :868-883; column lists are `Arrays.toString` of field indices, `-1` = null). For non-FK constraints only `CamposOrigem` is used on load.
* **EapProcesso** (EapProcesso.java:85-118): baseDrawerFromForma content + `BackColor`, `Gradiente`, `GradienteStartColor`, `GradienteEndColor`, `GDirecao` (duplicates).
* **EapBarraLigacao** (EapBarraLigacao.java:984-1015): Forma content + `BackColor`, `Direcao` (0 vertical/1 horizontal), `Posicao` (0 centro/1 esquerda/2 direita), `Distancia` (clamped to 10).
* **LivreBase** (all `Livre*` shapes except triangle) (LivreBase.java:306-339): + `Dashed`, `Gradiente`, `GradienteStartColor`, `GradienteEndColor`, `GDirecao`, `Alfa`. **LivreTriangulo** (LivreTriangulo.java:67-110): + `Direcao`, same gradient set.
* Classes with no override (`Relacionamento`, `ForkJoinAtividade`, `InicioAtividade`, `FimAtividade`, `EstadoAtividade`, `DecisaoAtividade`, `Flux*` shapes, …) write only the Forma content. Their shape-specific state (e.g. `FormaNaoRetangularBase.direcao`/`Tipo`, `PreTexto` fields on `PreTextoApenso` beyond those listed) is **lost** in XML.

Whole-diagram post-load: `DiagramaLivre.LoadFromXML` forces `simplesDezenho=false` on every Texto/Desenhador (DiagramaLivre.java:273-283).

#### 3.3.4 What XML does *not* preserve (vs .brM3)

`DiagramaLogico.dataModel`; `Diagrama` width/height (written, not read); `UniversalUnicID` (see bug); `PreEspecializacao.ocupados`; `Elementar.backColor` for most shapes (only classes that write `BackColor`); `FormaNaoRetangularBase.direcao/Tipo` for non-attribute shapes; `listeners` except for `FormaArea`; selection; version (read via `LoadVersao`, which always returns false — see section 4).

### 3.4 `Template.brMt` and `Ajuda.brMh`

Both are a single top-level Java-serialized object (no `GuardaPadraoBrM` wrapper, no nested stream).

**Template.brMt** — `partepronta.GerenciadorPartes` (SUID 5549339395194123920, GerenciadorPartes.java:38-44,91):

| Class | Fields |
|---|---|
| `GerenciadorPartes` | `mudou:boolean`, `lista:ArrayList<GerenciadorSubParte>` (final) |
| `GerenciadorSubParte` (SUID 8170769009687181088, GerenciadorSubParte.java:27-40) | `titulo:String`, `byteImage:byte[]` (PNG thumbnail of the selection, `ImagemDaSelecao` GerenciadorPartes.java:62-76), `XMLCopiado:String` (**the XML of 3.3** produced by `Diagrama.SaveToXml(diag, true)` — selection only, with `FIRST_SEL`), `versaoDiagrama:String`, `tipoDeDiagrama:Diagrama$TipoDeDiagrama` (enum) |

The repo's `Template.brMt` (33 914 bytes) starts `AC ED 00 05 73 72 00 1D partepronta.GerenciadorPartes ... Z mudou L lista Ljava/util/ArrayList;` and holds 4 parts. Inserting a part = pasting its `XMLCopiado` (`Diagrama.doPaste(String)`, Diagrama.java:2285-2291) into a diagram of the same `tipoDeDiagrama`. So after the outer deserialization, a Rust port only needs the XML loader.

**Ajuda.brMh** — `helper.AjudaManager` (SUID -3897772703895330700) → `helper.ParteAjuda` (SUID 23051723180000) → `partepronta.GerenciadorSubParte`:

| Class | Fields |
|---|---|
| `GerenciadorSubParte` | as above (`titulo` = topic title; other fields mostly default) |
| `ParteAjuda` (helper/ParteAjuda.java:44-58) | `ID:int`, `links:ArrayList<Integer>` (final; IDs of related topics), `subs:ArrayList<ParteAjuda>` (children), `superior:ParteAjuda` (parent), `html:String` (topic body, HTML), `master:AjudaManager` (back-ref to root; root's `master` = itself, AjudaManager.java:36-39) |
| `AjudaManager` | `mudou:boolean` |

It is a tree rooted at the `AjudaManager`; repo file is 551 758 bytes (HTML strings, presumably with embedded/hex images — not verified). Loaded from `user.dir/Ajuda.brMh` (`LoadDataHelp`, AjudaManager.java:41-44).

**autosave.chc** and **config.chc**: see 3.1 and section 2.

## 4. Known bugs, hacks and quirks

Port as **intentional** only after deciding whether to reproduce or fix them. Where a format is involved, the reader must tolerate the buggy output.

#### Persistence
* `Diagrama.LoadVersao`: `ver.indexOf(ver)` searches the list for itself (should be `fromXml`), is always -1, so the method always returns false and the XML version is never parsed (Diagrama.java:2576).
* `InfoDiagrama.LoadFromXML` reads `UniversalUnicID` from the InfoDiagrama element, but it is only written on the root, so `realDiagramaUniversalUnicID` is lost on XML load (InfoDiagrama.java:197). InfoDiagrama Width/Height are written but never read.
* `FluxTexto` writes the "Positivo" XML value from `isAutosize()` instead of `isPositivo()` (FluxTexto.java:94).
* `PreEspecializacao` writes `Ocupado01..03` to XML but never reads them; links are rebuilt from the lines.
* XML is written with `FileWriter` (platform default charset, typically windows-1252) while the header says UTF-8 (Diagrama.java:2207). Readers must try UTF-8, then fall back to cp1252.
* XML tags are matched to classes via `hashCode()` of the simple name (Diagrama.java:2110-2133): collisions are theoretically possible; the whitelist is `classesDoDiagrama`.
* `DiagramaConceitual.OnLoadingXMLitem` updates maxID from the entity's ID instead of the inner relationship's (DiagramaConceitual.java:633), so a later new element can reuse the inner relationship's ID.
* The diagram UID is regenerated on every load.
* `propriedadesAdicinais` is a non-serializable type in a serializable class; saving only works because it is always null.
* Undo keeps a full serialized snapshot of the diagram per change (memory heavy).

#### Elements and connections
* `Linha.FormasALigar` (transient, Linha.java:333) is meant to force the ends onto given shapes via `Ligar()` (:340), but it is effectively never applied; `AnexePontos` hit-testing decides instead. Composite commands work only because the points land inside the target shapes.
* Forbidden links are refused silently: the end is left unattached with no feedback (PontoDeLinha.java:77-80).
* Default arrowhead end: ponta A = second click and the arrow is set at B, so read literally the arrow points at the *first*-clicked shape. Verify at runtime before copying.
* `cmdAtributo_Multivalorado` builds a *composite* attribute (two sub-attributes) and never sets `multivalorado=true` (DiagramaConceitual.java:547-557).
* `DecisaoAtividade` and `PreIniFimAtiv` `CanLiga` return true even for self-links (:39, :63).

#### Converter (controlador/conversor/conversorConceitualParaLogico.java)

* B1 Duplicate field names: `tb.Add(x)` de-dups then `c.setTexto(x)` restores the raw name (192-193, 260-261, 266-267, 287-288) — multivalued copies and colliding attribute names collide.
* B2 Q6 can pre-select (and "accept all" can pick) a disabled option (537, 542-544).
* B3 Q2 label concatenation is malformed ("composto e  e multivalorado") (218-224); B4 Q2 line 2 uses `msg12` instead of `msg24` (225).
* B5 `_TIPO` observation never lists the subtypes (`reduce` result discarded, 744).
* B6 Operator precedence in union FK prefix: `IsUpper ? "FK_" : "fk_" + name + "_"` (1390, 1430).
* B7 N-ary relationship attributes are dropped (1025-1041); N-ary, N:N and self-rel tables get no PK (only non-key FKs).
* B8 Associative-entity merge has no null check and may merge/delete an entity table (947-956).
* B9 Closing the dialog with the window X is not a cancel (conversorDialogo.java:75,259): `OPC=-1` with the previous result.
* B10 Specialization option 2 deletes the parent table while `camposOrigem` may still reference its keys (769-803).
* B11 Internal errors (QTD TBL) are reported as a user cancel and the error text is hidden.
* No rollback on cancel: the new logical diagram is left half-built. "Exclusive" means "the parent has a single specialization triangle", not disjointness. `LinkTable(..., -1, ...)` relies on the exception fallback to get (0,N) (1394). Specialization cycles are silently skipped (641). Lots of dead code (1103 first clause, 1113-1114, 1141-1157, 1160-1181, unused msg48-62 P:746-760).

#### Logical / DDL

* Prefix applied inconsistently: named PK puts `<P>` on the constraint name, named UNIQUE on the table name; the PK ALTER never prefixes the table (L/Constraint.java:792 vs 800).
* Constraint with `nomeada=true` but empty name: excluded from CREATE TABLE inline logic, then printed as a bare `PRIMARY KEY (..)`/`UNIQUE (..)` line with no ALTER/separator (L/Tabela.java:700,705,749 vs L/Constraint.java:791,799).
* FK padding compares the wrong lists, variable names swapped (L/Constraint.java:813-818).
* Default FK name `FK_<tbl>_<n>` uses the index among *all* the table's constraints, so reordering/deleting renames FKs.
* Empty-table guard `texto.size()==1` tests the shared output list (L/Tabela.java:741) — never fires during conversion.
* Single-column UNIQUE on a PK column is always invalid and yields both ` PRIMARY KEY` and ` UNIQUE` inline.
* No dependency ordering of CREATE TABLEs, no reserved-word check, no identifier quoting.
* `MostradorDeCodigo.injete` with `posi==0` drops a character (`substring(1, …)`, E/MostradorDeCodigo.java:391); highlighting uses a fresh `DataBaseModel` (315); HTML not escaped; `.sql` saved in platform default encoding.
* `EditorDeIrFK.getCampoOrigemSelecionado` off-by-one (`idx == getItemCount()`, E/EditorDeIrFK.java:1167).
* `ProcesseIrFK` checks `getCamposDeOrigem().indexOf(cmp)` for a destination column (L/Tabela.java:1397).
* "Adicionar em série" de-dups the name then overwrites it with `setTexto(a)` (E/EditorDeCampos.java:220-221).
* `setConstraintOrigem` calls `PerformLigacao(ori,false)` even when another FK still links the two tables (L/Constraint.java:347).
* `Tabela.CommitXML` calls `getConstraints().get(j)` before checking the node type (L/Tabela.java:373); `LogicoLinha.LoadFromXML` removes the CardA element from the DOM and re-reads `item(0)` to get CardB (L/LogicoLinha.java:206-214).
* Campo inspector references non-existent setters `setTabelaOrigem`, `setCampoOrigem`, `setDdlOnUpdate`, `setDdlOnDelete` (L/Campo.java:392-394); `PreCardinalidade.CardToString(int)` uses `c > length` instead of `>=`; the "named" checkbox in IR editors fires `DoneTexto` twice.

#### Application / UI

* Shortcut collisions (props): Ctrl+F Close/Paste format, Ctrl+E Export/Select previous, Ctrl+B Save/Bring to front, Ctrl+1/Ctrl+2 Save As, Save All / micro-adjust, Ctrl+0 on five commands, Ctrl+O Select next / logical "Org". Toolbar-only actions (MicroAjuste, Dim*) have accelerators that JButtons ignore; diagram "Comandos" shortcuts are never read; duplicate mnemonics (props 509-510). Design a clean keymap instead.
* Fragile menu-index coupling: "Sair" removed/re-added (Controler.java:392-403); toolbar binds via `fileMenu.getItem(1/2)` (FramePrincipal.java:135-136).
* `cfg.apagartextoaoeditar` not reloaded (Editor.java:278-332).
* Zoom: private `SetZoom` caps at 4.0 while steps go to 5.0 → 5.0 snaps to 1.0 on tab switch (Editor.java:716-729); +/− dead when zoom isn't exactly a step.
* Autosave/status timers: a new `java.util.Timer` thread per reschedule/blink, never cancelled, touching Swing off the EDT (Editor.java:1766,1783,1974); out-of-range interval still saved.
* Undo stores up to 500 full serialized snapshots per diagram and replaces the diagram object on undo — use a command/diff model.
* `RepositorioHtml.getVersao` builds "3.31" (A + "." + B + C, :37); update check compares with string "3.3.1" (Aplicacao.java:47-49) over plain HTTP on the EDT.
* Proportional print swaps lines/columns (Impressor.java:202-203); BMP export uses an ARGB image which `ImageIO` BMP writer likely rejects (ImageGenerate.java:26, unverified).
* `Arquivo.IsbrM3` etc. NPE on files without extension; any other extension is treated as XML (Arquivo.java:35-53).
* Repository up/down mixes full-list and per-type indices (FormPartes.java:332-371).
* CLI: `GET\(*[0-9]\)` only matches one-digit IDs (CliDiagramaProcessador.java:474-476); history dedup never matches (MasterCli.java:455-465); debug echo left in (EapCLI.java:60); hint says `P` alias but parser needs `PR`.
* Navigation tree refreshes only when the item count changes (Editor.java:783-790).
* All data files live in the *current working directory* and help editing is unprotected.
