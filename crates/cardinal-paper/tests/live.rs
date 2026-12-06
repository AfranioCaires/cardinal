#![allow(clippy::unwrap_used)] // Helpers outside #[test] build fixtures and should fail loudly.

use cardinal_core::model::{Diagram, DiagramKind, Flag, Mark, RichText};
use cardinal_core::paper::{BlockKind, Paper};
use cardinal_core::project::{ModelId, Project};
use cardinal_interop::dsl;
use cardinal_paper::{
    compile, to_markdown, to_typst, Aesthetic, Date, Labels, LiveLabels, SQL_TARGET_SETTING,
};

const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 5,
};

const SHOP: &str = r#"
model logical "Loja"

table cliente description "Quem compra" {
  id: INT pk;
  nome: VARCHAR(80) complement "NOT NULL DEFAULT 'anonimo'" description "Nome completo";
  email: VARCHAR(120) unique;
}

table pedido {
  id: INT pk;
  cliente_id: INT fk;
  fk (cliente_id) -> cliente (id);
}

table solto {
  a: INT;
}
"#;

fn live_labels() -> LiveLabels {
    let word = |text: &str| text.to_string();
    LiveLabels {
        dictionary: word("Dicionário de dados"),
        ddl: word("DDL"),
        check: word("Verificação"),
        entities: word("Entidades"),
        decisions: word("Decisões"),
        missing_model: word("Modelo removido"),
        wrong_model: word("Modelo de outro tipo"),
        no_issues: word("Nenhum problema encontrado"),
        column: word("Coluna"),
        data_type: word("Tipo"),
        nullability: word("Nulo"),
        key: word("Chave"),
        default: word("Padrão"),
        comment: word("Comentário"),
        entity: word("Entidade"),
        description: word("Descrição"),
        columns: word("Colunas"),
        attributes: word("Atributos"),
        severity: word("Gravidade"),
        element: word("Elemento"),
        issue: word("Problema"),
        decision: word("Decisão"),
        summary: word("Resumo"),
    }
}

fn labels() -> Labels {
    Labels {
        live: live_labels(),
        ..Labels::default()
    }
}

fn project_with(text: &str) -> (Project, ModelId) {
    let mut project = Project::new("Loja");
    let diagram = dsl::parse(text).unwrap().diagram;
    let model = project.add_model(diagram);
    (project, model)
}

fn paper_of(kind: BlockKind) -> Paper {
    let mut paper = Paper::new(ModelId("m99".into()), "doc");
    paper.push(kind);
    paper
}

fn typst(paper: &Paper, project: &Project) -> cardinal_paper::Markup {
    let aesthetic = Aesthetic::builtin("especime").unwrap().unwrap();
    to_typst(paper, project, &aesthetic, &labels(), &|_, _| None)
}

/// The text of the laid-out pages, failing when the markup does not compile.
fn pages_text(paper: &Paper, project: &Project) -> String {
    compile(&typst(paper, project), TODAY).unwrap().text()
}

fn markdown(paper: &Paper, project: &Project) -> String {
    to_markdown(paper, project, &labels()).lines.join("\n")
}

#[test]
fn the_dictionary_lists_each_column_with_its_type_nullability_key_default_and_comment() {
    let (project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Dictionary { model });
    let text = pages_text(&paper, &project);
    for expected in [
        "cliente",
        "Quem compra",
        "VARCHAR(80)",
        "NOT NULL",
        "'anonimo'",
        "Nome completo",
        "PK",
        "UQ",
        "FK → cliente.id",
    ] {
        assert!(text.contains(expected), "{expected} is missing from {text}");
    }
}

#[test]
fn the_dictionary_of_a_conceptual_model_is_a_wrong_model_placeholder() {
    let mut project = Project::new("p");
    let model = project.add_model(Diagram::new(DiagramKind::Conceptual, "Vendas"));
    let paper = paper_of(BlockKind::Dictionary { model });
    assert!(typst(&paper, &project)
        .source
        .contains("#placeholder(\"Modelo de outro tipo\")"));
    assert!(pages_text(&paper, &project).contains("MODELO DE OUTRO TIPO"));
}

#[test]
fn a_live_block_without_a_model_shows_its_own_empty_slot() {
    let project = Project::new("p");
    let blocks = [
        (
            BlockKind::Dictionary {
                model: ModelId::default(),
            },
            "Dicionário de dados",
        ),
        (
            BlockKind::Ddl {
                model: ModelId::default(),
                dialect: String::new(),
            },
            "DDL",
        ),
        (
            BlockKind::Check {
                model: ModelId::default(),
            },
            "Verificação",
        ),
        (
            BlockKind::Entities {
                model: ModelId::default(),
            },
            "Entidades",
        ),
        (BlockKind::Adr, "Decisões"),
    ];
    for (kind, label) in blocks {
        let paper = paper_of(kind);
        let source = typst(&paper, &project).source;
        assert!(
            source.contains(&format!("#placeholder(\"{label}\")")),
            "{label}"
        );
        assert!(compile(&typst(&paper, &project), TODAY).is_ok(), "{label}");
    }
}

#[test]
fn a_live_block_of_a_removed_model_shows_the_missing_model_placeholder() {
    let (mut project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Check {
        model: model.clone(),
    });
    project.remove_model(&model);
    assert!(typst(&paper, &project)
        .source
        .contains("#placeholder(\"Modelo removido\")"));
}

