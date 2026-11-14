use super::target::setting;

#[test]
fn legacy_setting_names_still_load() {
    let mut project = cardinal_core::project::Project::new("p");
    for (k, v) in [
        ("dialeto_sql", "prisma"),
        ("prisma_versao", "6"),
        ("prisma_banco", "mysql"),
        ("prisma_provider", "postgresql"),
    ] {
        project.settings.insert(k.into(), v.into());
    }
    let doc = crate::doc::Document::from_project(1, project);
    let s = &doc.project_ref().settings;
    assert_eq!(setting(s, "sql_target"), Some("prisma"));
    assert_eq!(setting(s, "prisma_version"), Some("6"));
    assert_eq!(setting(s, "prisma_provider"), Some("postgresql"));
}
