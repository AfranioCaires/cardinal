//! The rules the Check panel runs on a project, kept in its settings so they travel with the saved file.

use std::collections::{BTreeMap, BTreeSet};

use cardinal_analysis::{Config, RuleId};
use cardinal_paper::DISABLED_RULES_SETTING;

use crate::doc::Document;

/// The validation settings saved in `settings`: which rules are off.
pub fn config(settings: &BTreeMap<String, serde_json::Value>) -> Config {
    let names = settings
        .get(DISABLED_RULES_SETTING)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str());
    Config {
        disabled: names.filter_map(RuleId::from_str_id).collect(),
    }
}

/// Switches `rule` off when it is on and on when it is off, as a project edit.
pub fn toggle_rule(doc: &mut Document, rule: RuleId) {
    let mut off: BTreeSet<&str> = config(&doc.project_ref().settings)
        .disabled
        .iter()
        .map(|r| r.as_str())
        .collect();
    if !off.remove(rule.as_str()) {
        off.insert(rule.as_str());
    }
    let list: Vec<serde_json::Value> = off.into_iter().map(Into::into).collect();
    doc.edit_project(|project| {
        project
            .settings
            .insert(DISABLED_RULES_SETTING.into(), list.into());
    });
}

#[cfg(test)]
mod tests {
    use cardinal_core::project::Project;
    use cardinal_core::{Diagram, DiagramKind};

    use super::*;

    #[test]
    fn a_rule_toggles_off_and_back_on() {
        let project = Project::single(Diagram::new(DiagramKind::Logical, "l"));
        let mut doc = Document::from_project(1, project);
        let rule = RuleId::all()[0];
        assert!(config(&doc.project_ref().settings).enabled(rule));
        toggle_rule(&mut doc, rule);
        assert!(!config(&doc.project_ref().settings).enabled(rule));
        toggle_rule(&mut doc, rule);
        assert!(config(&doc.project_ref().settings).enabled(rule));
    }
}
