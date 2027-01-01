//! Output targets of the SQL panel and the project settings that select them.

use super::*;

pub use cardinal_editor::sql::*;

/// The icon of `target` in the panel's menu.
pub(super) fn icon(target: Target) -> &'static str {
    match target {
        Target::Sql(Dialect::Generic) => "icons/database.svg",
        Target::Sql(Dialect::PostgreSql) => "brands/postgresql.svg",
        Target::Sql(Dialect::MySql) => "brands/mysql.svg",
        Target::Sql(Dialect::SqlServer) => "icons/server.svg",
        Target::Sql(Dialect::Sqlite) => "brands/sqlite.svg",
        Target::Sql(Dialect::Oracle) => "icons/cylinder.svg",
        Target::Prisma | Target::Prisma8 => "brands/prisma.svg",
    }
}

thread_local! {
    static SCRIPT: std::cell::RefCell<Option<(u64, std::rc::Rc<cardinal_sql::Ddl>)>> =
        const { std::cell::RefCell::new(None) };
}

/// [`script`], generated again only when the model, the project settings, the snapshots or `migration` changed.
pub(super) fn cached_script(doc: &Document, migration: bool) -> std::rc::Rc<cardinal_sql::Ddl> {
    use std::hash::{Hash, Hasher};
    let mut default_hasher = std::collections::hash_map::DefaultHasher::new();
    (doc.id, doc.rev, &doc.active_model, migration).hash(&mut default_hasher);
    let project = doc.project_ref();
    format!("{:?}", project.settings).hash(&mut default_hasher);
    project.snapshots.len().hash(&mut default_hasher);
    let key = default_hasher.finish();
    SCRIPT.with(|c| {
        if let Some((k, ddl)) = c.borrow().as_ref() {
            if *k == key {
                return ddl.clone();
            }
        }
        let ddl = std::rc::Rc::new(script(doc, migration));
        *c.borrow_mut() = Some((key, ddl.clone()));
        ddl
    })
}
