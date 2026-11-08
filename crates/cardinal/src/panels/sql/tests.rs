use super::target::setting;
use std::collections::BTreeMap;

#[test]
fn legacy_setting_names_still_load() {
    let old = BTreeMap::from([
        ("dialeto_sql".to_string(), "prisma".into()),
        ("prisma_versao".to_string(), "6".into()),
        ("prisma_banco".to_string(), "mysql".into()),
    ]);
    assert_eq!(setting(&old, "sql_target"), Some("prisma"));
    assert_eq!(setting(&old, "prisma_version"), Some("6"));
    assert_eq!(setting(&old, "prisma_provider"), Some("mysql"));
    let new = BTreeMap::from([("sql_target".to_string(), "prisma".into())]);
    assert_eq!(setting(&new, "sql_target"), Some("prisma"));
}
