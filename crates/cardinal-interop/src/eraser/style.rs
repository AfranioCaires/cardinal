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
    ("k8s-deploy", "k8s/deployment"),
    ("k8s-rs", "k8s/replica-set"),
    ("k8s-sts", "k8s/stateful-set"),
    ("k8s-ds", "k8s/daemon-set"),
    ("k8s-cronjob", "k8s/cron-job"),
    ("k8s-hpa", "k8s/horizontal-pod-autoscaler"),
    ("k8s-svc", "k8s/service"),
    ("k8s-ing", "k8s/ingress"),
    ("k8s-cm", "k8s/config-map"),
    ("k8s-configmap", "k8s/config-map"),
    ("k8s-ns", "k8s/namespace"),
    ("k8s-pv", "k8s/persistent-volume"),
    ("k8s-pvc", "k8s/persistent-volume-claim"),
    ("k8s-sa", "k8s/service-account"),
    ("email", "general/envelope"),
    ("mail", "general/envelope"),
    ("message", "general/chat-text"),
    ("document", "general/file-text"),
    ("notification", "general/bell"),
    ("storage", "general/hard-drives"),
    ("money", "general/currency-dollar"),
];

/// Icon name prefixes and the bundled set each names.
const PACKS: &[(&str, &str)] = &[
    ("aws-", "aws"),
    ("gcp-", "gcp"),
    ("azure-", "azure"),
    ("k8s-", "k8s"),
];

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
    let general = || {
        let id = format!("general/{icon}");
        (!GENERAL.iter().any(|(name, _)| *name == icon) && set.contains(&id)).then_some(id)
    };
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
        .or_else(general)
}

/// The icon id an Eraser icon name binds a node to: the bundled icon that draws it, else the project's own icon of
/// that name, which draws once the project holds one; `None` for the general icons a shape draws.
pub(super) fn icon_id(icon: &str) -> Option<String> {
    service(icon).or_else(|| {
        (!GENERAL.iter().any(|(name, _)| *name == icon))
            .then(|| cardinal_core::extra::custom_icon_id(icon))
    })
}

/// The Eraser icon name of an icon id, the inverse of [`icon_id`].
pub(super) fn icon_name(service: &str) -> Option<String> {
    if let Some(name) = cardinal_core::extra::custom_icon_name(service) {
        return Some(name.to_string());
    }
    if let Some((name, _)) = ALIASES.iter().find(|(_, id)| *id == service) {
        return Some((*name).to_string());
    }
    let (set, name) = service.split_once('/')?;
    if set == "brands" {
        return Some(name.to_string());
    }
    if set == "general" {
        return Some(name.to_string())
            .filter(|name| !GENERAL.iter().any(|(known, _)| known == name));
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
    fn an_icon_name_no_bundled_icon_draws_names_the_projects_own_icon_both_ways() {
        assert_eq!(icon_id("aws-ec2").as_deref(), Some("aws/ec2"));
        assert_eq!(icon_id("billing").as_deref(), Some("custom/billing"));
        assert_eq!(icon_name("custom/billing").as_deref(), Some("billing"));
    }

    #[test]
    fn a_general_icon_a_shape_draws_names_no_icon() {
        let (general, _) = GENERAL[0];
        assert_eq!(icon_id(general), None);
    }

    #[test]
    fn color_names_and_codes_are_read_and_written() {
        let blue = color("Blue");
        assert_eq!(blue, color("blue"));
        assert_eq!(blue.map(color_name).as_deref(), Some("blue"));
        assert_eq!(color("#123456").map(color_name).as_deref(), Some("#123456"));
        assert_eq!(color("teal-ish"), None);
    }

    #[test]
    fn a_kubernetes_icon_name_binds_to_the_k8s_pod_icon() {
        assert_eq!(service("k8s-pod").as_deref(), Some("k8s/pod"));
        assert_eq!(service("k8s-svc").as_deref(), Some("k8s/service"));
        assert_eq!(icon_name("k8s/pod").as_deref(), Some("k8s-pod"));
    }

    #[test]
    fn the_kubernetes_logo_binds_to_its_brand_icon() {
        assert_eq!(service("kubernetes").as_deref(), Some("brands/kubernetes"));
    }

    #[test]
    fn a_phosphor_icon_name_resolves_to_a_general_icon() {
        assert_eq!(service("folder").as_deref(), Some("general/folder"));
        assert_eq!(service("email").as_deref(), Some("general/envelope"));
        assert_eq!(icon_name("general/folder").as_deref(), Some("folder"));
    }

    #[test]
    fn names_that_draw_a_system_design_shape_keep_it_over_a_general_icon() {
        for (name, _) in GENERAL {
            assert_eq!(service(name), None, "{name}");
        }
        assert_eq!(icon_name("general/user"), None);
    }

    #[test]
    fn manifest_ids_are_unique_and_every_file_exists() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal/assets/icons");
        let text = std::fs::read_to_string(root.join("manifest.json")).unwrap();
        let entries: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
        let mut ids = HashSet::new();
        for entry in &entries {
            let id = entry["id"].as_str().unwrap();
            assert!(ids.insert(id), "duplicate id {id}");
            let file = entry["file"].as_str().unwrap();
            assert!(root.join(file).is_file(), "missing file {file}");
        }
    }
}
