use freya::prelude::*;
use freya::query::{MutationCapability, MutationStateData, UseMutation};

use crate::components::{Button, Icon, IconType, OverlayPopup, TextInput};
use crate::hooks::{
    AddElyAccountKeys, mutation_is_running, mutation_ok, use_add_ely_account,
};
use crate::i18n::t;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;

/// The Ely.by sign-in sheet. Each place that offers "Add Ely.by account" owns
/// the `open` state and renders this next to its content.
#[derive(PartialEq)]
pub struct ElyLoginDialog {
    pub open: State<bool>,
}

impl Component for ElyLoginDialog {
    fn render(&self) -> impl IntoElement {
        let mut open = self.open;
        let add = use_add_ely_account();

        let mut username = use_state(String::new);
        let mut password = use_state(String::new);

        let pending = mutation_is_running(&add);
        let error = mutation_message(&add);
        let finished = mutation_ok(&add).is_some();

        use_side_effect(move || {
            if !finished || !*open.peek() {
                return;
            }
            username.set(String::new());
            password.set(String::new());
            open.set(false);
        });

        if !*open.read() {
            return rect().into_element();
        }

        let submit = move |_| {
            if pending {
                return;
            }
            let name = username.peek().trim().to_string();
            let secret = password.peek().clone();
            if name.is_empty() || secret.is_empty() {
                return;
            }
            add.mutate(AddElyAccountKeys {
                username: name,
                password: secret,
            });
        };

        OverlayPopup::new()
            .on_close(move |_| open.set(false))
            .child(
                rect()
                    .width(Size::window_percent(100.))
                    .height(Size::window_percent(100.))
                    .center()
                    .child(
                        rect()
                            .vertical()
                            .width(Size::px(420.))
                            .max_width(Size::window_percent(92.))
                            .spacing(14.)
                            .padding(Gaps::new_all(20.))
                            .corner_radius(rounded(16.))
                            .background(colors::page_elevated())
                            .border(border_all_color(1., colors::component_border()))
                            .child(
                                label()
                                    .text(t("oneclient.settings.accounts.ely.title"))
                                    .font_size(text_size(18.))
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(6.)
                                    .child(field_label(t(
                                        "oneclient.settings.accounts.ely.email",
                                    )))
                                    .child(
                                        TextInput::new(username).placeholder(t(
                                            "oneclient.settings.accounts.ely.email_placeholder",
                                        )),
                                    ),
                            )
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(6.)
                                    .child(field_label(t(
                                        "oneclient.settings.accounts.ely.password",
                                    )))
                                    .child(
                                        TextInput::new(password)
                                            .password()
                                            .placeholder(t(
                                                "oneclient.settings.accounts.ely.password_placeholder",
                                            )),
                                    ),
                            )
                            .child(hint_line(
                                IconType::InfoCircle,
                                t("oneclient.settings.accounts.ely.two_factor").to_string(),
                                colors::fg_secondary(),
                            ))
                            .map(error, |el, message| {
                                el.child(hint_line(
                                    IconType::AlertTriangle,
                                    message,
                                    colors::danger(),
                                ))
                            })
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .main_align(Alignment::End)
                                    .spacing(8.)
                                    .child(
                                        Button::new()
                                            .ghost()
                                            .on_press(move |_| open.set(false))
                                            .text(t("oneclient.common.cancel")),
                                    )
                                    .child(
                                        Button::new()
                                            .primary()
                                            .enabled(!pending)
                                            .on_press(submit)
                                            .child(Icon::new(IconType::Globe01).size(16.))
                                            .text(if pending {
                                                t("oneclient.settings.accounts.ely.signing_in")
                                            } else {
                                                t("oneclient.settings.accounts.ely.confirm")
                                            }),
                                    ),
                            ),
                    ),
            )
            .into_element()
    }
}

/// Like `mutation_error`, but stringifies the error immediately so the error
/// type does not need to be `Clone` (`LauncherError` is not).
fn mutation_message<M: MutationCapability>(mutation: &UseMutation<M>) -> Option<String>
where
    M::Err: std::fmt::Display,
{
    match &*mutation.read().state() {
        MutationStateData::Settled { res: Err(err), .. } => Some(err.to_string()),
        MutationStateData::Loading {
            res: Some(Err(err)),
        } => Some(err.to_string()),
        _ => None,
    }
}

fn field_label(text: &str) -> impl IntoElement {
    label()
        .text(text.to_string())
        .font_size(text_size(11.))
        .font_weight(FontWeight::MEDIUM)
        .color(colors::fg_secondary())
        .into_element()
}

fn hint_line(icon: IconType, text: String, color: Color) -> impl IntoElement {
    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(6.)
        .child(Icon::new(icon).size(13.).color(color))
        .child(
            label()
                .text(text)
                .font_size(text_size(12.))
                .width(Size::flex(1.0))
                .color(color),
        )
        .into_element()
}
