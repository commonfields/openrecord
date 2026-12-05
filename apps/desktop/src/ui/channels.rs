//! Channels: the accounts the agent works through, as one page that answers
//! three questions in order. What can the agent do for this business right
//! now (a line per job: measure, advertise, publish)? What needs a person
//! (an expired sign-in, a setup left half done)? What else could be connected,
//! and what would it add? Accounts that this workspace cannot connect yet sit
//! at the end, with one explanation instead of a "Why?" on every row.
//!
//! Setup stays in the desktop. Provider sign-in uses a secure system sheet.

use rune::{Cursor, El, col, el, row};

use crate::channel_status::{Row, State};
use crate::icons;
use crate::state::{App, Load};
use crate::theme::{Theme, shadows, type_};
use crate::ui::kit;
use crate::ui::widgets::{Variant, button, failure, ico, label, page_header, skeleton};

/// A service's mark on the web's small tile: muted fill with the control shadow.
pub(crate) fn mark(t: &Theme, key: &str, size: f32) -> El {
    let inner = match crate::channel_marks::for_channel(key) {
        Some(i) => rune::icon(i, size * 0.56).color(t.foreground),
        None if key == "profile:EMAIL" => ico(&icons::MAIL, size * 0.5, t.muted_foreground),
        None => ico(&icons::GLOBE, size * 0.5, t.muted_foreground),
    };
    shadows(
        row()
            .size(size, size)
            .radius(8.0)
            .center()
            .fill(t.accent.alpha(0.7))
            .child(inner),
        &t.control_shadow,
    )
}

/// "Google Search Console and Stripe".
fn names(rows: &[&Row]) -> String {
    let t: Vec<&str> = rows.iter().map(|r| r.title).collect();
    match t.len() {
        0 => String::new(),
        1 => t[0].to_string(),
        n => format!("{} and {}", t[..n - 1].join(", "), t[n - 1]),
    }
}

/// One job the agent does through accounts: how much of it is connected, in a sentence.
fn job(t: &Theme, key: &str, title: &str, can: &str, cannot: &str, rows: &[Row]) -> El {
    let on: Vec<&Row> = rows
        .iter()
        .filter(|r| r.state == Some(State::Connected))
        .collect();
    let broken: Vec<&Row> = rows
        .iter()
        .filter(|r| matches!(r.state, Some(State::Reconnect | State::Choose)))
        .collect();
    let open: Vec<&Row> = rows
        .iter()
        .filter(|r| r.state == Some(State::Available))
        .collect();
    let possible = rows
        .iter()
        .filter(|r| title == "Research sources" || r.state != Some(State::Unavailable))
        .count();
    let (tone, headline) = if !broken.is_empty() {
        (t.partial, format!("{} needs you", names(&broken)))
    } else if !on.is_empty() && open.is_empty() {
        (t.supported, format!("{can} through {}", names(&on)))
    } else if !on.is_empty() {
        (t.supported, format!("{can} through {}", names(&on)))
    } else if possible == 0 {
        (
            t.muted_foreground,
            "Not switched on for this workspace".to_string(),
        )
    } else {
        (t.muted_foreground, cannot.to_string())
    };
    let more = if !broken.is_empty() {
        Some(if on.is_empty() {
            "Nothing works here until it is fixed.".to_string()
        } else {
            format!("{} still works.", names(&on))
        })
    } else if !open.is_empty() && !on.is_empty() {
        Some(format!("{} would add more.", names(&open)))
    } else if !open.is_empty() {
        Some(format!("Connect {} to start.", names(&open)))
    } else {
        None
    };
    // A figure on the canvas, as Home's strip: no card, a hairline on its left.
    (
        col()
            .key(format!("channel-job-{key}"))
            .w(0.0)
            .grow(1.0)
            .min_w(200.0)
            .px(18.0)
            .py(14.0)
            .gap(8.0)
            .border_sides([0.0, 0.0, 0.0, 1.0], t.border)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(el().size(8.0, 8.0).radius(4.0).fill(tone))
                    .child(
                        label(title.to_string(), type_::XS_MEDIUM, t.muted_foreground)
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(label(
                        format!("{} of {possible} connected", on.len()),
                        type_::XS11.features("'tnum' 1"),
                        t.muted_foreground,
                    )),
            )
            .child(
                label(headline, type_::SM_MEDIUM, t.foreground)
                    .wrap()
                    .max_lines(3),
            )
            .children(more.map(|m| label(m, type_::XS, t.muted_foreground).wrap().max_lines(2)))
    )
}

