use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_kit_assets::IconName;

use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::Workspace;

/// A font, icon set or library the app ships, with where it comes from and the text of its license when it ships one.
struct Credit {
    name: &'static str,
    license: &'static str,
    link: &'static str,
    text: Option<&'static str>,
}

const fn credit(
    name: &'static str,
    license: &'static str,
    link: &'static str,
    text: Option<&'static str>,
) -> Credit {
    Credit {
        name,
        license,
        link,
        text,
    }
}

const FONTS: [Credit; 5] = [
    credit(
        "Inter",
        "OFL 1.1",
        "github.com/rsms/inter",
        Some(include_str!("../../../assets/fonts/Inter-LICENSE.txt")),
    ),
    credit(
        "Geist",
        "OFL 1.1",
        "github.com/vercel/geist-font",
        Some(include_str!("../../../assets/fonts/Geist-OFL.txt")),
    ),
    credit(
        "Fragment Mono",
        "OFL 1.1",
        "github.com/weiweihuanghuang/fragment-mono",
        Some(include_str!("../../../assets/fonts/FragmentMono-OFL.txt")),
    ),
    credit(
        "Fira Mono",
        "OFL 1.1",
        "github.com/mozilla/Fira",
        Some(include_str!("../../../assets/fonts/FiraMono-LICENSE.txt")),
    ),
    credit(
        "Excalifont",
        "OFL 1.1",
        "excalidraw.com",
        Some(include_str!("../../../assets/fonts/Excalifont-OFL.txt")),
    ),
];

const ICONS: [Credit; 6] = [
    credit(
        "Kubai Icons",
        "MIT",
        "icons.kubai.design",
        Some(include_str!("../../../assets/ui-icons/LICENSE.txt")),
    ),
    credit("Simple Icons", "CC0 1.0", "simpleicons.org", None),
    credit(
        "Phosphor Icons",
        "MIT",
        "github.com/phosphor-icons/core",
        None,
    ),
    credit(
        "Kubernetes Icons (The Kubernetes Authors)",
        "CC BY 4.0",
        "github.com/kubernetes/community/tree/main/icons",
        None,
    ),
    credit(
        "AWS Architecture Icons",
        "AWS",
        "aws.amazon.com/architecture/icons",
        None,
    ),
    credit(
        "Azure Public Service Icons",
        "Microsoft",
        "learn.microsoft.com/azure/architecture/icons",
        None,
    ),
];

const LIBRARIES: [Credit; 2] = [
    credit("GPUI", "Apache 2.0", "gpui.rs", None),
    credit(
        "GPUI Component",
        "Apache 2.0",
        "github.com/longbridge/gpui-component",
        None,
    ),
];

impl Workspace {
    /// Opens the license text of credit `name`, or closes it when it is the open one.
    pub(crate) fn toggle_credit(&mut self, name: &'static str, cx: &mut Context<Self>) {
        self.settings_credit = (self.settings_credit != Some(name)).then_some(name);
        cx.notify();
    }

    fn credit_row(
        &self,
        tokens: &Tokens,
        credit: &'static Credit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.settings_credit == Some(credit.name) && credit.text.is_some();
        let link = credit.link;
        div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .h(px(38.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        ui::plain_button(SharedString::from(format!("credit-{}", credit.name)))
                            .h(px(32.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .items_center()
                            .justify_start()
                            .gap(px(8.0))
                            .accessibility_label(SharedString::from(credit.name))
                            .toggled(open)
                            .when(credit.text.is_some(), |b| {
                                b.on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_credit(credit.name, cx)
                                }))
                            })
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().w(px(14.0)).flex_none().when(
                                        credit.text.is_some(),
                                        |d| {
                                            d.child(ui::icon_sized(
                                                if open {
                                                    IconName::ChevronDown
                                                } else {
                                                    IconName::ChevronRight
                                                },
                                                tokens.text_muted,
                                                ui::IconSize::Small,
                                            ))
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(credit.name),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .h(px(20.0))
                            .px(px(6.0))
                            .flex()
                            .items_center()
                            .rounded(px(4.0))
                            .bg(tokens.recessed)
                            .font_family(MONO_FONT)
                            .text_size(px(11.0))
                            .text_color(tokens.text_muted)
                            .child(credit.license),
                    )
                    .child(
                        ui::plain_button(SharedString::from(format!(
                            "credit-link-{}",
                            credit.name
                        )))
                        .h(px(26.0))
                        .px(px(6.0))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(12.0))
                        .text_color(tokens.text_muted)
                        .accessibility_label(SharedString::from(format!(
                            "{} {link}",
                            tr!("settings.credits.open_link")
                        )))
                        .on_click(move |_, _, cx| cx.open_url(&format!("https://{link}")))
                        .child(link)
                        .child(ui::icon_sized(
                            IconName::ExternalLink,
                            tokens.text_muted,
                            ui::IconSize::Inline,
                        )),
                    ),
            )
            .when_some(credit.text.filter(|_| open), |d, text| {
                d.child(
                    div()
                        .mb(px(10.0))
                        .p(px(14.0))
                        .rounded(px(8.0))
                        .bg(tokens.panel)
                        .font_family(MONO_FONT)
                        .text_size(px(11.0))
                        .line_height(px(17.0))
                        .child(SharedString::from(text)),
                )
            })
            .into_any_element()
    }

    fn credit_group(
        &self,
        tokens: &Tokens,
        heading: &'static str,
        credits: &'static [Credit],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .pt(px(22.0))
                    .pb(px(4.0))
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading),
            )
            .children(credits.iter().map(|c| self.credit_row(tokens, c, cx)))
            .into_any_element()
    }

    /// Fonts, icons and libraries with their licenses; a row opens the license text it ships.
    pub(super) fn settings_credits(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("settings-credits")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(28.0))
                    .pb(px(12.0))
                    .child(self.credit_group(tokens, tr!("settings.credits.fonts"), &FONTS, cx))
                    .child(self.credit_group(tokens, tr!("settings.credits.icons"), &ICONS, cx))
                    .child(self.credit_group(
                        tokens,
                        tr!("settings.credits.libraries"),
                        &LIBRARIES,
                        cx,
                    ))
                    .child(
                        div()
                            .pt(px(14.0))
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(tokens.text_muted)
                            .child(tr!("settings.credits.trademarks")),
                    ),
            )
            .into_any_element()
    }
}
