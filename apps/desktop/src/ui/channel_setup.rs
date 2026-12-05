//! Channel setup expands in the page. No web application links or drawers.
use super::widgets::{Variant, button, label};
use crate::{
    channel_setup::{Action, Kind},
    state::{App, Load},
    theme::{Theme, type_},
};
use rune::{El, col, row};
use rune_kit::{TextInput, TextArea};

pub fn view(s: &App, t: &Theme) -> El {
    let p = s.channel_setup.as_ref().expect("channel setup");
    let mut body = col()
        .key("channel-setup")
        .w_full()
        .padding(20.0)
        .gap(12.0)
        .fill(t.accent.alpha(0.25));
    let mut actions = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            label(
                match p.kind {
                    Kind::NativeTools => "Registered tools",
                    Kind::NativeApi => "Import a direct API",
                    Kind::NativeCredentials => "Connect a provider",
                    Kind::NativeActions => "Review exact API requests",
                    Kind::ResearchDataset => "Import research data",
                    Kind::ResearchExport => "Export research CSV",
                    Kind::ResearchBilling => "Research credits and budget",
                    Kind::WordPress => "WordPress",
                    Kind::Webflow => "Webflow",
                    Kind::Research(id) => match id {
                        "github" => "GitHub research",
                        "serpapi" => "SerpApi",
                        "seo_data" => "DataForSEO",
                        "apollo" => "Apollo",
                        "hunter" => "Hunter",
                        "harvest" => "HarvestAPI",
                        "aiark" => "AI Ark",
                        "tikhub" => "TikHub",
                        "resend" => "Resend email",
                        "serper" => "Serper",
                        "scrapecreators" => "ScrapeCreators",
                        "crawl4ai" => "Crawl4AI",
                        "localfalcon" => "Local Falcon",
                        "mapsdata" => "MapsData",
                        _ => "OpenRouter evidence judge",
                    },
                    Kind::Stripe => "Stripe",
                    Kind::Google => "Google Search Console",
                    Kind::GoogleAds => "Google Ads",
                    Kind::GoogleBusiness => "Google Business Profile",
                    Kind::Meta => "Meta Ads",
                    Kind::LinkedIn => "LinkedIn",
                },
                type_::SM_MEDIUM,
                t.foreground,
            )
            .grow(1.0),
        )
        .child(
            button(t, "channel-setup-close", "Close setup", Variant::Ghost)
                .on_press(|s: &mut App| s.close_channel()),
        );
    if !p.busy {
        actions = actions.child(
            button(t, "channel-setup-reload", "Check again", Variant::Outline)
                .on_press(|s: &mut App| s.reload_channel()),
        );
    }
    body = body.child(actions);
    if let Some(e) = &p.error {
        body = body.child(label(e.clone(), type_::XS, t.wrong).wrap().role("alert"));
    }
    if p.authorizing {
        return body.child(
            label(
                "Finish signing in in the authorization sheet. Account selection continues here.",
                type_::SM,
                t.foreground,
            )
            .wrap(),
        );
    }
    if p.busy {
        return body.child(label("Saving connection…", type_::SM, t.foreground));
    }
    let detail = match &p.loaded {
        Load::Ready(d) => d,
        Load::Failed(e) => return body.child(label(e.clone(), type_::XS, t.wrong).wrap()),
        _ => {
            return body.child(label(
                "Loading connection settings…",
                type_::XS,
                t.muted_foreground,
            ));
        }
    };
    if !detail.configured {
        return body.child(label("This connection is not enabled on the server yet. Ask your workspace administrator to enable it, then check again.", type_::SM, t.muted_foreground).wrap());
    }
    if let Some(w) = &detail.warning {
        body = body.child(label(w.clone(), type_::XS, t.partial).wrap());
    }
    if p.kind == Kind::ResearchBilling {
        let k = super::kit(t);
        body = body.child(label("Monthly OpenRecord research-credit limit in USD. Blank removes the limit. This does not limit direct-provider accounts. Configured rates below are OpenRecord credit prices, not a promise of vendor cost or zero markup.",type_::XS,t.muted_foreground).wrap())
            .child(TextInput::new(&p.site).label("Monthly limit in USD").placeholder("For example: 25.00").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().site).build(&k).w_full())
            .child(row().gap(8.0)
                .child(button(t,"save-research-credit-budget","Save monthly limit",Variant::Primary).disabled(p.site.text.trim().is_empty()).on_press(|s: &mut App| s.save_channel()))
                .child(button(t,"remove-research-credit-budget","Remove limit",Variant::Outline).on_press(|s: &mut App| s.channel_action(Action::Disconnect))));
        for price in &detail.choices { body = body.child(label(price.title.clone(),type_::XS,t.foreground).wrap()); }
        return body;
    }
    if p.kind == Kind::NativeActions {
        for (i, action) in detail.choices.iter().enumerate() {
            let approve = action.clone();
            let cancel = action.clone();
            body = body.child(col().w_full().gap(8.0)
                .child(label(action.title.clone(),type_::XS,t.foreground).wrap().max_lines(2000))
                .child(row().gap(8.0)
                    .child(button(t,&format!("approve-native-request-{i}"),"Approve and send once",Variant::Primary).disabled(!action.bound).on_press(move |s: &mut App| s.channel_action(Action::Bind(approve.clone()))))
                    .child(button(t,&format!("cancel-native-request-{i}"),"Cancel request",Variant::Outline).disabled(!action.bound).on_press(move |s: &mut App| s.channel_action(Action::Unbind(cancel.clone()))))));
        }
        if detail.choices.is_empty() { body = body.child(label("No API requests have been prepared for this business.",type_::SM,t.muted_foreground)); }
        return body;
    }
    if matches!(p.kind, Kind::NativeApi | Kind::NativeCredentials | Kind::ResearchDataset | Kind::ResearchExport) {
        let k = super::kit(t);
        let (first, second, explanation, action) = match p.kind {
            Kind::NativeApi => ("Provider ID (custom_name)","Provider name","Paste a JSON object with authentication and spec. spec is an OpenAPI 3 document with one public HTTPS server. The importer reports unsupported operations; no requests run during import. Provider origins cannot change after registration.","Import API contract"),
            Kind::NativeCredentials => ("Find a provider by name or ID","Shared connection name","Choose a provider below. This key will be encrypted for your account and explicitly granted to this business. Its destination is the reviewed or imported provider origin listed below. Replacing an existing named key affects every business already granted it.","Save and grant key"),
            Kind::ResearchDataset => ("Dataset title","SERIES or CLASSIFICATIONS","Paste {domain, rows}: rows are dated {date,treated,control} aggregates, or {expected,predicted,probabilityOfExpected} reference labels. The domain is bound by you and cannot be changed by the agent during analysis. These are operator-reported inputs, not verified outcomes. Keep customer and contact data out.","Import dataset"),
            _ => ("Observation ID","Section to export","Choose keywords, pages, links, answers, months, snapshots, results, series or classifications. Exports include at most 1,000 rows; download metadata reports truncation. The selected observation must belong to this business.","Save CSV to Downloads"),
        };
        body = body.child(label(explanation,type_::XS,t.muted_foreground).wrap())
            .child(TextInput::new(&p.site).label(first).on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().site).build(&k).w_full())
            .child(TextInput::new(&p.username).label(second).on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().username).build(&k).w_full());
        if p.kind == Kind::NativeCredentials {
            body = body.child(TextInput::new(&p.secret).label("Provider credential").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().secret).build(&k).w_full());
        } else if p.kind != Kind::ResearchExport {
            body = body.child(TextArea::new(&p.secret).label("JSON document").rows(10).on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().secret).build(&k).w_full());
        }
        body = body.child(button(t,"save-native-configuration",action,Variant::Primary)
            .disabled(p.site.text.trim().is_empty() || p.username.text.trim().is_empty() || (p.kind != Kind::ResearchExport && p.secret.text.trim().is_empty()))
            .on_press(|s: &mut App| s.save_channel()));
        let filter = p.site.text.trim().to_lowercase();
        for (i, choice) in detail.choices.iter().filter(|c| p.kind != Kind::NativeCredentials || filter.is_empty() || c.title.to_lowercase().contains(&filter)).take(20).enumerate() {
            if p.kind == Kind::NativeCredentials {
                let id = choice.id.clone();
                body = body.child(row().w_full().gap(8.0)
                    .child(label(choice.title.clone(),type_::XS,t.muted_foreground).grow(1.0).min_w(0.0).wrap().max_lines(8))
                    .child(button(t,&format!("choose-research-provider-{i}"),"Use provider",Variant::Outline).on_press(move |s: &mut App| { if let Some(setup) = s.channel_setup.as_mut() { setup.site.replace_text(&id); } })));
            } else { body = body.child(label(choice.title.clone(),type_::XS,t.muted_foreground).wrap().max_lines(100)); }
        }
        return body;
    }
    if p.kind == Kind::NativeTools {
        let k = super::kit(t);
        body = body.child(row().gap(8.0)
            .child(button(t,"import-api-contract","Import API",Variant::Outline).on_press(|s: &mut App| s.open_channel("native_api")))
            .child(button(t,"connect-imported-api","Connect provider",Variant::Outline).on_press(|s: &mut App| s.open_channel("native_credentials")))
            .child(button(t,"review-api-requests","Review API requests",Variant::Outline).on_press(|s: &mut App| s.open_channel("native_actions"))))
            .child(row().gap(8.0)
                .child(button(t,"import-research-dataset","Import dataset",Variant::Outline).on_press(|s: &mut App| s.open_channel("research_dataset")))
                .child(button(t,"export-research-csv","Export CSV",Variant::Outline).on_press(|s: &mut App| s.open_channel("research_export")))
                .child(button(t,"research-credit-settings","Credits and budget",Variant::Outline).on_press(|s: &mut App| s.open_channel("research_billing"))));
        body = body.child(label("Give a reviewed research capability a name for this business. This grants no provider credentials or write permissions. Ask the agent for the capability ID if you are unsure.", type_::XS, t.muted_foreground).wrap())
            .child(label("Tool name", type_::XS_MEDIUM, t.foreground))
            .child(TextInput::new(&p.username).label("Tool name").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().username).build(&k).w_full())
            .child(label("Capability ID or JSON manifest", type_::XS_MEDIUM, t.foreground))
            .child(TextArea::new(&p.site).rows(3).label("Capability ID or JSON manifest").placeholder("gtm.accounts, tools.github_read, or a WORKFLOW / CUSTOM_API_READ JSON manifest").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().site).build(&k).w_full())
            .child(label("When the agent should use it", type_::XS_MEDIUM, t.foreground))
            .child(TextInput::new(&p.secret).label("Tool description").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().secret).build(&k).w_full())
            .child(label("Saving a changed tool under the same name advances its revision. Old revisions stop working; the agent must inspect the new one.", type_::XS, t.muted_foreground).wrap())
            .child(row().child(button(t, "register-native-tool", "Save tool", Variant::Primary)
                .disabled(p.username.text.trim().len() < 2 || p.site.text.trim().is_empty() || p.secret.text.trim().len() < 5)
                .on_press(|s: &mut App| s.save_channel())));
        for (i, tool) in detail.choices.iter().enumerate() {
            let selected = tool.clone();
            body = body.child(row().w_full().gap(8.0).center_y()
                .child(label(tool.title.clone(), type_::XS, t.foreground).grow(1.0).min_w(0.0).wrap())
                .child(button(t, &format!("revoke-native-tool-{i}"), "Revoke", Variant::Outline).on_press(move |s: &mut App| s.channel_action(Action::Unbind(selected.clone())))));
        }
        return body;
    }
    if p.kind.keyed() {
        if detail.connected {
            body = body.child(label("Connected. Replacing the credentials changes the account used by this business.", type_::XS, t.muted_foreground).wrap());
        }
        let k = super::kit(t);
        if p.kind == Kind::WordPress {
            body = body.child(label("WordPress website", type_::XS_MEDIUM, t.foreground))
                .child(TextInput::new(&p.site).label("WordPress website").placeholder("https://your-site.com").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().site).build(&k).w_full())
                .child(label("WordPress username", type_::XS_MEDIUM, t.foreground))
                .child(TextInput::new(&p.username).label("WordPress username").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().username).build(&k).w_full())
                .child(label("Create an application password in your WordPress user profile. Use a user allowed to publish pages and posts.", type_::XS, t.muted_foreground).wrap());
        } else if p.kind == Kind::Webflow {
            body = body.child(label("In Webflow, open Site settings, then Apps & integrations, and generate a site API token with read and write access to Pages and CMS.", type_::XS, t.muted_foreground).wrap())
                .child(label("Site ID (only if the token opens more than one site)", type_::XS_MEDIUM, t.foreground))
                .child(TextInput::new(&p.site).label("Webflow site ID").placeholder("Leave empty for a site API token").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().site).build(&k).w_full());
        } else if matches!(p.kind, Kind::Research(_)) {
            body = body.child(label(if p.kind == Kind::Research("resend") { "Connect a Resend API key for your verified sending domain. Prospects sends only exact approved emails to contacts with recorded opt-in. Provider fees apply." } else { "Create an API key in this provider's dashboard and paste it here. OpenRecord sends research requests directly to the provider. Its credits, subscription and spending limits apply." }, type_::XS, t.muted_foreground).wrap());
            body = body.child(label("Shared connection name (optional)", type_::XS_MEDIUM, t.foreground))
                .child(TextInput::new(&p.username).label("Shared connection name").placeholder("Blank keeps this key private to this business").on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().username).build(&k).w_full())
                .child(label("A named key is saved for your account and granted to this business. Other businesses need an explicit grant. Replacing a named key affects every business already granted it.", type_::XS, t.muted_foreground).wrap());
            for (i, choice) in detail.choices.iter().enumerate() {
                let c = choice.clone();
                body = body.child(row().w_full().gap(8.0).center_y()
                    .child(label(format!("Shared: {}", c.title), type_::XS, t.foreground).grow(1.0).min_w(0.0).wrap())
                    .child(button(t, &format!("research-shared-{i}"), if c.bound { "Stop using" } else { "Use shared key" }, Variant::Outline)
                        .on_press(move |s: &mut App| s.channel_action(if c.bound { Action::Unbind(c.clone()) } else { Action::Bind(c.clone()) }))));
            }
            if let Kind::Research(id) = p.kind {
                let url = match id {
                    "github" => "https://github.com/settings/personal-access-tokens/new",
                    "serpapi" => "https://serpapi.com/manage-api-key",
                    "seo_data" => "https://app.dataforseo.com/api-access",
                    "apollo" => "https://developer.apollo.io/keys",
                    "hunter" => "https://hunter.io/api-keys",
                    "harvest" => "https://harvestapi.io/admin/api-keys",
                    "aiark" => "https://app.ai-ark.com/settings/api-management/dashboard",
                    "tikhub" => "https://user.tikhub.io",
                    "resend" => "https://resend.com/api-keys",
                    "serper" => "https://serper.dev/api-keys",
                    "scrapecreators" => "https://app.scrapecreators.com",
                    "crawl4ai" => "https://crawl4ai.com/app/",
                    "localfalcon" => "https://www.localfalcon.com/api/credentials/",
                    "mapsdata" => "https://mapsdata.ai/settings",
                    _ => "https://openrouter.ai/keys",
                };
                body = body.child(
                    button(
                        t,
                        "research-provider-dashboard",
                        "Open provider dashboard",
                        Variant::Outline,
                    )
                    .on_press_tx(move |s: &mut App, tx| s.open_source(url, tx)),
                );
            }
        } else {
            body = body.child(label("Use a Stripe restricted key with read-only access to Charges. Full secret keys are refused.", type_::XS, t.muted_foreground).wrap());
        }
        let name = match p.kind {
            Kind::WordPress => "Application password",
            Kind::Webflow => "Site API token",
            Kind::Research(_) => "Provider API key",
            _ => "Restricted key",
        };
        body = body
            .child(label(name, type_::XS_MEDIUM, t.foreground))
            .child(
                TextInput::new(&p.secret)
                    .label(name)
                    .secure()
                    .on_edit(|s: &mut App| &mut s.channel_setup.as_mut().unwrap().secret)
                    .build(&k)
                    .w_full(),
            );
        let valid = !p.secret.text.trim().is_empty()
            && (p.kind != Kind::WordPress
                || (!p.site.text.trim().is_empty() && !p.username.text.trim().is_empty()));
        body = body.child(
            row().child(
                button(
                    t,
                    "channel-setup-save",
                    if detail.connected {
                        "Replace connection"
                    } else {
                        "Connect"
                    },
                    Variant::Primary,
                )
                .disabled(!valid)
                .on_press(|s: &mut App| s.save_channel()),
            ),
        );
        if detail.connected {
            if p.confirming_disconnect {
                body = body.child(label("Disconnect this account? The agent will lose access for this business.", type_::XS, t.wrong).wrap())
                    .child(row().gap(8.0).child(button(t, "channel-disconnect-confirm", "Disconnect", Variant::Outline).on_press(|s: &mut App| s.channel_action(Action::Disconnect)))
                        .child(button(t, "channel-disconnect-cancel", "Keep connected", Variant::Ghost).on_press(|s: &mut App| { if let Some(p) = &mut s.channel_setup { p.confirming_disconnect = false; } })));
            } else {
                body = body.child(row().child(
                    button(t, "channel-disconnect", "Disconnect", Variant::Ghost).on_press(
                        |s: &mut App| {
                            if let Some(p) = &mut s.channel_setup {
                                p.confirming_disconnect = true;
                            }
                        },
                    ),
                ));
            }
        }
    } else {
        for (i, choice) in detail.choices.iter().enumerate() {
            let c = choice.clone();
            body = body.child(
                row()
                    .w_full()
                    .gap(12.0)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(label(choice.title.clone(), type_::SM, t.foreground).wrap())
                            .child(label(
                                if choice.bound {
                                    "Currently used by this business"
                                } else {
                                    "Available through your connection"
                                },
                                type_::XS,
                                t.muted_foreground,
                            )),
                    )
                    .child(
                        button(
                            t,
                            &format!("channel-choice-{i}"),
                            if choice.bound {
                                "Stop reading"
                            } else {
                                "Use this account"
                            },
                            Variant::Outline,
                        )
                        .on_press(move |s: &mut App| {
                            s.channel_action(if c.bound {
                                Action::Unbind(c.clone())
                            } else {
                                Action::Bind(c.clone())
                            })
                        }),
                    ),
            );
        }
        if detail.choices.is_empty() {
            body = body.child(
                label(
                    "No available accounts are connected yet. Sign in to choose one.",
                    type_::XS,
                    t.muted_foreground,
                )
                .wrap(),
            );
        }
        body = body.child(row().child(button(t, "channel-authorize", "Sign in with provider", Variant::Primary).on_press(|s: &mut App| s.channel_action(Action::Authorize))))
            .child(label("A secure system authorization sheet handles the provider sign-in. OpenRecord stays open; finish choosing the site or account here.", type_::XS, t.muted_foreground).wrap());
    }
    body
}
