//! Settings' Account card in the glass look, as the mockup's: who plays now (a big head, the
//! name, how), and the Microsoft card beside it with its white Sign in with Microsoft button.
//!
//! Not in the mockup, kept in its patterns: the Microsoft accounts already signed in (in the
//! Microsoft card, with Play as, Refresh and Sign out), the sign-in's code, progress and problems.

use super::*;
use crate::glass_ui::{self as ui, white, Tone};
use horizon_theme::glass::{ink, radius};

impl Launcher {
    pub(super) fn glass_account(&mut self, cx: &mut Context<Self>) -> Div {
        let wide = self.window_width >= crate::glass_home::WIDE;
        let left = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(self.glass_who_plays().p(px(20.)))
            .child(self.glass_offline_card(cx));
        let right = self.glass_microsoft_card(cx);
        if wide {
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(12.))
                .child(left.flex_1().min_w(px(280.)))
                .child(right.flex_none().w(px(360.)))
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(left.w_full().min_w_0())
                .child(right.w_full())
        }
    }

    pub(super) fn add_offline_from_input(&mut self) {
        let candidate = self.offline_input.text().trim().to_owned();
        let mut accounts = Accounts::load();
        match accounts
            .add_offline(&candidate)
            .and_then(|_| accounts.save())
        {
            Ok(()) => {
                self.accounts = accounts;
                self.offline_input.set(String::new());
                self.offline_error = None;
                self.account_menu = false;
            }
            Err(e) => self.offline_error = Some(e),
        }
    }

    pub(super) fn select_offline_player(&mut self, name: &str) {
        let mut accounts = Accounts::load();
        match accounts.select_offline(name).and_then(|()| accounts.save()) {
            Ok(()) => {
                self.accounts = accounts;
                self.offline_error = None;
                self.account_menu = false;
            }
            Err(e) => self.offline_error = Some(e),
        }
    }

    pub(super) fn remove_offline_player(&mut self, name: &str) {
        let mut accounts = Accounts::load();
        if accounts.remove_offline(name) {
            match accounts.save() {
                Ok(()) => {
                    horizon_launcher::skins::remove_all(&backend::data_dir(), name);
                    self.profile_heads.invalidate_offline(name);
                    self.accounts = accounts;
                    self.offline_error = None;
                }
                Err(e) => self.offline_error = Some(e),
            }
        }
    }

    fn toggle_offline_model(&mut self, name: &str) {
        let mut accounts = Accounts::load();
        let next = accounts.offline_model(name).toggled();
        match accounts
            .set_offline_model(name, next)
            .and_then(|()| accounts.save())
        {
            Ok(()) => {
                self.accounts = accounts;
                self.offline_error = None;
            }
            Err(e) => self.offline_error = Some(e),
        }
    }

    fn pick_offline_texture(&mut self, name: String, is_cape: bool, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = paths.await {
                if let Some(src) = paths.pop() {
                    let _ = this.update(cx, |this, cx| {
                        let data_dir = backend::data_dir();
                        let res = if is_cape {
                            horizon_launcher::skins::set_cape(&data_dir, &name, &src)
                        } else {
                            horizon_launcher::skins::set_skin(&data_dir, &name, &src)
                        };
                        match res {
                            Ok(_) => {
                                if !is_cape {
                                    this.profile_heads.invalidate_offline(&name);
                                }
                                this.offline_error = None;
                            }
                            Err(e) => this.offline_error = Some(e),
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn clear_offline_texture(&mut self, name: &str, is_cape: bool) {
        let data_dir = backend::data_dir();
        let res = if is_cape {
            horizon_launcher::skins::clear_cape(&data_dir, name)
        } else {
            horizon_launcher::skins::clear_skin(&data_dir, name)
        };
        match res {
            Ok(()) => {
                if !is_cape {
                    self.profile_heads.invalidate_offline(name);
                }
                self.offline_error = None;
            }
            Err(e) => self.offline_error = Some(e),
        }
    }

    /// Offline player names card: select, add, remove, and configure Skin/Cape.
    fn glass_offline_card(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let soft = self.look.accent_soft;
        let focused = self.offline_focused;
        let data_dir = backend::data_dir();
        let active_offline = self
            .accounts
            .selected()
            .is_none()
            .then(|| self.accounts.offline_name().map(str::to_owned))
            .flatten();

        let mut list = div().flex().flex_col().gap(px(6.));
        for (i, name) in self.accounts.offline.clone().into_iter().enumerate() {
            let active = active_offline.as_deref() == Some(name.as_str());
            let has_skin = horizon_launcher::skins::has_skin(&data_dir, &name);
            let has_cape = horizon_launcher::skins::has_cape(&data_dir, &name);
            let model = self.accounts.offline_model(&name);
            let pick_name = name.clone();
            let remove_name = name.clone();
            let skin_pick_name = name.clone();
            let skin_clear_name = name.clone();
            let model_name = name.clone();
            let cape_pick_name = name.clone();
            let cape_clear_name = name.clone();

            let mut actions = div().flex().items_center().gap(px(6.));
            if !active {
                actions = actions.child(
                    ui::quiet(format!("offline-use-{i}"), tr("Use"), 32., &t).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.select_offline_player(&pick_name);
                            cx.notify();
                        }),
                    ),
                );
            }
            actions = actions.child(
                ui::quiet(format!("offline-del-{i}"), tr("Remove"), 32., &t).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.remove_offline_player(&remove_name);
                        cx.notify();
                    },
                )),
            );

            let mut look_controls = div().flex().flex_wrap().items_center().gap(px(6.)).child(
                ui::quiet(
                    format!("offline-skin-{i}"),
                    if has_skin {
                        tr("Change skin…")
                    } else {
                        tr("Skin…")
                    },
                    28.,
                    &t,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.pick_offline_texture(skin_pick_name.clone(), false, cx);
                })),
            );
            if has_skin {
                look_controls = look_controls
                    .child(
                        ui::quiet(
                            format!("offline-model-{i}"),
                            if model == horizon_launcher::skins::SkinModel::Slim {
                                tr("Model: Slim")
                            } else {
                                tr("Model: Classic")
                            },
                            28.,
                            &t,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.toggle_offline_model(&model_name);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        ui::quiet(format!("offline-skin-clear-{i}"), tr("Clear skin"), 28., &t)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.clear_offline_texture(&skin_clear_name, false);
                                cx.notify();
                            })),
                    );
            }
            look_controls = look_controls.child(
                ui::quiet(
                    format!("offline-cape-{i}"),
                    if has_cape {
                        tr("Change cape…")
                    } else {
                        tr("Cape…")
                    },
                    28.,
                    &t,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.pick_offline_texture(cape_pick_name.clone(), true, cx);
                })),
            );
            if has_cape {
                look_controls = look_controls.child(
                    ui::quiet(format!("offline-cape-clear-{i}"), tr("Clear cape"), 28., &t)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.clear_offline_texture(&cape_clear_name, true);
                            cx.notify();
                        })),
                );
            }

            let top =
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .min_w_0()
                            .child(
                                div()
                                    .size(px(28.))
                                    .rounded(px(7.))
                                    .overflow_hidden()
                                    .child(self.profile_heads.draw_offline(
                                        &name,
                                        28.,
                                        7.,
                                        self.scale,
                                        &t,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .min_w_0()
                                    .child(
                                        ui::text(14., FontWeight::MEDIUM, ink::FULL)
                                            .truncate()
                                            .child(name),
                                    )
                                    .when(active, |d| {
                                        d.child(ui::dot(Tone::Live)).child(
                                            ui::text(12., FontWeight::NORMAL, ink::QUIET)
                                                .text_color(ui::color(soft))
                                                .child(tr("Active")),
                                        )
                                    }),
                            ),
                    )
                    .child(actions);

            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(radius::CONTROL))
                    .bg(white(if active { 0.08 } else { 0.03 }))
                    .child(top)
                    .child(look_controls),
            );
        }

        let field = div()
            .id("offline-name-input")
            .track_focus(&self.offline_focus)
            .child(crate::pad_nav::field(&self.offline_focus))
            .flex()
            .items_center()
            .flex_1()
            .h(px(38.))
            .px(px(12.))
            .rounded(px(radius::CONTROL))
            .overflow_hidden()
            .border_1()
            .border_color(if focused {
                ui::color(soft)
            } else {
                white(0.08)
            })
            .bg(white(0.04))
            .font_family(theme::MONO)
            .text_size(px(13.))
            .cursor_text()
            .child(line_edit::content(
                &self.offline_input,
                &t,
                focused,
                false,
                false,
                tr("Offline name (1–16 chars)"),
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                window.focus(&this.offline_focus, cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match line_edit::handle(&mut this.offline_input, ev, cx) {
                    line_edit::Key::Pass => return,
                    line_edit::Key::Escape => window.blur(cx),
                    line_edit::Key::Enter => this.add_offline_from_input(),
                    line_edit::Key::Edited => this.offline_error = None,
                    _ => {}
                }
                cx.stop_propagation();
                cx.notify();
            }));
        let field = line_edit::mouse(field, cx, |this| &mut this.offline_input);

        let add_btn = ui::solid("offline-add", tr("Add"), 38., 13.5, &t)
            .px(px(18.))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.add_offline_from_input();
                cx.notify();
            }));

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(16.))
            .bg(white(0.045))
            .p(px(20.))
            .child(
                ui::text(16., FontWeight::SEMIBOLD, ink::FULL).child(tr("Offline players")),
            )
            .child(
                ui::text(13., FontWeight::NORMAL, 0.65).child(tr(
                    "Choose the player name passed with --name when playing without a Microsoft account.",
                )),
            )
            .when(!self.accounts.offline.is_empty(), |d| d.child(list))
            .child(div().flex().items_center().gap(px(8.)).child(field).child(add_btn))
            .children(self.offline_error.clone().map(|e| {
                ui::text(12.5, FontWeight::NORMAL, ink::FULL)
                    .text_color(t.danger)
                    .child(e)
            }))
    }

    /// The player now.
    fn glass_who_plays(&self) -> Div {
        let t = self.theme;
        enum WhoHead {
            Online(String),
            Offline(String),
            Empty,
        }
        let (who_head, name, status) = match self.accounts.selected() {
            Some(a) => (
                WhoHead::Online(a.uuid.clone()),
                a.name.clone(),
                (Tone::Live, tr("Microsoft account · online servers too")),
            ),
            None => match self.accounts.offline_name() {
                Some(offline) => (
                    WhoHead::Offline(offline.to_string()),
                    offline.to_string(),
                    (
                        Tone::Live,
                        tr("Offline player · singleplayer & offline servers"),
                    ),
                ),
                None => (
                    WhoHead::Empty,
                    tr("Offline (auto name)").to_string(),
                    (
                        Tone::Off,
                        tr("Add an offline name below or sign in with Microsoft."),
                    ),
                ),
            },
        };
        let head = div()
            .flex_none()
            .size(px(56.))
            .child(match &who_head {
                WhoHead::Online(uuid) => self
                    .profile_heads
                    .draw(Some(uuid.as_str()), 56., 14., self.scale, &t),
                WhoHead::Offline(offline) => self
                    .profile_heads
                    .draw_offline(offline, 56., 14., self.scale, &t),
                WhoHead::Empty => self.profile_heads.draw(None, 56., 14., self.scale, &t),
            });
        let header = div().flex().items_center().gap(px(16.)).child(head).child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(10.))
                .child(
                    div()
                        .font_family(horizon_theme::glass::DISPLAY_FONT)
                        .font_weight(FontWeight::SEMIBOLD)
                        // A compact summary: the top bar and the account rows name the
                        // player too, so this is no page headline.
                        .text_size(px(22.))
                        .line_height(px(28.))
                        .text_color(white(ink::FULL))
                        .truncate()
                        .child(name),
                )
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .child(ui::dot(status.0).mt(px(7.)))
                        .child(
                            ui::text(14., FontWeight::NORMAL, 0.65)
                                .flex_1()
                                .min_w_0()
                                .line_height(px(21.))
                                .child(status.1),
                        ),
                ),
        );

        div().flex().flex_col().child(header)
    }

    /// The Microsoft card: the accounts signed in here, then adding one (the mockup's card).
    fn glass_microsoft_card(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let has_accounts = !self.accounts.accounts.is_empty();
        let (rows, _) = if has_accounts {
            ui::flat_rows(|| self.microsoft_rows(cx))
        } else {
            (div(), 0)
        };
        let (title, detail, action) = self.sign_in_parts(cx);
        let configured = account::client_id().is_some();
        let idle = self.sign_in_state.is_none()
            || matches!(self.sign_in_state, Some(SignInState::Done(_)));
        let first = !has_accounts && self.sign_in_target.is_none();
        let heading = if first {
            tr("Play online with your Microsoft account").to_string()
        } else {
            title
        };
        let note: AnyElement = if first && configured && self.sign_in_state.is_none() {
            div()
                .child(tr(
                    "Sign in with the account that owns Minecraft: Java Edition. Your name and \
                     skin come along to online servers, like in other launchers.",
                ))
                .into_any_element()
        } else {
            detail.into_any_element()
        };
        // Adding an account is the mockup's white button; signing one in again, the code,
        // the waiting and a needed restart keep their own buttons.
        let adds = idle && self.sign_in_target.is_none() && !self.sign_in_needs_restart();
        let button: Option<AnyElement> = if configured && adds {
            Some(
                keyboard(
                    div()
                        .id("glass-sign-in")
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(10.))
                        .h(px(48.))
                        .w_full()
                        .mt(px(24.))
                        .rounded(px(radius::ROW))
                        .bg(gpui::white())
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.9))
                        .font_family(horizon_theme::glass::FONT)
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0x100a1f))
                        .child(microsoft::logo(18.))
                        .child(tr("Sign in with Microsoft")),
                    &t,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.start_sign_in();
                    cx.notify();
                }))
                .into_any_element(),
            )
        } else {
            action.map(|a| div().mt(px(20.)).child(a).into_any_element())
        };
        div()
            .flex()
            .flex_col()
            .rounded(px(16.))
            .bg(white(0.045))
            .p(px(24.))
            .when(has_accounts, |d| {
                d.child(rows.mx(px(-16.)).mt(px(-16.)).mb(px(16.)))
            })
            .child(microsoft::logo(36.))
            .child(
                div()
                    .mt(px(20.))
                    .font_family(horizon_theme::glass::DISPLAY_FONT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(22.))
                    .line_height(px(27.5))
                    .text_color(white(ink::FULL))
                    .child(heading),
            )
            .child(
                ui::text(14., FontWeight::NORMAL, 0.65)
                    .mt(px(8.))
                    .line_height(px(21.7))
                    .child(note),
            )
            .children(button)
            .when(configured, |d| {
                d.child(
                    ui::text(12., FontWeight::NORMAL, 0.45)
                        .mt(px(12.))
                        .line_height(px(18.))
                        .child(tr(
                            "Microsoft's own page opens in your browser. Horizon never sees your \
                             password.",
                        )),
                )
            })
    }
}
