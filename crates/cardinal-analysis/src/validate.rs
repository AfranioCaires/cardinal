//! Rule-based validation of diagrams.
//!
//! [`validate`] runs the conceptual rules (`conceptual`), the logical rules (`logical`) and the flow diagram rules (`flow`) and returns one [`Finding`] per problem, ordered by rule. Each rule is a [`RuleId`] declared once in the `rules!` table below, with its default severity and scope; titles, descriptions and explanations come from the i18n catalog under `analysis.rules.<id>`. A rule listed in [`Config::disabled`] never produces findings.
//!
//! `Ctx` carries the diagram and configuration through the rule functions, and `helpers` holds the graph queries they share (attribute owners, duplicate detection). To add a rule, add a line to `rules!`, add its catalog strings, and push findings with `Ctx::push`.

use std::collections::{BTreeMap, BTreeSet};

use cardinal_core::{
    Card, ConstraintKind, Diagram, DiagramKind, Element, ElementId, ElementKind, Table,
};
use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

use crate::text::{self, quoted};

/// How serious a finding is. Declared from most to least severe. Serialized in snake case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Hint,
}

impl Severity {
    /// Localized name of the severity.
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => tr!("analysis.severity.error"),
            Severity::Warning => tr!("analysis.severity.warning"),
            Severity::Hint => tr!("analysis.severity.hint"),
        }
    }
}

/// Which diagram kinds a rule applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleScope {
    Conceptual,
    Logical,
    /// Conceptual and logical models.
    Both,
    Flowchart,
    Bpmn,
    Dfd,
    State,
}

impl RuleScope {
    /// Whether rules of this scope check diagrams of `kind`.
    pub fn applies_to(self, kind: DiagramKind) -> bool {
        match self {
            RuleScope::Conceptual => kind == DiagramKind::Conceptual,
            RuleScope::Logical => kind == DiagramKind::Logical,
            RuleScope::Both => kind.is_relational(),
            RuleScope::Flowchart => kind == DiagramKind::Flowchart,
            RuleScope::Bpmn => kind == DiagramKind::Bpmn,
            RuleScope::Dfd => kind == DiagramKind::Dfd,
            RuleScope::State => kind == DiagramKind::State,
        }
    }
}

macro_rules! rules {
    ($($v:ident = $s:literal, $scope:ident, $sev:ident;)*) => {
        /// Identifier of a validation rule. Each variant has a stable snake case id, returned by [`RuleId::as_str`], which is what configuration files store.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum RuleId { $($v,)* }

        impl RuleId {
            const ALL: &'static [RuleId] = &[$(RuleId::$v,)*];

            /// Every rule, in catalog order. Findings are sorted by this order.
            pub fn all() -> &'static [RuleId] { Self::ALL }

            /// Stable snake_case id: the string serde writes and the key under `analysis.rules.` in the catalogs, so it must never change.
            pub fn as_str(self) -> &'static str { match self { $(RuleId::$v => $s,)* } }

            /// Looks a rule up by the id from [`RuleId::as_str`].
            pub fn from_str_id(id: &str) -> Option<RuleId> { Self::ALL.iter().copied().find(|r| r.as_str() == id) }

            /// Localized short name of the rule.
            pub fn title(self) -> &'static str { match self { $(RuleId::$v => cardinal_i18n::get(concat!("analysis.rules.", $s, ".title")),)* } }

            /// Localized one-sentence statement of what the rule checks.
            pub fn description(self) -> &'static str { match self { $(RuleId::$v => cardinal_i18n::get(concat!("analysis.rules.", $s, ".description")),)* } }

            /// Localized explanation of why violating the rule matters, copied into each [`Finding`].
            pub fn why(self) -> &'static str { match self { $(RuleId::$v => cardinal_i18n::get(concat!("analysis.rules.", $s, ".why")),)* } }

            /// Default severity of findings from this rule.
            pub fn severity(self) -> Severity { match self { $(RuleId::$v => Severity::$sev,)* } }

            /// Which diagrams the rule checks.
            pub fn scope(self) -> RuleScope { match self { $(RuleId::$v => RuleScope::$scope,)* } }
        }
    };
}