#[test]
fn the_ddl_follows_the_dialect_the_block_names() {
    let (project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Ddl {
        model,
        dialect: "mysql".into(),
    });
    assert!(typst(&paper, &project).source.contains("Loja (MySQL)"));
    assert!(pages_text(&paper, &project).contains("CREATE"));
}

#[test]
fn the_ddl_uses_the_projects_dialect_and_postgresql_when_none_is_set() {
    let (mut project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Ddl {
        model,
        dialect: String::new(),
    });
    assert!(typst(&paper, &project).source.contains("Loja (PostgreSQL)"));
    project
        .settings
        .insert(SQL_TARGET_SETTING.into(), "mysql".into());
    assert!(typst(&paper, &project).source.contains("Loja (MySQL)"));
}

#[test]
fn the_check_lists_each_finding_with_its_severity_and_element() {
    let (project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Check { model });
    let source = typst(&paper, &project).source;
    assert!(source.contains("#\"solto\""), "{source}");
    let text = pages_text(&paper, &project);
    assert!(text.contains("Gravidade"));
    assert!(text.contains("solto"));
}

#[test]
fn the_check_of_a_sound_model_says_there_are_no_issues() {
    let (project, model) = project_with("model logical \"Ok\"\ntable a { id: INT pk; }\n");
    let paper = paper_of(BlockKind::Check { model });
    assert!(pages_text(&paper, &project).contains("Nenhum problema encontrado"));
}

#[test]
fn the_entity_list_gives_each_description_and_column_count() {
    let (project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Entities { model });
    let markdown = markdown(&paper, &project);
    assert_eq!(
        markdown,
        "| Entidade | Descrição | Colunas |\n|---|---|---|\n| cliente | Quem compra | 3 |\n| pedido |  | 2 |\n| solto |  | 1 |"
    );
    assert!(pages_text(&paper, &project).contains("Quem compra"));
}

#[test]
fn the_entity_list_of_a_conceptual_model_counts_attributes() {
    let (project, model) = project_with(
        "model conceptual \"Loja\"\nentity Cliente description \"Quem compra\" { *Id; Nome; }\n",
    );
    let paper = paper_of(BlockKind::Entities { model });
    assert!(markdown(&paper, &project).contains("| Cliente | Quem compra | 2 |"));
}

fn decision(text: &str, lead: usize) -> BlockKind {
    let mut rich = RichText::new(text);
    rich.mark(0..lead, Mark::Set(Flag::Italic, true));
    BlockKind::Quote { text: rich }
}

#[test]
fn the_decision_table_gathers_the_adr_quotes_of_the_paper() {
    let project = Project::new("p");
    let mut paper = Paper::new(ModelId("m99".into()), "doc");
    let lead = "ADR-007 · Fila idempotente.";
    paper.push(decision(
        &format!("{lead} Cada emissão leva uma chave."),
        lead.len(),
    ));
    paper.push(BlockKind::Quote {
        text: RichText::new("uma citação qualquer"),
    });
    paper.push(BlockKind::Adr);
    assert_eq!(
        markdown(&paper, &project).lines().skip(4).collect::<Vec<_>>().join("\n"),
        "| ADR | Decisão | Resumo |\n|---|---|---|\n| ADR-007 | Fila idempotente | Cada emissão leva uma chave. |"
    );
    assert!(pages_text(&paper, &project).contains("Fila idempotente"));
}

#[test]
fn the_decision_table_of_a_paper_without_adrs_is_an_empty_slot() {
    let project = Project::new("p");
    let paper = paper_of(BlockKind::Adr);
    assert_eq!(markdown(&paper, &project), "::adr");
}

#[test]
fn the_markdown_of_a_live_block_without_content_is_its_directive() {
    let mut project = Project::new("p");
    let wrong = project.add_model(Diagram::new(DiagramKind::Conceptual, "Vendas"));
    let blocks = [
        (
            BlockKind::Dictionary {
                model: ModelId::default(),
            },
            "::dictionary",
        ),
        (
            BlockKind::Ddl {
                model: ModelId("m404".into()),
                dialect: "mysql".into(),
            },
            "::ddl mysql",
        ),
        (
            BlockKind::Check {
                model: ModelId::default(),
            },
            "::check",
        ),
        (
            BlockKind::Dictionary { model: wrong },
            "::dictionary Vendas",
        ),
    ];
    for (kind, line) in blocks {
        assert_eq!(markdown(&paper_of(kind), &project), line);
    }
}

#[test]
fn the_markdown_of_the_ddl_is_a_sql_code_block() {
    let (project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Ddl {
        model,
        dialect: "sqlite".into(),
    });
    let text = markdown(&paper, &project);
    assert!(text.starts_with("```sql\n"), "{text}");
    assert!(text.contains("CREATE TABLE"));
    assert!(text.ends_with("\n```"));
}

#[test]
fn the_markdown_of_the_dictionary_has_one_table_per_entity() {
    let (project, model) = project_with(SHOP);
    let paper = paper_of(BlockKind::Dictionary { model });
    let text = markdown(&paper, &project);
    assert!(text.contains(
        "**cliente**\n\nQuem compra\n\n| Coluna | Tipo | Nulo | Chave | Padrão | Comentário |"
    ));
    assert!(text.contains("| cliente_id | INT | NULL | FK → cliente.id |  |  |"));
    assert!(text.contains("| id | INT | NOT NULL | PK |  |  |"));
}
