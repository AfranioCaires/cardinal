use super::*;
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

/// The localized name of trigger `t`.
fn trigger_label(t: Trigger) -> &'static str {
    match t {
        Trigger::None => tr!("inspector.bpmn.trigger_none"),
        Trigger::Message => tr!("inspector.bpmn.trigger_message"),
        Trigger::Timer => tr!("inspector.bpmn.trigger_timer"),
        Trigger::Error => tr!("inspector.bpmn.trigger_error"),
    }
}

/// The localized name of gateway kind `g`.
fn gateway_label(g: Gateway) -> &'static str {
    match g {
        Gateway::Exclusive => tr!("inspector.bpmn.exclusive"),
        Gateway::Parallel => tr!("inspector.bpmn.parallel"),
        Gateway::Inclusive => tr!("inspector.bpmn.inclusive"),
    }
}

/// The localized name of task type `t`.
fn task_label(t: TaskType) -> &'static str {
    match t {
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
        t: &Tokens,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        match part_of(e) {
            Some(k @ (Bpmn::Start | Bpmn::Intermediate | Bpmn::End)) => {
                self.bpmn_event(t, e, k, cx)
            }
            Some(Bpmn::Gateway) => {
                let labels: Vec<&str> = Gateway::ALL.iter().map(|g| gateway_label(*g)).collect();
                let at = Gateway::ALL
                    .iter()
                    .position(|g| *g == gateway(e))
                    .unwrap_or(0);
                vec![self.bpmn_pick(
                    t,
                    "bpmn-gateway",
                    tr!("inspector.bpmn.gateway"),
                    &labels,
                    at,
                    cx,
                    |e, i| {
                        set_extra(
                            e,
                            BPMN_GATEWAY,
                            Gateway::ALL[i].name(),
                            Gateway::Exclusive.name(),
                        )
                    },
                )]
            }
            Some(Bpmn::Task | Bpmn::Subprocess) => self.bpmn_task(t, e, cx),
            _ => Vec::new(),
        }
    }

    /// Position and trigger pickers of BPMN event `e` at position `k`.
    fn bpmn_event(
        &self,
        t: &Tokens,
        e: &Element,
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
            t,
            "bpmn-position",
            tr!("inspector.bpmn.position"),
            &positions,
            at,
            cx,
            |e, i| {
                e.kind = ElementKind::Shape {
                    shape: POSITIONS[i].1.into(),
                };
            },
        );
        let labels: Vec<&str> = Trigger::ALL.iter().map(|g| trigger_label(*g)).collect();
        let at = Trigger::ALL
            .iter()
            .position(|g| *g == trigger(e))
            .unwrap_or(0);
        let kind = self.bpmn_pick(
            t,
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
        t: &Tokens,
        id: &'static str,
        label: &'static str,
        labels: &[&str],
        at: usize,
        cx: &mut Context<Self>,
        apply: fn(&mut Element, usize),
    ) -> AnyElement {
        let ent = cx.entity().downgrade();
        row(
            t,
            label,
            ui::segmented(t, id, labels, at, move |i, _, cx| {
                let _ = ent.update(cx, |this, cx| {
                    this.edit_one(label, cx, |d, id| {
                        if let Some(e) = d.get_mut(id) {
                            apply(e, i);
                        }
                    })
                });
            }),
        )
    }

    /// Chips picking the type of BPMN task `e`.
    fn bpmn_task(&self, t: &Tokens, e: &Element, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let current = task_type(e);
        let hov = t.hover;
        let chips = TaskType::ALL.into_iter().map(|k| {
            let on = k == current;
            div()
                .id(SharedString::from(format!("bpmn-task-{}", k.name())))
                .px(px(7.0))
                .h(px(22.0))
                .flex()
                .items_center()
                .rounded(px(4.0))
                .border_1()
                .border_color([t.hairline_strong, t.accent][on as usize])
                .text_size(px(11.5))
                .text_color([t.text_muted, t.accent_text][on as usize])
                .cursor_pointer()
                .when(!on, |d| d.hover(move |s| s.bg(hov)))
                .child(task_label(k))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_one(tr!("inspector.bpmn.task"), cx, |d, id| {
                        if let Some(e) = d.get_mut(id) {
                            set_extra(e, BPMN_TASK, k.name(), "");
                        }
                    })
                }))
        });
        vec![
            ui::section_label(t, tr!("inspector.bpmn.task")).into_any_element(),
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .pb(px(6.0))
                .children(chips)
                .into_any_element(),
        ]
    }
}
