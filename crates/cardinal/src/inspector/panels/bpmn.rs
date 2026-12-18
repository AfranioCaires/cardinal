use super::*;
use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_i18n::tr;

use cardinal_core::bpmn::{
    gateway, part_of, set_extra, task_type, trigger, Gateway, TaskType, Trigger,
};
use cardinal_core::extra::{BPMN_GATEWAY, BPMN_TASK, BPMN_TRIGGER};
use cardinal_core::shapes::Bpmn;
use cardinal_core::{Element, ElementKind};
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// The localized name of trigger `trigger`.
fn trigger_label(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::None => tr!("inspector.bpmn.trigger_none"),
        Trigger::Message => tr!("inspector.bpmn.trigger_message"),
        Trigger::Timer => tr!("inspector.bpmn.trigger_timer"),
        Trigger::Error => tr!("inspector.bpmn.trigger_error"),
    }
}

/// The localized name of gateway kind `gateway`.
fn gateway_label(gateway: Gateway) -> &'static str {
    match gateway {
        Gateway::Exclusive => tr!("inspector.bpmn.exclusive"),
        Gateway::Parallel => tr!("inspector.bpmn.parallel"),
        Gateway::Inclusive => tr!("inspector.bpmn.inclusive"),
    }
}

/// The localized name of task type `task_type`.
fn task_label(task_type: TaskType) -> &'static str {
    match task_type {
        TaskType::None => tr!("inspector.bpmn.task_none"),
        TaskType::User => tr!("inspector.bpmn.task_user"),
        TaskType::Service => tr!("inspector.bpmn.task_service"),
        TaskType::Manual => tr!("inspector.bpmn.task_manual"),
        TaskType::Script => tr!("inspector.bpmn.task_script"),
        TaskType::Send => tr!("inspector.bpmn.task_send"),
        TaskType::Receive => tr!("inspector.bpmn.task_receive"),
    }
}

/// Event positions and their shapes, in picker order.
const POSITIONS: [(Bpmn, &str); 3] = [
    (Bpmn::Start, "bpmn_start"),
    (Bpmn::Intermediate, "bpmn_intermediate"),
    (Bpmn::End, "bpmn_end"),
];

impl Workspace {
    /// The pickers of a BPMN element: position and trigger for events, kind for gateways, type for tasks; empty
    /// for anything else.
    pub(super) fn section_bpmn(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        match part_of(element) {
            Some(k @ (Bpmn::Start | Bpmn::Intermediate | Bpmn::End)) => {
                self.bpmn_event(tokens, element, k, cx)
            }
            Some(Bpmn::Gateway) => {
                let labels: Vec<&str> = Gateway::ALL.iter().map(|g| gateway_label(*g)).collect();
                let at = Gateway::ALL
                    .iter()
                    .position(|g| *g == gateway(element))
                    .unwrap_or(0);
                vec![self.bpmn_pick(
                    tokens,
                    "bpmn-gateway",
                    tr!("inspector.bpmn.gateway"),
                    &labels,
                    at,
                    cx,
                    |element, i| {
                        set_extra(
                            element,
                            BPMN_GATEWAY,
                            Gateway::ALL[i].name(),
                            Gateway::Exclusive.name(),
                        )
                    },
                )]
            }
            Some(Bpmn::Task | Bpmn::Subprocess) => self.bpmn_task(tokens, element, cx),
            _ => Vec::new(),
        }
    }

    /// Position and trigger pickers of BPMN event `element` at position `k`.
    fn bpmn_event(
        &self,
        tokens: &Tokens,
        element: &Element,
        k: Bpmn,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let positions = [
            tr!("inspector.bpmn.start"),
            tr!("inspector.bpmn.intermediate"),
            tr!("inspector.bpmn.end"),
        ];
        let at = POSITIONS.iter().position(|(p, _)| *p == k).unwrap_or(0);
        let position = self.bpmn_pick(
            tokens,
            "bpmn-position",
            tr!("inspector.bpmn.position"),
            &positions,
            at,
            cx,
            |element, i| {
                element.kind = ElementKind::Shape {
                    shape: POSITIONS[i].1.into(),
                };
            },
        );
        let labels: Vec<&str> = Trigger::ALL.iter().map(|g| trigger_label(*g)).collect();
        let at = Trigger::ALL
            .iter()
            .position(|g| *g == trigger(element))
            .unwrap_or(0);
        let kind = self.bpmn_pick(
            tokens,
            "bpmn-trigger",
            tr!("inspector.bpmn.trigger"),
            &labels,
            at,
            cx,
            |e, i| set_extra(e, BPMN_TRIGGER, Trigger::ALL[i].name(), ""),
        );
        vec![position, kind]
    }

    /// A row named `label` with a segmented picker of `labels`, `at` selected, applying `apply` with the picked
    /// index to the selected element.
    #[allow(clippy::too_many_arguments)]
    fn bpmn_pick(
        &self,
        tokens: &Tokens,
        id: &'static str,
        label: &'static str,
        labels: &[&str],
        at: usize,
        cx: &mut Context<Self>,
        apply: fn(&mut Element, usize),
    ) -> AnyElement {
        let ent = cx.entity().downgrade();
        row(
            tokens,
            label,
            ui::segmented(tokens, id, labels, at, move |i, _, cx| {
                if let Some(ent) = ent.upgrade() {
                    ent.update(cx, |this, cx| {
                        this.edit_one(label, cx, |diagram, id| {
                            if let Some(element) = diagram.get_mut(id) {
                                apply(element, i);
                            }
                        })
                    });
                }
            }),
        )
    }

    /// Chips picking the type of BPMN task `element`.
    fn bpmn_task(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let current = task_type(element);
        let chips = TaskType::ALL.into_iter().map(|k| {
            let on = k == current;
            ui::plain_button(SharedString::from(format!("bpmn-task-{}", k.name())))
                .px(px(inset::CONTROL))
                .h(ui::height(ui::Control::Chip))
                .flex()
                .items_center()
                .rounded(ui::radius(ui::Component::Chip))
                .border_1()
                .border_color([tokens.hairline_strong, tokens.accent][on as usize])
                .text_size(ui::text_size(ui::TextRole::Label))
                .text_color([tokens.text_muted, tokens.accent_text][on as usize])
                .child(task_label(k))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_one(tr!("inspector.bpmn.task"), cx, |diagram, id| {
                        if let Some(element) = diagram.get_mut(id) {
                            set_extra(element, BPMN_TASK, k.name(), "");
                        }
                    })
                }))
        });
        vec![
            ui::section_label(tokens, tr!("inspector.bpmn.task")).into_any_element(),
            div()
                .flex()
                .flex_wrap()
                .gap(px(space::TIGHT))
                .pb(px(space::RELATED))
                .children(chips)
                .into_any_element(),
        ]
    }
}