pub fn view(s: &App, t: &Theme) -> El {
    let name = s
        .active_business()
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "this business".into());
    let business = s.active.clone().unwrap_or_default();
    let header = row()
        .w_full()
        .gap(16.0)
        .items_start()
        .child(col().grow(1.0).min_w(0.0).child(page_header(t, "Channels", &format!("The accounts your agent works through for {name}. It reads results from them and changes nothing until you approve it."))))
        .child(checking_button(s, t, "channels-refresh", "Check again"));
    if s.channel_setup.is_some() {
        return col()
            .w_full()
            .gap(20.0)
            .child(header)
            .child(super::channel_setup::view(s, t));
    }
    let status = match &s.channel_status {
        Load::Ready(st) => st,
        Load::Failed(e) => {
            return col().w_full().gap(20.0).child(header).child(failure(
                t,
                "channels-failed",
                e,
                |s: &mut App| s.refresh(),
            ));
        }
        _ => {
            return col()
                .w_full()
                .gap(20.0)
                .child(header)
                .child(label(
                    "Checking your accounts.",
                    type_::XS,
                    t.muted_foreground,
                ))
                .child(skeleton(t, 3));
        }
    };

    // 1. What the agent can do right now.
    let jobs = kit::tiles(vec![
        job(
            t,
            "measure",
            "Measure results",
            "Reading real numbers",
            "Cannot count results yet",
            &status.measure,
        ),
        job(
            t,
            "ads",
            "Ads and listings",
            "Reading and preparing changes",
            "Cannot see ads or listings yet",
            &status.ads,
        ),
        job(
            t,
            "website",
            "Your website",
            "Preparing page changes and posts",
            "Cannot change the website yet",
            &status.website,
        ),
    ]);

    // 2. What needs a person.
    let mut needs = col().w_full().gap(8.0);
    let mut waiting = 0;
    for r in status.rows() {
        let (tone, what, why, action) = match r.state {
            Some(State::Reconnect) => (
                t.wrong,
                format!("{} stopped working", r.title),
                "Its sign-in expired or was revoked, so the agent no longer reads it. Signing in again restores it.",
                "Reconnect",
            ),
            Some(State::Choose) => (
                t.partial,
                format!("{} is signed in but not set up", r.title),
                "Pick the site or account this business uses, and the agent starts reading it.",
                "Finish setup",
            ),
            None => (
                t.partial,
                format!("{} could not be checked", r.title),
                "Its status did not load. Check again in a moment.",
                "Check again",
            ),
            _ => continue,
        };
        waiting += 1;
        let setup_key = r.key;
        let act = button(
            t,
            &format!("channel-need-{}", r.key),
            action,
            Variant::Primary,
        );
        let act = if r.state.is_none() {
            act.on_press(|s: &mut App| s.check_channels())
        } else {
            act.on_press(move |s: &mut App| s.open_channel(setup_key))
        };
        needs = needs.child(kit::callout(
            t,
            &format!("channel-needs-{}", r.key),
            tone,
            what,
            why.to_string(),
            Some(act),
        ));
    }

    let mut c = col().w_full().gap(20.0).child(header).child(jobs);
    if waiting > 0 {
        c = c.child(
            col()
                .w_full()
                .gap(10.0)
                .child(label("Needs you", type_::SM_MEDIUM, t.foreground).role("heading"))
                .child(needs),
        );
    }

    // 3. The accounts, by the job they do.
    for (title, sub, rows) in [
        (
            "Measure results",
            "So the agent can tell what is working, from real numbers.",
            &status.measure,
        ),
        (
            "Ads and listings",
            "The agent reads results and prepares changes for you to approve.",
            &status.ads,
        ),
        (
            "Your website",
            "The agent drafts page changes and posts; each one waits for your approval.",
            &status.website,
        ),
        (
            "Research sources",
            "More data the agent can research with, on your own account. It only reads.",
            &status.research,
        ),
    ] {
        let usable: Vec<&Row> = rows
            .iter()
            .filter(|r| title == "Research sources" || r.state != Some(State::Unavailable))
            .collect();
        if usable.is_empty() {
            continue;
        }
        let mut list = col().w_full();
        for (k, r) in usable.iter().enumerate() {
            if k > 0 {
                list = list.child(el().w_full().h(1.0).fill(t.foreground.alpha(0.07)));
            }
            list = list.child(channel_row(t, &business, r));
        }
        let action = (title == "Research sources").then(|| row().gap(8.0)
            .child(button(t, "local-business-research", "Research local businesses", Variant::Outline)
                .on_press(|s: &mut App| s.ask_agent("Use local_business.plan to help me find and research local businesses. First establish the category, location and my goal. Show the research scope, direct provider connections and billing before running paid lookups. Save the cited findings as an artifact.")))
            .child(button(t, "native-tool-settings", "Registered tools", Variant::Outline).on_press(|s: &mut App| s.open_channel("native_tools"))));
        c = c.child(kit::panel(
            t,
            &format!("channel-group-{title}"),
            title,
            Some(sub.into()),
            action,
            0.0,
            list,
        ));
    }

    // Profiles the homepage links to, as chips.
    let profiles: Vec<&crate::api::Channel> = s
        .channels
        .ready()
        .map(|l| l.iter().filter(|c| c.key.starts_with("profile:")).collect())
        .unwrap_or_default();
    if !profiles.is_empty() {
        let mut chips = row().w_full().gap(8.0).flex_wrap();
        for p in profiles {
            let mut chip = shadows(
                row()
                    .key(format!("profile-{}", p.key))
                    .h(26.0)
                    .px(10.0)
                    .gap(6.0)
                    .radius(13.0)
                    .center_y()
                    .fill(t.accent.alpha(0.7))
                    .hover(t.accent)
                    .child(mark_bare(t, &p.key))
                    .child(label(p.label.clone(), type_::XS, t.foreground)),
                &t.control_shadow,
            );
            if let Some(url) = p.identity.clone().filter(|i| i.starts_with("http")) {
                chip = chip
                    .role("link")
                    .cursor(Cursor::Pointer)
                    .help(url.clone())
                    .on_press_tx(move |s: &mut App, tx| {
                        s.open_link(&url, tx);
                    });
            }
            chips = chips.child(chip);
        }
        c = c.child(kit::panel(t, "channel-profiles", "Found on your website", Some("Profiles your homepage links to. The agent reads them in research but cannot post there.".into()), None, 0.0, chips));
    }

    // 5. What this workspace cannot connect yet, said once.
    let off: Vec<&Row> = status
        .rows()
        .filter(|r| r.state == Some(State::Unavailable))
        .collect();
    if !off.is_empty() {
        let mut marks = row().gap(8.0).center_y();
        for r in &off {
            marks = marks.child(mark(t, r.mark, 26.0));
        }
        c = c.child(
            row()
                .key("channel-off")
                .w_full()
                .py(14.0)
                .gap(14.0)
                .center_y()
                .child(marks)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(label(format!("{} cannot be connected on this workspace yet", names(&off)), type_::SM_13, t.foreground).wrap())
                        .child(label("Its sign-in is not switched on for this OpenRecord workspace. Whoever runs your OpenRecord can turn it on; then you connect your own account here.", type_::XS, t.muted_foreground).wrap()),
                ),
        );
    }
    // Room for the decisions stack in the corner, so it never covers the last row.
    c.child(el().h(72.0))
}

