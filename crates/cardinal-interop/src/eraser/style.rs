use std::collections::HashSet;
use std::sync::OnceLock;

use cardinal_core::Color;

/// The color names Eraser offers, and the color each is drawn with here.
const COLORS: &[(&str, &str)] = &[
    ("red", "#e5484d"),
    ("orange", "#f76b15"),
    ("yellow", "#f5d90a"),
    ("green", "#30a46c"),
    ("blue", "#0090ff"),
    ("purple", "#8e4ec6"),
    ("pink", "#d6409f"),
    ("gray", "#8b8d98"),
    ("grey", "#8b8d98"),
    ("black", "#000000"),
    ("white", "#ffffff"),
    ("brown", "#ad7f58"),
];

/// The color an Eraser `color` value names: one of its color names or a `#rrggbb` code.
pub(super) fn color(value: &str) -> Option<Color> {
    let value = value.trim();
    if value.starts_with('#') {
        return Color::from_hex(value);
    }
    COLORS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(value))
        .and_then(|(_, hex)| Color::from_hex(hex))
}

/// The `color` value that writes `color`: its Eraser name when it has one, else its hex code.
pub(super) fn color_name(color: Color) -> String {
    COLORS
        .iter()
        .find(|(_, hex)| Color::from_hex(hex) == Some(color))
        .map_or_else(|| color.to_hex(), |(name, _)| (*name).to_string())
}

/// The bundled service icons, as `set/name`, read from the icon manifest the app ships.
fn bundled() -> &'static HashSet<String> {
    static IDS: OnceLock<HashSet<String>> = OnceLock::new();
    IDS.get_or_init(|| {
        let manifest = include_str!("../../../cardinal/assets/icons/manifest.json");
        let entries: Vec<serde_json::Value> = serde_json::from_str(manifest).unwrap_or_default();
        entries
            .iter()
            .filter_map(|e| e.get("id")?.as_str().map(str::to_string))
            .collect()
    })
}

/// Eraser icon names whose bundled icon is not named after them. The first name of an icon is the one written.
const ALIASES: &[(&str, &str)] = &[
    ("aws-simple-storage-service", "aws/s3"),
    ("aws-s3", "aws/s3"),
    ("aws-elastic-load-balancing", "aws/elastic-load-balancing"),
    ("aws-elb", "aws/elastic-load-balancing"),
    ("aws-route53", "aws/route-53"),
    ("aws-glacier", "aws/s3-glacier"),
    ("aws-sagemaker", "aws/sagemaker-ai"),
    ("gcp-google-kubernetes-engine", "gcp/gke"),
    ("gcp-vertexai", "gcp/vertex-ai"),
    ("azure-kubernetes-services", "azure/aks"),
    ("azure-key-vaults", "azure/key-vault"),
    ("azure-storage-accounts", "azure/storage-account"),
    ("azure-virtual-machines", "azure/virtual-machine"),
    ("azure-function-apps", "azure/functions"),
    ("azure-sql-database", "azure/sql-database"),
];

/// Icon name prefixes and the bundled set each names.
const PACKS: &[(&str, &str)] = &[("aws-", "aws"), ("gcp-", "gcp"), ("azure-", "azure")];

/// The bundled service icon an Eraser icon name stands for, such as `aws/ec2` for `aws-ec2`; `None` when no
/// bundled icon draws it.
pub(super) fn service(icon: &str) -> Option<String> {
    let set = bundled();
    let aliased = ALIASES
        .iter()
        .find(|(name, _)| *name == icon)
        .map(|(_, id)| (*id).to_string());
    let packed = PACKS.iter().find_map(|(prefix, pack)| {
        icon.strip_prefix(prefix)
            .map(|name| format!("{pack}/{name}"))
    });
    let brand = || {
        [icon.to_string(), icon.replace('-', "")]
            .into_iter()
            .map(|name| format!("brands/{name}"))
            .find(|id| set.contains(id))
    };
    aliased
        .or(packed)
        .filter(|id| set.contains(id))
        .or_else(brand)
}

/// The Eraser icon name of a bundled service icon, the inverse of [`service`].
pub(super) fn icon_name(service: &str) -> Option<String> {
    if let Some((name, _)) = ALIASES.iter().find(|(_, id)| *id == service) {
        return Some((*name).to_string());
    }
    let (set, name) = service.split_once('/')?;
    if set == "brands" {
        return Some(name.to_string());
    }
    PACKS
        .iter()
        .find(|(_, pack)| *pack == set)
        .map(|(prefix, _)| format!("{prefix}{name}"))
}

/// Eraser's general icons and the system design shape that draws each. The first icon of a shape is the one written.
pub(super) const GENERAL: &[(&str, &str)] = &[
    ("user", "sys_user"),
    ("users", "sys_user"),
    ("monitor", "sys_client"),
    ("laptop", "sys_client"),
    ("browser", "sys_client"),
    ("mobile", "sys_mobile"),
    ("smartphone", "sys_mobile"),
    ("globe", "sys_cdn"),
    ("database", "sys_database"),
    ("lock", "sys_auth"),
    ("shield", "sys_auth"),
    ("key", "sys_auth"),
    ("cloud", "sys_external"),
    ("server", "sys_service"),
    ("gear", "sys_service"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eraser_icon_names_find_their_bundled_icons_both_ways() {
        assert_eq!(service("aws-ec2").as_deref(), Some("aws/ec2"));
        assert_eq!(
            service("aws-simple-storage-service").as_deref(),
            Some("aws/s3")
        );
        assert_eq!(
            service("gcp-google-kubernetes-engine").as_deref(),
            Some("gcp/gke")
        );
        assert_eq!(service("docker").as_deref(), Some("brands/docker"));
        assert_eq!(service("aws-not-a-service"), None);
        assert_eq!(service("monitor"), None);
        assert_eq!(
            icon_name("aws/s3").as_deref(),
            Some("aws-simple-storage-service")
        );
        assert_eq!(icon_name("aws/ec2").as_deref(), Some("aws-ec2"));
        assert_eq!(icon_name("brands/docker").as_deref(), Some("docker"));
    }

    #[test]
    fn color_names_and_codes_are_read_and_written() {
        let blue = color("Blue");
        assert_eq!(blue, color("blue"));
        assert_eq!(blue.map(color_name).as_deref(), Some("blue"));
        assert_eq!(color("#123456").map(color_name).as_deref(), Some("#123456"));
        assert_eq!(color("teal-ish"), None);
    }
}