rules! {
    EntityWithoutIdentifier = "entity_without_identifier", Conceptual, Error;
    RelationshipFewLinks = "relationship_few_links", Conceptual, Error;
    LinkWithoutCardinality = "link_without_cardinality", Conceptual, Error;
    RelationshipToRelationship = "relationship_to_relationship", Conceptual, Error;
    LooseAttribute = "loose_attribute", Conceptual, Error;
    LooseEntity = "loose_entity", Conceptual, Warning;
    DuplicateEntityName = "duplicate_entity_name", Conceptual, Error;
    DuplicateRelationshipName = "duplicate_relationship_name", Conceptual, Warning;
    DuplicateAttributeName = "duplicate_attribute_name", Conceptual, Error;
    MultivaluedAttribute = "multivalued_attribute", Conceptual, Hint;
    CompositeIdentifier = "composite_identifier", Conceptual, Hint;
    ManyToManyWithAttributes = "many_to_many_with_attributes", Conceptual, Hint;
    OneToOneBothOptional = "one_to_one_both_optional", Conceptual, Warning;
    SpecializationWithoutGeneral = "specialization_without_general", Conceptual, Error;
    SpecializationWithoutSubtypes = "specialization_without_subtypes", Conceptual, Error;
    EmptyName = "empty_name", Both, Error;
    ReservedWord = "reserved_word", Both, Warning;
    TableWithoutFields = "table_without_fields", Logical, Error;
    TableWithoutPrimaryKey = "table_without_primary_key", Logical, Error;
    FieldWithoutType = "field_without_type", Logical, Error;
    ForeignKeyMismatch = "foreign_key_mismatch", Logical, Error;
    DuplicateTableName = "duplicate_table_name", Logical, Error;
    DuplicateFieldName = "duplicate_field_name", Logical, Error;
    NonPortableName = "non_portable_name", Logical, Warning;
    NotNullForeignKeyCycle = "not_null_foreign_key_cycle", Logical, Warning;
    ForeignKeyWithoutIndex = "foreign_key_without_index", Logical, Hint;
    FlowchartNoStart = "flowchart_no_start", Flowchart, Warning;
    FlowchartNoEnd = "flowchart_no_end", Flowchart, Warning;
    FlowchartDeadEnd = "flowchart_dead_end", Flowchart, Warning;
    FlowchartDecisionOneWay = "flowchart_decision_one_way", Flowchart, Error;
    FlowchartUnreachable = "flowchart_unreachable", Flowchart, Warning;
    BpmnNoStart = "bpmn_no_start", Bpmn, Warning;
    BpmnNoEnd = "bpmn_no_end", Bpmn, Warning;
    BpmnSequenceAcrossPools = "bpmn_sequence_across_pools", Bpmn, Error;
    BpmnGatewaySplitsAndJoins = "bpmn_gateway_splits_and_joins", Bpmn, Hint;
    BpmnDisconnectedActivity = "bpmn_disconnected_activity", Bpmn, Warning;
    DfdNoOutput = "dfd_no_output", Dfd, Error;
    DfdNoInput = "dfd_no_input", Dfd, Error;
    DfdFlowWithoutProcess = "dfd_flow_without_process", Dfd, Error;
    StateNoInitial = "state_no_initial", State, Warning;
    StateUnreachable = "state_unreachable", State, Warning;
    StateFinalWithExit = "state_final_with_exit", State, Error;
}

/// Display data for one rule, for settings screens. Built by [`catalog`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RuleInfo {
    pub id: RuleId,
    pub title: &'static str,
    pub description: &'static str,
    pub severity: Severity,
    pub scope: RuleScope,
}

/// Describes every rule, in the order of [`RuleId::all`].
pub fn catalog() -> Vec<RuleInfo> {
    RuleId::all()
        .iter()
        .map(|&id| RuleInfo {
            id,
            title: id.title(),
            description: id.description(),
            severity: id.severity(),
            scope: id.scope(),
        })
        .collect()
}

/// Per-project validation settings. The default enables every rule.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// Rules to skip. Missing in saved settings means none.
    #[serde(default)]
    pub disabled: BTreeSet<RuleId>,
}

impl Config {
    /// True unless `rule` is in [`Config::disabled`].
    pub fn enabled(&self, rule: RuleId) -> bool {
        !self.disabled.contains(&rule)
    }
}

/// One problem found in a diagram.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub rule: RuleId,
    pub severity: Severity,
    /// Elements to highlight, the main offender first.
    pub elements: Vec<ElementId>,
    /// Localized, specific description naming the elements.
    pub message: String,
    /// Localized rationale, the same for every finding of one rule.
    pub why: String,
    /// The repair that resolves the finding in one step, when there is an obvious one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
}

/// The findings of each severity, most severe first, keeping their order within a group. Severities with no findings are left out.
pub fn group_by_severity(findings: &[Finding]) -> Vec<(Severity, Vec<&Finding>)> {
    [Severity::Error, Severity::Warning, Severity::Hint]
        .into_iter()
        .map(|severity| {
            let group: Vec<&Finding> = findings.iter().filter(|f| f.severity == severity).collect();
            (severity, group)
        })
        .filter(|(_, group)| !group.is_empty())
        .collect()
}

/// A one-step repair for a [`Finding`], applied to its first element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fix {
    /// Adds a primary key field to the table.
    AddPrimaryKey,
    /// Adds a first field to the table.
    AddField,
    /// Gives the field at this index of the table a data type.
    SetFieldType { field: usize },
    /// Adds an identifier attribute to the entity.
    AddIdentifier,
    /// Makes the diagram's generated SQL index every foreign key no key covers.
    IndexForeignKeys,
}

/// Checks `diagram` against every enabled rule.
///
/// Rules for the other diagram kind find nothing, so it is safe to call on any diagram. Findings are sorted by rule order and keep the order of discovery within a rule.
pub fn validate(diagram: &Diagram, cfg: &Config) -> Vec<Finding> {
    let mut cx = Ctx {
        diagram,
        cfg,
        out: Vec::new(),
    };
    conceptual(&mut cx);
    logical(&mut cx);
    flow(&mut cx);
    cx.out
        .sort_by_key(|f| RuleId::all().iter().position(|r| *r == f.rule));
    cx.out
}

struct Ctx<'a> {
    diagram: &'a Diagram,
    cfg: &'a Config,
    out: Vec<Finding>,
}

impl Ctx<'_> {
    fn on(&self, rule_id: RuleId) -> bool {
        self.cfg.enabled(rule_id)
    }
    fn push(&mut self, rule: RuleId, elements: Vec<ElementId>, message: String) {
        self.push_fix(rule, elements, message, None);
    }
    fn push_fix(
        &mut self,
        rule: RuleId,
        elements: Vec<ElementId>,
        message: String,
        fix: Option<Fix>,
    ) {
        if self.on(rule) {
            self.out.push(Finding {
                rule,
                severity: rule.severity(),
                elements,
                message,
                why: rule.why().to_string(),
                fix,
            });
        }
    }
}

mod conceptual;
mod flow;
mod helpers;
mod logical;
mod repair;
#[cfg(test)]
mod tests;

use conceptual::conceptual;
use flow::flow;
use logical::logical;
pub use repair::{repair, FIELD_TYPES};