fn mark_bare(t: &Theme, key: &str) -> El {
    match crate::channel_marks::for_channel(key) {
        Some(i) => rune::icon(i, 14.0).color(t.foreground),
        None => ico(&icons::GLOBE, 14.0, t.muted_foreground),
    }
}

/// The same accounts and setup flow as Channels, in a compact side-panel list.
pub fn connections(s: &App, t: &Theme) -> El {
    let list = col()
        .key("channel-connections")
        .w_full()
        .max_w(420.0)
        .gap(2.0);
    if s.general || s.active.is_none() {
        return list.child(
            label(
                "Start a business chat to connect its channels.",
                type_::SM,
                t.muted_foreground,
            )
            .wrap(),
        );
    }
    if s.channel_setup.is_some() {
        return super::channel_setup::view(s, t);
    }
    let mut list = list;
    match &s.channel_status {
        Load::Ready(status) => {
            for r in status.rows() {
                let unavailable = r.state == Some(State::Unavailable);
                let key = r.key;
                let hover_key = format!("connection-{key}");
                let hovered = s.row_hover.as_deref() == Some(hover_key.as_str());
                let action = match r.state {
                    Some(State::Connected) => "Manage",
                    Some(State::Choose) => "Set up",
                    Some(State::Reconnect) => "Reconnect",
                    Some(State::Unavailable) => "Unavailable",
                    None => "Retry",
                    Some(State::Available) => "Connect",
                };
                let act = button(t, &format!("connection-act-{key}"), action, Variant::Ghost)
                    .disabled(unavailable)
                    .on_press(move |s: &mut App| {
                        if unavailable {
                            return;
                        }
                        if let Some(row) = s
                            .channel_status
                            .ready()
                            .and_then(|status| status.rows().find(|r| r.key == key))
                        {
                            if row.state.is_none() {
                                s.refresh();
                            } else {
                                s.open_channel(key);
                            }
                        }
                    });
                let card = row()
                    .key(hover_key.clone())
                    .w_full()
                    .h(44.0)
                    .px(10.0)
                    .gap(12.0)
                    .radius(6.0)
                    .center_y()
                    .on_hover_change(super::widgets::track_hover(hover_key))
                    .child(mark_bare(t, r.mark))
                    .child(
                        label(r.title, type_::XS_MEDIUM, t.foreground)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(act);
                list = list.child(super::widgets::highlight(t, card, hovered, false));
            }
        }
        Load::Failed(e) => list = list.child(label(e, type_::XS, t.wrong).wrap()),
        _ => list = list.child(skeleton(t, 3)),
    }
    let hovered = s.row_hover.as_deref() == Some("connections-refresh");
    let refresh = row()
        .key("connections-refresh")
        .w_full()
        .h(44.0)
        .px(10.0)
        .gap(12.0)
        .radius(6.0)
        .center_y()
        .role("button")
        .label(if s.channels_checking {
            "Checking the accounts"
        } else {
            "Check again"
        })
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_hover_change(super::widgets::track_hover("connections-refresh".into()))
        .on_press(|s: &mut App| s.check_channels())
        .child(if s.channels_checking {
            let spin = ico(&icons::LOADER, 14.0, t.foreground);
            if s.prefs.reduce_motion {
                spin
            } else {
                spin.looping(rune::LoopSpec::rotation(1.2))
            }
        } else {
            ico(&icons::REFRESH_CW, 14.0, t.foreground)
        })
        .child(label(
            if s.channels_checking {
                "Checking…"
            } else {
                "Check again"
            },
            type_::XS_MEDIUM,
            t.foreground,
        ));
    col()
        .w_full()
        .items_center()
        .pt(super::agent::home_stack_top(s))
        .child(list.child(super::widgets::highlight(t, refresh, hovered, false)))
}

/// One account: its mark and name, whether it is connected and to what, what
/// the agent gets from it, and the one action its state calls for.
fn channel_row(t: &Theme, _business: &str, r: &Row) -> El {
    let key = r.key.to_string();
    let setup_key = r.key;
    let (dot, state_text, action, variant) = match r.state {
        Some(State::Connected) => (
            t.supported,
            r.identity
                .as_ref()
                .map(|i| format!("Connected to {i}"))
                .unwrap_or_else(|| "Connected".into()),
            "Manage",
            Variant::Outline,
        ),
        Some(State::Choose) => (
            t.partial,
            "Signed in, setup not finished".to_string(),
            "Finish setup",
            Variant::Primary,
        ),
        Some(State::Reconnect) => (
            t.wrong,
            "Sign-in expired".to_string(),
            "Reconnect",
            Variant::Primary,
        ),
        Some(State::Available) => (
            t.muted_foreground.alpha(0.5),
            "Not connected".to_string(),
            "Connect",
            Variant::Primary,
        ),
        _ => (
            t.partial,
            "Status could not load".to_string(),
            "Check again",
            Variant::Outline,
        ),
    };
    let act = button(t, &format!("channel-act-{key}"), action, variant).min_w(104.0);
    let act = if r.state.is_none() {
        act.on_press(|s: &mut App| s.check_channels())
    } else {
        act.on_press(move |s: &mut App| s.open_channel(setup_key))
    };
    row()
        .key(format!("channel-row-{key}"))
        .w_full()
        .py(14.0)
        .gap(14.0)
        .center_y()
        .child(mark(t, r.mark, 36.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(label(r.title, type_::SM_MEDIUM, t.foreground))
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .min_w(0.0)
                                .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
                                .child(label(state_text, type_::XS, t.muted_foreground).truncate()),
                        ),
                )
                .child(
                    label(r.purpose, type_::XS, t.muted_foreground)
                        .wrap()
                        .max_lines(2),
                ),
        )
        .child(act)
}

/// "Check again", which turns its loader and says "Checking…" until the accounts are back.
fn checking_button(s: &App, t: &Theme, key: &str, text: &str) -> El {
    let busy = s.channels_checking;
    let ink = t.foreground;
    let spin = ico(&icons::LOADER, 14.0, ink);
    let spin = if s.prefs.reduce_motion {
        spin
    } else {
        spin.looping(rune::LoopSpec::rotation(1.2))
    };
    let b = row()
        .key(key.to_string())
        .h(32.0)
        .px(12.0)
        .gap(6.0)
        .radius(8.0)
        .center_y()
        .border(1.0, t.border)
        .fill(t.card)
        .hover(t.accent)
        .role("button")
        .label(if busy { "Checking the accounts" } else { text })
        .focusable(!busy)
        .disabled(busy)
        .cursor(if busy {
            Cursor::Default
        } else {
            Cursor::Pointer
        })
        .live_region(rune::LiveRegion::Polite)
        .on_press(|s: &mut App| s.check_channels())
        .child(if busy {
            spin
        } else {
            ico(&icons::REFRESH_CW, 14.0, ink)
        })
        .child(label(
            if busy { "Checking…" } else { text },
            rune::TextStyle::new(13.0, 500.0).lh(18.0),
            ink,
        ));
    shadows(b, &t.control_shadow)
}
