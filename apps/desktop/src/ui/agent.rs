//! The agent chat (`components/agent-chat.tsx`, `agent-trace.tsx`,
//! `agent-model-picker.tsx`): the transcript in a centred column, the person's
//! messages in soft bubbles on the right, the agent's replies as Markdown under
//! a folded work log, with their sources, helper sessions and decisions, and
//! the composer with its model picker at the bottom.

use rune::{Align, Cursor, El, TextStyle, LiveRegion, ScrollSpec, Side, Transition, col, el, row, text_input};
use rune_kit::{Dialog, Kit, Markdown, MarkdownStyle};

use crate::api::Message;
use crate::brands;
use crate::chat::{self, Activity, Progress};
use crate::icons;
use crate::state::{ComposerSlot, App, Load, Page, Turn, View};
use crate::theme::{Theme, hex, shadows, type_};
use crate::ui::widgets::{AutofocusIf, CONTROL, Variant, button, business_logo, failure, ico, label, skeleton};


/// Where the chat transcript and composer are drawn: the main column or the
/// right panel under Campaigns.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChatLayout {
    Main,
    Side,
}

pub fn view(s: &App, t: &Theme, k: &Kit) -> El {
    chat_session(s, t, k, ChatLayout::Main)
}

/// The same chat session as the main column, embedded under Campaigns in the
/// right panel (shared transcript, side composer).
pub fn side_session(s: &App, t: &Theme, k: &Kit) -> El {
    chat_session(s, t, k, ChatLayout::Side)
}


/// Home on the main panel itself, with no card around it: the brief on an inset paper panel
/// filling the left, the score, the three report cards and the Inbox down the right. Only the
/// Inbox's items scroll on the right. Stacked, and scrolled as one, when the panel is narrow.
fn home_board(s: &App, t: &Theme, k: &Kit) -> El {
    let brand = s.active_business().map(|b| b.name.clone()).unwrap_or_else(|| "This business".into());
    let wide = s.home_w == 0.0 || s.home_w > 900.0;
    let loading = matches!(s.ai_search, Load::Loading) && s.ai_search.ready().is_none();
    let brief = if loading {
        col().key("home-brief").w_full().gap(12.0).px(28.0).py(28.0).child(skeleton(t, 2)).child(skeleton(t, 3))
    } else {
        home_brief(s, t, k, &brand, wide)
    };
    let (score, named, position, cited) = home_figures(s);
    let score_card = col()
        .key("home-score")
        .w_full()
        .radius(14.0)
        .border(1.0, t.border)
        .fill(t.card)
        .px(18.0)
        .pt(16.0)
        .pb(18.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    el().size(26.0, 26.0).radius(13.0).fill(t.chart.palette[3])
                        .linear_gradient(std::f32::consts::FRAC_PI_4, [(0.0, t.chart.palette[4]), (0.5, t.chart.palette[3]), (1.0, t.chart.palette[0])])
                        .a11y_hidden(),
                )
                .child(label("Visibility score", type_::SM_MEDIUM, t.foreground).grow(1.0).min_w(0.0))
                .child(label(score, TextStyle::new(32.0, 600.0).lh(36.0).tracking(-0.6).features("'tnum' 1"), t.supported)),
        )
        .child(el().w_full().h(1.0).fill(t.border).mt(16.0))
        .child(
            row()
                .w_full()
                .pt(16.0)
                .child(home_figure(t, "home-fig-named", &named, "Named"))
                .child(home_figure(t, "home-fig-position", &position, "Position"))
                .child(home_figure(t, "home-fig-cited", &cited, "Cited")),
        );
    let report = col()
        .key("home-report")
        .w_full()
        .gap(10.0)
        .child(shadows(score_card, &t.card_shadow))
        .child(el().h(6.0))
        .child(home_row(t, "home-competitor", "Competitor news", &home_competitor(s), t.chart.palette[0], Page::AiSearch))
        .child(home_row(t, "home-brand", "Your news", &home_brand(s, &brand), t.chart.palette[4], Page::AiSearch))
        .child(home_row(t, "home-improve", "Improvement", &home_improvement(s), t.chart.palette[2], Page::AiAnswers));
    let paper = |c: El| c.radius(16.0).fill(t.foreground.alpha(if t.dark { 0.035 } else { 0.025 }));
    let measure = |s: &mut App, r: [f32; 4]| {
        if (s.home_w - r[2]).abs() > 0.5 {
            s.home_w = r[2];
        }
    };
    if wide {
        row()
            .key("home-board")
            .w_full()
            .h_full()
            .min_h(0.0)
            .gap(12.0)
            .px(12.0)
            .pb(12.0)
            .on_layout(measure)
            .child(paper(col().key("home-paper").w(0.0).grow(1.0).min_w(0.0).h_full().min_h(0.0)).child(col().key("home-scroll").w_full().grow(1.0).min_h(0.0).child(brief).scroll(ScrollSpec { stick_bottom: false })))
            .child(
                col()
                    .key("home-side")
                    .w(440.0)
                    .h_full()
                    .min_h(0.0)
                    .px(10.0)
                    .pt(4.0)
                    .child(report)
                    .child(home_inbox(s, t, true)),
            )
    } else {
        col()
            .key("home-board")
            .w_full()
            .h_full()
            .min_h(0.0)
            .on_layout(measure)
            .child(
                col()
                    .key("home-scroll")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .child(col().w_full().gap(16.0).px(12.0).pb(24.0).child(paper(brief)).child(report).child(home_inbox(s, t, false)))
                    .scroll(ScrollSpec { stick_bottom: false }),
            )
    }
}

/// The brief: a glance at everything the business has going. The takeaway and when it was
/// checked; AEO, GEO, SEO and live visitors as one strip; who AI answers name beside who is
/// on the site now; the journey from being seen to paying; what to pay attention to; and the
/// one next step with a button that asks the agent to take it.
fn home_brief(s: &App, t: &Theme, k: &Kit, brand: &str, wide: bool) -> El {
    let (lead, fresh, next) = home_copy(s, brand);
    let insights = s.insights.ready();
    let mut column = col()
        .w_full()
        .max_w(1000.0)
        .gap(16.0)
        .child(Markdown::new(&lead).style(home_prose(t, k, 19.0, 30.0)).build(k).w_full());
    if let Some(fresh) = fresh {
        column = column.child(label(fresh, type_::XS.lh(18.0), t.muted_foreground).wrap());
    }
    column = column.child(home_strip(s, t, insights).mt(8.0));
    let read = home_read(s, t, brand, insights);
    if !read.is_empty() {
        let mut prose = col().key("home-read").w_full().max_w(820.0).gap(14.0).py(8.0);
        for (heading, body) in read {
            prose = prose.child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(label(heading, TextStyle::new(21.0, 600.0).lh(28.0).tracking(-0.3), t.foreground).role("heading"))
                    .child(body.build(TextStyle::new(15.5, 400.0).lh(27.0), t.foreground.alpha(0.78))),
            );
        }
        column = column.child(prose);
    }
    column = column.child(home_live(s, t, insights)).child(home_names(s, t, brand));
    column = column.child(home_journey(s, t, insights)).child(home_attention(s, t, brand, insights));
    if let Some((title, body, request)) = next {
        column = column.child(
            col()
                .key("home-next")
                .w_full()
                .gap(8.0)
                .radius(14.0)
                .border(1.0, t.border)
                .fill(t.card)
                .px(24.0)
                .py(22.0)
                .child(row().gap(8.0).center_y().child(el().size(8.0, 8.0).radius(4.0).fill(t.chart.primary)).child(label("Your next step", type_::XS_MEDIUM, t.muted_foreground)))
                .child(label(title, TextStyle::new(22.0, 600.0).lh(30.0).tracking(-0.3), t.foreground).wrap())
                .child(Markdown::new(&body).style(home_prose(t, k, 14.0, 22.0).text(t.muted_foreground)).build(k).w_full())
                .child(row().pt(8.0).child(button(t, "home-next-ask", "Ask the agent to do this", Variant::Primary).on_press(move |s: &mut App| s.ask_agent(&request)))),
        );
    }
    col()
        .key("home-brief")
        .w_full()
        .gap(14.0)
        .px(if wide { 48.0 } else { 24.0 })
        .pt(if wide { 30.0 } else { 24.0 })
        .pb(if wide { 48.0 } else { 32.0 })
        .child(row().gap(8.0).center_y().child(el().size(8.0, 8.0).radius(4.0).fill(t.foreground)).child(label(brand.to_string(), type_::SM_MEDIUM, t.foreground)))
        .child(label("Where you stand", TextStyle::new(56.0, 650.0).lh(62.0).tracking(-1.4), t.foreground).role("heading").wrap().pt(10.0))
        .child(column)
}

/// A paragraph built piece by piece: plain text, bold, and figures or names set as inline
/// code, each name with its logo before it (an AI assistant's mark bare, a site's own icon).
struct Para {
    text: String,
    spans: Vec<rune::Span>,
    icons: Vec<(usize, rune::InlineIcon)>,
    links: Vec<rune::Link>,
    code_bg: rune::Color,
}

impl Para {
    fn new(t: &Theme) -> Para {
        Para { text: String::new(), spans: Vec::new(), icons: Vec::new(), links: Vec::new(), code_bg: t.foreground.alpha(0.08) }
    }
    fn t(&mut self, s: &str) -> &mut Self {
        self.text.push_str(s);
        self
    }
    fn b(&mut self, s: &str) -> &mut Self {
        let at = self.text.len();
        self.text.push_str(s);
        self.spans.push(rune::Span::new(at, self.text.len()).weight(600.0));
        self
    }
    fn code(&mut self, s: &str) -> &mut Self {
        self.logo(s, None)
    }
    fn link(&mut self, text: &str, url: &str, color: rune::Color) -> &mut Self {
        let start = self.text.len();
        self.text.push_str(text);
        let end = self.text.len();
        self.spans.push(rune::Span::new(start, end).color(color).underline(color));
        self.links.push(rune::Link::new(start..end, url).help(url));
        self
    }
    /// `s` as inline code, with `icon` before it.
    fn logo(&mut self, s: &str, icon: Option<rune::InlineIcon>) -> &mut Self {
        let at = self.text.len();
        self.text.push_str(s);
        self.spans.push(rune::Span::new(at, self.text.len()).bg(self.code_bg, 3.5));
        if let Some(i) = icon {
            self.icons.push((at, i));
        }
        self
    }
    fn empty(&self) -> bool {
        self.text.trim().is_empty()
    }
    fn build(self, font: TextStyle, color: rune::Color) -> El {
        let mut e = rune::rich(self.text, self.spans).font(font).color(color).wrap().w_full();
        for (at, i) in self.icons {
            e = e.inline_icon(at, i);
        }
        if !self.links.is_empty() {
            for link in self.links {
                e = e.link(link);
            }
            e = e.on_link(|s: &mut App, url, tx| s.open_source(url, tx));
        }
        e
    }
}

/// An AI assistant's mark, bare, from the name an engine goes by ("claude Default", "codex GPT-6.1").
fn ai_icon(engine: &str) -> Option<rune::InlineIcon> {
    let first = engine.split_whitespace().next().unwrap_or(engine).to_lowercase();
    let key = crate::brands::model_brand(engine, &first);
    let icon = match crate::brands::brand(&key).1 {
        crate::brands::Mark::Icon(i) | crate::brands::Mark::Inverted(i) => rune::InlineIcon::glyph(i).size(15.0).gap(5.0),
        _ => return None,
    };
    Some(match brand_tint(&key) {
        Some(c) => icon.color(c),
        None => icon,
    })
}

/// A mark's own colour where the brand has one; the text colour otherwise (OpenAI, X).
fn brand_tint(key: &str) -> Option<rune::Color> {
    Some(crate::theme::hex(match key {
        "claude" | "anthropic" | "claude-code" => "#D97757",
        "google" | "googlesearch" => "#4285F4",
        "gemini" => "#4E86F8",
        "perplexity" => "#20808D",
        "mistral" => "#FA520F",
        "deepseek" => "#4D6BFE",
        "qwen" => "#615CED",
        "meta" | "metaai" | "llama" => "#0668E1",
        _ => return None,
    }))
}

/// A site's own icon, once read.
fn site_px(s: &App, domain: &str) -> Option<rune::Pixels> {
    let host = domain.trim().trim_start_matches("www.").to_ascii_lowercase();
    s.logo(&crate::logos::site_key(&host)).cloned()
}

fn site_icon(s: &App, domain: &str) -> Option<rune::InlineIcon> {
    site_px(s, domain).map(|px| rune::InlineIcon::image(px).size(15.0).gap(5.0).radius(3.0))
}

fn brand_pixels(s: &App, name: &str, own: bool) -> Option<rune::Pixels> {
    if own {
        return s.active.as_deref().and_then(|id| s.logo(id)).cloned();
    }
    let domain = s.ai_search.ready()?.competitor_domain(name)?;
    site_px(s, domain)
}

/// A website-declared brand mark in the ranking.
fn brand_logo(s: &App, t: &Theme, name: &str, own: bool, size: f32) -> El {
    match brand_pixels(s, name, own) {
        Some(px) => shadows(
            el().size(size, size).radius(size * 0.27).clip_rounded(size * 0.27).fill(rune::Color::WHITE).border(1.0, t.border).pixels_fit(&px, rune::SurfaceFit::Fill).a11y_hidden(),
            &t.mark_shadow,
        ),
        None => el().size(size, size).a11y_hidden(),
    }
}

/// A brand named inline: its logo when its site is known and read.
fn brand_icon(s: &App, name: &str, own: bool) -> Option<rune::InlineIcon> {
    brand_pixels(s, name, own).map(|px| rune::InlineIcon::image(px).size(15.0).gap(5.0).radius(3.0))
}

/// The written read under the strip: one short paragraph each for AI answers (AEO), the
/// sources they use (GEO), and search and the site (SEO), figures and names as inline code
/// with their logos.
fn home_read(s: &App, t: &Theme, brand: &str, i: Option<&crate::insights::Insights>) -> Vec<(&'static str, Para)> {
    let mut out = Vec::new();
    if let Some(r) = s.ai_search.ready().and_then(|p| p.report.as_ref()) {
        let h = &r.headline;
        if h.mentioned.d > 0 {
            let mut p = Para::new(t);
            p.t("Asked about what you sell, AI assistants name ").logo(brand, brand_icon(s, brand, true)).t(" in ").code(&format!("{} of {}", h.mentioned.n, h.mentioned.d)).t(" answers");
            match h.average_position {
                Some(pos) => {
                    p.t(", usually around position ").code(&format!("#{pos:.1}")).t(".");
                }
                None => {
                    p.t(".");
                }
            }
            let engines: Vec<&crate::ai_search::EngineRow> = r.engines.iter().filter(|e| e.brand_mentioned.d > 0 && !e.engine.is_empty()).take(3).collect();
            if engines.len() > 1 {
                p.t(" By assistant: ");
                for (j, e) in engines.iter().enumerate() {
                    if j > 0 {
                        p.t(", ");
                    }
                    p.logo(&e.engine, ai_icon(&e.engine)).t(&format!(" in {} of {}", e.brand_mentioned.n, e.brand_mentioned.d));
                }
                p.t(".");
            }
            if let Some(leader) = r.share_of_voice.iter().filter(|b| !b.is_business).max_by_key(|b| b.answers.n) {
                p.t(" The brand named most is ").logo(&leader.brand, brand_icon(s, &leader.brand, false)).t(", in ").code(&format!("{} of {}", leader.answers.n, leader.answers.d.max(leader.answers.n))).t(".");
            }
            let asked: Vec<&crate::ai_search::QuestionRow> = r.per_question.iter().filter(|q| q.brand_mentioned.d > 0).collect();
            let rate = |q: &crate::ai_search::QuestionRow| q.brand_mentioned.n as f64 / q.brand_mentioned.d as f64;
            if asked.len() > 1 {
                if let (Some(best), Some(worst)) = (asked.iter().copied().max_by(|a, b| rate(a).total_cmp(&rate(b))), asked.iter().copied().min_by(|a, b| rate(a).total_cmp(&rate(b)))) {
                    p.t(&format!(" You come up most for \"{}\" and least for \"{}\".", best.prompt, worst.prompt));
                }
            }
            out.push(("In AI answers", p));
        }
        let own = &h.answers_citing_own_site;
        let mut p = Para::new(t);
        if own.d > 0 {
            let website = s.active_business().and_then(|b| b.website_url.as_deref())
                .filter(|url| url.starts_with("https://") || url.starts_with("http://"));
            if let Some(url) = website {
                p.link("Your site", url, t.foreground);
            } else {
                p.t("Your site");
            }
            p.t(" is a source in ").code(&format!("{} of {}", own.n, own.d)).t(" answers");
            let c = &r.citations.competitor_sites;
            if c.d > 0 && c.n > 0 {
                p.t(", while competitor sites are cited in ").code(&format!("{} of {}", c.n, c.d));
            }
            p.t(".");
        }
        let top: Vec<&crate::ai_search::Domain> = r.citations.top_domains.iter().take(3).collect();
        if !top.is_empty() {
            p.t(" The answers lean most on ");
            for (j, d) in top.iter().enumerate() {
                if j > 0 {
                    p.t(if j + 1 == top.len() { " and " } else { ", " });
                }
                p.link(&d.domain, &format!("https://{}", d.domain), t.foreground);
            }
            p.t(".");
        }
        let searched: Vec<&crate::ai_search::Searched> = r.fan_out.iter().take(2).collect();
        if !searched.is_empty() {
            p.t(" Before answering they searched for ");
            for (j, q) in searched.iter().enumerate() {
                if j > 0 {
                    p.t(" and ");
                }
                p.code(&q.query);
            }
            p.t(", so pages that rank there are the ones that get quoted.");
        }
        if !p.empty() {
            out.push(("Where answers get their facts", p));
        }
    }
    if let Some(i) = i {
        let mut p = Para::new(t);
        if let Some((v, d)) = home_metric(&i.search, "Impressions") {
            p.t("In ").code("Google").t(&format!(", {brand} was seen ")).code(&crate::insights::int(v)).t(" times");
            if let Some((c, cd)) = home_metric(&i.search, "Clicks") {
                p.t(" and clicked ").code(&crate::insights::int(c)).t(" times");
                if let Some(cd) = cd {
                    p.t(&format!(" ({} {:.0}% on the period before)", if cd >= 0.0 { "up" } else { "down" }, cd.abs() * 100.0));
                }
            } else if let Some(d) = d {
                p.t(&format!(" ({} {:.0}%)", if d >= 0.0 { "up" } else { "down" }, d.abs() * 100.0));
            }
            p.t(".");
        }
        if !p.empty() {
            out.push(("In Google search", p));
        }
    }
    out
}

/// A section of the brief, as the read above it: an Inter heading with an optional link on
/// the right, then (added by the caller) its paragraph and its visual.
fn home_card(t: &Theme, key: &str, title: &str, link: Option<(&'static str, fn(&mut App))>) -> El {
    let mut head = row().w_full().gap(10.0).center_y().child(label(title.to_string(), TextStyle::new(21.0, 600.0).lh(28.0).tracking(-0.3), t.foreground).role("heading").grow(1.0).min_w(0.0));
    if let Some((text, go)) = link {
        head = head.child(
            row()
                .key(format!("{key}-open"))
                .h(26.0)
                .px(8.0)
                .gap(4.0)
                .radius(6.0)
                .center_y()
                .role("button")
                .label(text)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover(t.hover_tint)
                .on_press(go)
                .child(label(text, type_::XS_MEDIUM, t.muted_foreground))
                .child(ico(&icons::CHEVRON_RIGHT, 12.0, t.muted_foreground)),
        );
    }
    col().key(key.to_string()).w_full().gap(10.0).pt(8.0).child(head)
}

/// A section's paragraph, set as the read's are.
fn home_para(t: &Theme, p: Para) -> El {
    p.build(TextStyle::new(15.5, 400.0).lh(27.0), t.foreground.alpha(0.78)).max_w(820.0)
}

/// The frame a section's visual sits in, as a chart sits in a chat reply.
fn home_visual(t: &Theme, key: &str) -> El {
    col().key(key.to_string()).w_full().mt(6.0).gap(14.0).radius(14.0).border(1.0, t.border).fill(t.card).px(20.0).py(18.0)
}

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// A search source's metric by name, with its change.
fn home_metric(src: &crate::insights::Source, name: &str) -> Option<(f64, Option<f64>)> {
    match src {
        crate::insights::Source::Reports(list) => list
            .first()
            .and_then(|r| r.metrics.iter().find(|m| m.label == name))
            .and_then(|m| crate::ui::overview::number(&m.value).map(|v| (v, m.delta))),
        _ => None,
    }
}

/// AEO, GEO, SEO and the site right now, as one tinted strip of four figures.
fn home_strip(s: &App, t: &Theme, i: Option<&crate::insights::Insights>) -> El {
    let report = s.ai_search.ready().and_then(|p| p.report.as_ref());
    let (named, named_change) = match report {
        Some(r) if r.headline.mentioned.d > 0 => {
            let halves = (r.trend.len() >= 4).then(|| {
                let half = r.trend.len() / 2;
                let share = |d: &[crate::ai_search::Day]| {
                    let (n, a) = d.iter().fold((0u32, 0u32), |(n, a), x| (n + x.brand_mentioned, a + x.answers));
                    (a > 0).then(|| n as f64 * 100.0 / a as f64)
                };
                share(&r.trend[..half]).zip(share(&r.trend[half..])).map(|(a, b)| b - a)
            });
            (frac_text(&r.headline.mentioned), halves.flatten().map(|p| crate::ui::kit::points_chip(t, p, true)))
        }
        _ => ("—".to_string(), None),
    };
    let cited = report.filter(|r| r.headline.answers_citing_own_site.d > 0).map(|r| frac_text(&r.headline.answers_citing_own_site)).unwrap_or_else(|| "—".into());
    let clicks = i.and_then(|i| home_metric(&i.search, "Clicks"));
    let seo = match clicks {
        Some((v, d)) => (crate::insights::int(v), d.map(|d| crate::ui::kit::change_chip(t, d, true)), "Clicks from Google".to_string()),
        None => ("—".to_string(), None, "Connect Search Console".to_string()),
    };
    let live = i.and_then(|i| i.realtime.as_ref());
    let tile = |key: &str, kicker: &str, value: String, chip: Option<El>, foot: String, first: bool| {
        let mut c = col()
            .key(key.to_string())
            .w(0.0)
            .grow(1.0)
            .min_w(150.0)
            .px(18.0)
            .py(14.0)
            .gap(4.0)
            .child(label(kicker.to_string(), type_::XS_MEDIUM, t.muted_foreground))
            .child(row().gap(8.0).center_y().child(label(value, TextStyle::new(26.0, 500.0).lh(32.0).features("'tnum' 1"), t.foreground)).children(chip))
            .child(label(foot, type_::XS, t.muted_foreground).truncate());
        // No frame around the strip: the first figure lines up with the text, the rest stand
        // apart by a thin rule.
        if first {
            c = c.pl(0.0);
        } else {
            c = c.border_sides([0.0, 0.0, 0.0, 1.0], t.border);
        }
        c
    };
    row()
        .key("home-strip")
        .w_full()
        .flex_wrap()
        .child(tile("home-strip-aeo", "AEO", named, named_change, "Named in AI answers".into(), true))
        .child(tile("home-strip-geo", "GEO", cited, None, "Answers citing your site".into(), false))
        .child(tile("home-strip-seo", "SEO", seo.0, seo.1, seo.2, false))
        .child(tile(
            "home-strip-live",
            "Live",
            live.map(|r| crate::insights::int(r.active)).unwrap_or_else(|| "—".into()),
            None,
            if live.is_some() { "On the site now".into() } else { "Connect Google Analytics".into() },
            false,
        ))
}

/// Who AI answers name, ranked: each brand's mark, how often it is named, and a bar.
fn home_names(s: &App, t: &Theme, brand: &str) -> El {
    let c = home_card(t, "home-names", "Who AI answers name", Some(("Report", |s: &mut App| s.show_page(Page::AiSearch))));
    let Some(report) = s.ai_search.ready().and_then(|p| p.report.as_ref()) else {
        let mut p = Para::new(t);
        p.t(&format!("{brand} has no checked answers yet. Once the first check runs, this shows which brands AI assistants put forward and where you rank among them."));
        return c.child(home_para(t, p));
    };
    let mut brands: Vec<&crate::ai_search::BrandRow> = report.share_of_voice.iter().filter(|b| b.answers.d > 0).collect();
    brands.sort_by(|a, b| b.answers.n.cmp(&a.answers.n));
    let mut p = Para::new(t);
    if let Some(leader) = brands.first() {
        let of = |b: &crate::ai_search::BrandRow| format!("{} of {}", b.answers.n, b.answers.d);
        if leader.is_business {
            p.logo(&leader.brand, brand_icon(s, &leader.brand, true)).t(" leads: AI assistants name you in ").code(&of(leader)).t(" answers");
            match leader.average_position {
                Some(pos) => p.t(", usually around ").code(&format!("#{pos:.1}")).t("."),
                None => p.t("."),
            };
            if let Some(next) = brands.get(1) {
                p.t(" The closest is ").logo(&next.brand, brand_icon(s, &next.brand, false)).t(", in ").code(&of(next)).t(".");
            }
        } else {
            p.logo(&leader.brand, brand_icon(s, &leader.brand, false)).t(" leads, named in ").code(&of(leader)).t(" answers");
            match leader.average_position {
                Some(pos) => p.t(" and usually around ").code(&format!("#{pos:.1}")).t("."),
                None => p.t("."),
            };
            match brands.iter().position(|b| b.is_business) {
                Some(at) => {
                    let you = brands[at];
                    p.t(" ").logo(brand, brand_icon(s, brand, true)).t(&format!(" comes {} of {} brands, in ", ordinal(at + 1), brands.len())).code(&of(you));
                    let behind = leader.answers.n.saturating_sub(you.answers.n);
                    if behind > 0 {
                        p.t(", ").code(&behind.to_string()).t(&format!(" {} behind the lead", if behind == 1 { "answer" } else { "answers" }));
                    }
                    p.t(".");
                }
                None => {
                    p.t(&format!(" {brand} is not among the brands these answers name yet."));
                }
            }
        }
        let others: Vec<&&crate::ai_search::BrandRow> = brands.iter().filter(|b| !b.is_business).skip(1).take(2).collect();
        if !leader.is_business && !others.is_empty() {
            p.t(" Also named: ");
            for (j, b) in others.iter().enumerate() {
                if j > 0 {
                    p.t(" and ");
                }
                p.logo(&b.brand, brand_icon(s, &b.brand, false)).t(" (").code(&of(b)).t(")");
            }
            p.t(".");
        }
    } else {
        p.t("No brand was named in the saved answers yet.");
    }
    let mut list = col().w_full().gap(14.0);
    for (k, b) in brands.iter().take(5).enumerate() {
        let share = b.answers.n as f64 / b.answers.d.max(1) as f64;
        let ink = if b.is_business { t.chart.primary } else { t.chart.tone(k + 1).alpha(0.75) };
        let pos = b.average_position.map(|p| format!(", around #{p:.1}")).unwrap_or_default();
        list = list.child(
            col()
                .key(format!("home-names-{k}"))
                .w_full()
                .gap(7.0)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(brand_logo(s, t, &b.brand, b.is_business, 26.0))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(label(if b.is_business { format!("{} (you)", b.brand) } else { b.brand.clone() }, type_::SM_MEDIUM, t.foreground).truncate())
                                .child(label(format!("{} of {} answers{pos}", b.answers.n, b.answers.d), type_::XS11, t.muted_foreground).truncate()),
                        )
                        .child(label(format!("{:.0}%", share * 100.0), TextStyle::new(15.0, 500.0).lh(20.0).features("'tnum' 1"), t.foreground)),
                )
                .child(row().w_full().h(4.0).radius(2.0).fill(t.foreground.alpha(0.06)).child(el().w_frac(share.clamp(0.0, 1.0) as f32).h_full().radius(2.0).fill(ink))),
        );
    }
    let c = c.child(home_para(t, p));
    if brands.is_empty() {
        c
    } else {
        c.child(col().key("home-names-list").w_full().mt(6.0).gap(14.0)
            .child(label("Share of answers that name each brand", type_::XS_MEDIUM, t.muted_foreground))
            .child(list))
    }
}

/// Who is on the site now: how many, where they are and what they read, then the map.
fn home_live(s: &App, t: &Theme, i: Option<&crate::insights::Insights>) -> El {
    let Some(r) = i.and_then(|i| i.realtime.as_ref()) else {
        let mut p = Para::new(t);
        p.t("Google Analytics is not connected, so there is no live picture yet: who is on the site, where they are and what they read. Connect it and the map fills in.");
        return home_card(t, "home-live", "On the site now", None)
            .child(home_para(t, p))
            .child(row().pt(4.0).child(button(t, "home-live-connect", "Connect Google Analytics", Variant::Outline).on_press(|s: &mut App| s.show_page(Page::Channels))));
    };
    let mut p = Para::new(t);
    p.code(&crate::insights::int(r.active)).t(if r.active == 1.0 { " person is" } else { " people are" }).t(" on the site right now");
    match (r.visitors, r.views) {
        (Some(v), Some(w)) => {
            p.t(", with ").code(&crate::insights::int(v)).t(" visitors and ").code(&crate::insights::int(w)).t(" page views in the last 30 minutes.");
        }
        _ => {
            p.t(".");
        }
    }
    let flag = |code: &str| -> String { code.to_uppercase().chars().filter(|c| c.is_ascii_uppercase()).map(|c| char::from_u32(0x1F1E6 + (c as u32 - 'A' as u32)).unwrap_or(c)).collect() };
    let places: Vec<&(String, String, f64)> = r.countries.iter().take(3).collect();
    if !places.is_empty() {
        p.t(" Most are in ");
        for (j, (code, name, users)) in places.iter().enumerate() {
            if j > 0 {
                p.t(if j + 1 == places.len() { " and " } else { ", " });
            }
            p.t(&format!("{} {name} (", flag(code))).code(&crate::insights::int(*users)).t(")");
        }
        p.t(".");
    }
    if let Some((page, n)) = r.pages.first() {
        p.t(" The page read most is ").code(page).t(" with ").code(&crate::insights::int(*n)).t(" reading.");
    }
    home_card(t, "home-live", "On the site now", Some(("Realtime", |s: &mut App| s.show_section(crate::insights::Section::Realtime))))
        .child(home_para(t, p))
        .child(home_visual(t, "home-live-map").px(12.0).py(12.0).child(crate::ui::world::terrain(s, t, 260.0, &r.countries)))
}

/// The journey from being seen to paying: a column per step, each headed by its icon and
/// name, one band flowing through them that narrows as people drop off (soft layers around
/// it), the share still there in the middle, and the count and its change at the foot.
fn home_journey(s: &App, t: &Theme, i: Option<&crate::insights::Insights>) -> El {
    let steps = i.map(crate::ui::overview::funnel_steps).unwrap_or_default();
    let days = i.map(|i| i.days).unwrap_or(s.days);
    let c = home_card(t, "home-journey", "The journey", Some(("Funnel", |s: &mut App| s.show_section(crate::insights::Section::Funnel))));
    if steps.len() < 2 {
        let mut p = Para::new(t);
        p.t("There are not enough sources connected to follow people from seeing you to paying. Search Console shows who sees and clicks, a goal counts what they do, and Stripe counts who pays.");
        return c.child(home_para(t, p));
    }
    let mut p = Para::new(t);
    // Each step as what people did: "saw you in Google", "clicked through", "paid"; a goal reads "reached …".
    let did = |name: &str| -> String {
        match name {
            "Saw you in Google" => "saw you in Google".into(),
            "Clicked through" => "clicked through".into(),
            "Paid" => "paid".into(),
            other => {
                let mut c = other.chars();
                let first = c.next().map(|f| f.to_lowercase().collect::<String>()).unwrap_or_default();
                format!("reached {first}{}", c.as_str())
            }
        }
    };
    p.t(&format!("Over the last {days} days, of the ")).code(&crate::insights::int(steps[0].1)).t(&format!(" people who {}", did(&steps[0].0)));
    for (j, st) in steps.iter().enumerate().skip(1) {
        p.t(if j + 1 == steps.len() { " and " } else { ", " }).code(&crate::insights::int(st.1)).t(&format!(" {}", did(&st.0)));
    }
    let last = &steps[steps.len() - 1];
    p.t(": ").code(&format!("{:.2}%", last.1 / steps[0].1.max(1.0) * 100.0)).t(" of where it started.");
    if let Some((from, to, rate)) = steps.windows(2).filter(|w| w[0].1 > 0.0).map(|w| (w[0].0.clone(), w[1].0.clone(), w[1].1 / w[0].1)).min_by(|a, b| a.2.total_cmp(&b.2)) {
        p.t(&format!(" The biggest drop is from \"{from}\" to \"{to}\", where only ")).code(&format!("{:.1}%", rate * 100.0)).t(" go on, so that hand-off is where a fix pays most.");
    }
    let c = c.child(home_para(t, p));
    const W: f32 = 1000.0;
    const H: f32 = 200.0;
    let n = steps.len();
    let top = steps[0].1.max(1.0);
    // Half-heights by the square root of the share still there: the band thins sharply as
    // people drop off, and a step a thousand times smaller still shows as a line.
    let halves: Vec<f32> = steps.iter().map(|st| (0.44 * H * (st.1.max(0.0) / top).sqrt() as f32).clamp(1.5, 0.44 * H)).collect();
    let colw = W / n as f32;
    let half_at = |x: f32| -> f32 {
        let c = ((x / colw).floor() as usize).min(n - 1);
        let local = x - c as f32 * colw;
        // Flat across most of a column, then easing into the next across the boundary.
        let (from, to, p) = if local > 0.62 * colw && c + 1 < n {
            (halves[c], halves[c + 1], (local - 0.62 * colw) / (0.76 * colw))
        } else if local < 0.38 * colw && c > 0 {
            (halves[c - 1], halves[c], (local + 0.38 * colw) / (0.76 * colw))
        } else {
            (halves[c], halves[c], 0.0)
        };
        let e = p.clamp(0.0, 1.0);
        let e = e * e * (3.0 - 2.0 * e);
        from + (to - from) * e
    };
    let mid = H / 2.0;
    let band = |grow: f32, pad: f32| {
        let xs: Vec<f32> = (0..=200).map(|k| k as f32 * W / 200.0).collect();
        let mut pts: Vec<[f32; 2]> = xs.iter().map(|&x| [x, mid - (half_at(x) * grow + pad)]).collect();
        pts.extend(xs.iter().rev().map(|&x| [x, mid + (half_at(x) * grow + pad)]));
        pts
    };
    let ink = t.chart.primary;
    let mut sh = rune::Shape::new();
    sh = sh.fill(band(1.0, 26.0).into_iter().map(|[x, y]| [x, y.clamp(0.0, H)]).collect::<Vec<_>>(), ink.alpha(0.06));
    sh = sh.fill(band(1.0, 13.0).into_iter().map(|[x, y]| [x, y.clamp(0.0, H)]).collect::<Vec<_>>(), ink.alpha(0.12));
    sh = sh.fill(band(1.0, 0.0), ink.alpha(if t.dark { 0.75 } else { 0.9 }));
    let flow = rune::canvas(sh.view_box(W, H)).w_full().h(H).a11y_hidden();
    let icon_of = |k: usize| match k {
        0 => &icons::SEARCH,
        1 => &icons::LINK,
        _ if k + 1 == n => &icons::CHECK,
        _ => &icons::TARGET,
    };
    let mut heads = row().w_full();
    let mut middles = row().w_full().h(H).pin(Some(0.0), Some(0.0), None, Some(0.0));
    let mut feet = row().w_full();
    for (k, (name, v, d, src)) in steps.iter().enumerate() {
        let divider = |e: El| if k == 0 { e } else { e.border_sides([0.0, 0.0, 0.0, 1.0], t.border) };
        heads = heads.child(divider(
            col().key(format!("home-journey-head-{k}")).w(0.0).grow(1.0).min_w(0.0).gap(6.0).pt(4.0).pb(14.0).items_center()
                .child(ico(icon_of(k), 16.0, ink))
                .child(label(name.to_uppercase(), TextStyle::new(10.5, 600.0).lh(14.0).tracking(0.6), t.foreground).truncate()),
        ));
        let share = *v / top * 100.0;
        let share_text = if share >= 10.0 { format!("{share:.0}%") } else if share >= 1.0 { format!("{share:.1}%") } else { format!("{share:.2}%") };
        let on_band = halves[k] > 16.0;
        middles = middles.child(divider(
            col().w(0.0).grow(1.0).min_w(0.0).h_full().center()
                // On a thin band the share sits just above it, not across the line.
                .child(label(share_text, TextStyle::new(22.0, 500.0).lh(28.0).features("'tnum' 1"), if on_band { rune::Color::WHITE } else { t.foreground }).offset(0.0, if on_band { 0.0 } else { -(halves[k] + 30.0) })),
        ));
        feet = feet.child(divider(
            col().key(format!("home-journey-foot-{k}")).w(0.0).grow(1.0).min_w(0.0).gap(4.0).pt(14.0).items_center()
                .child(row().gap(6.0).center_y()
                    .child(label(crate::insights::int(*v), TextStyle::new(13.0, 500.0).lh(18.0).features("'tnum' 1"), t.foreground))
                    .children(d.map(|d| crate::ui::kit::change_chip(t, d, true))))
                .child(label(src.to_string(), type_::XS11, t.muted_foreground)),
        ));
    }
    c.child(home_visual(t, "home-journey-visual").child(
        col()
            .key("home-journey-flow")
            .w_full()
            .child(heads)
            .child(col().w_full().h(H).child(flow).child(middles))
            .child(feet),
    ))
}

/// What to pay attention to, as the read above it: a line on how much there is, then each
/// point as a short paragraph (what is happening, why it matters, what fixes it), most
/// pressing first, each opening where it is fixed.
fn home_attention(s: &App, t: &Theme, brand: &str, i: Option<&crate::insights::Insights>) -> El {
    let mut items: Vec<(u8, rune::Color, Para, Box<dyn Fn(&mut App)>)> = Vec::new();
    let report = s.ai_search.ready().and_then(|p| p.report.as_ref());
    let wrong = s.issues.ready().map(|l| l.iter().filter(|x| x.state == "WRONG").count()).unwrap_or(0);
    if wrong > 0 {
        let mut p = Para::new(t);
        p.b(&format!("{} {} a fact about {brand} wrong.", wrong, if wrong == 1 { "AI answer gets" } else { "AI answers get" }))
            .t(" They contradict facts you approved, and buyers repeat what assistants tell them. Correcting the page the answer draws on is the quickest fix.");
        items.push((0, t.wrong, p, Box::new(|s: &mut App| s.show_page(Page::AiAnswers))));
    }
    if let Some(r) = report {
        if let Some(leader) = r.share_of_voice.iter().filter(|b| !b.is_business).max_by_key(|b| b.answers.n) {
            if leader.answers.n > r.headline.mentioned.n {
                let mut p = Para::new(t);
                p.logo(&leader.brand, brand_icon(s, &leader.brand, false)).b(" is named more often than you.").t(" It appears in ").code(&format!("{} of {}", leader.answers.n, leader.answers.d.max(leader.answers.n))).t(" answers against ").code(&format!("{} of {}", r.headline.mentioned.n, r.headline.mentioned.d)).t(&format!(" for {brand}. The questions where it wins are the ones to write for."));
                items.push((1, t.partial, p, Box::new(|s: &mut App| s.show_page(Page::AiSearch))));
            }
        }
        if r.headline.negative_mentions > 0 {
            let n = r.headline.negative_mentions;
            let mut p = Para::new(t);
            p.b(&format!("{} {} as negative.", n, if n == 1 { "answer reads" } else { "answers read" })).t(" Read what they say and which sources they lean on: a review or forum thread is often behind it.");
            items.push((1, t.partial, p, Box::new(|s: &mut App| s.show_page(Page::AiSearch))));
        }
        let own = &r.headline.answers_citing_own_site;
        if own.d > 0 && (own.n as f64) < own.d as f64 * 0.25 {
            let mut p = Para::new(t);
            p.b("Answers rarely use your site.").t(" It is a source in only ").code(&format!("{} of {}", own.n, own.d)).t(" answers");
            if let Some(d) = r.citations.top_domains.first() {
                p.t(", while ").logo(&d.domain, site_icon(s, &d.domain)).t(" is cited ").code(&d.citations.to_string()).t(" times");
            }
            p.t(". Pages that state prices, features and comparisons plainly are the ones assistants quote.");
            items.push((2, t.unknown, p, Box::new(|s: &mut App| s.show_page(Page::AiSearch))));
        }
    }
    if let Some(i) = i {
        if let Some((_, Some(d))) = home_metric(&i.search, "Clicks") {
            if d <= -0.1 {
                let mut p = Para::new(t);
                p.b(&format!("Google clicks fell {:.0}%.", -d * 100.0)).t(" Against the period before. The pages and searches that lost the most show where to look first.");
                items.push((0, t.wrong, p, Box::new(|s: &mut App| s.show_section(crate::insights::Section::Performance))));
            }
        }
        if i.health.open_findings > 0 {
            let n = i.health.open_findings;
            let mut p = Para::new(t);
            p.b(&format!("{} site {} open.", n, if n == 1 { "issue is" } else { "issues are" })).t(" Found when the site was last inspected. Each one can keep a page out of search and out of answers.");
            items.push((1, t.partial, p, Box::new(|s: &mut App| s.show_page(Page::Overview))));
        }
        if matches!(i.search, crate::insights::Source::NotConnected(_)) {
            let mut p = Para::new(t);
            p.b("Search Console is not connected.").t(" Without it there is no SEO picture: the searches you show up for, the clicks and the pages behind them.");
            items.push((2, t.unknown, p, Box::new(|s: &mut App| s.show_page(Page::Channels))));
        }
        if i.realtime.is_none() {
            let mut p = Para::new(t);
            p.b("Google Analytics is not connected.").t(" Connect it to see visitors, the live map and the journey from first visit to paying.");
            items.push((2, t.unknown, p, Box::new(|s: &mut App| s.show_page(Page::Channels))));
        }
    }
    items.sort_by_key(|x| x.0);
    let n = items.len();
    let words = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight"];
    let count = words.get(n).map(|w| w.to_string()).unwrap_or_else(|| n.to_string());
    let mut intro = Para::new(t);
    if n == 0 {
        intro.t("Nothing needs you right now. The answers, the site and search are all where they should be.");
    } else {
        intro.t(&format!("{count} {} the numbers point at, the most pressing first. Each opens where it is fixed.", if n == 1 { "thing" } else { "things" }));
    }
    let mut c = home_card(t, "home-attention", "Pay attention to", None).child(home_para(t, intro));
    let mut list = col().w_full().gap(4.0).pt(4.0);
    for (j, (_, tone, p, go)) in items.into_iter().enumerate() {
        list = list.child(
            row()
                .key(format!("home-attention-{j}"))
                .w_full()
                .max_w(860.0)
                .px(12.0)
                .py(10.0)
                .mx(-12.0)
                .gap(12.0)
                .radius(10.0)
                .items_start()
                .role("button")
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover(t.hover_tint)
                .motion(CONTROL)
                .on_press(move |s: &mut App| go(s))
                .child(el().size(8.0, 8.0).mt(10.0).radius(4.0).fill(tone))
                .child(col().grow(1.0).min_w(0.0).child(home_para(t, p)))
                .child(ico(&icons::CHEVRON_RIGHT, 14.0, t.muted_foreground).mt(7.0)),
        );
    }
    if n > 0 {
        c = c.child(list);
    }
    c
}

/// The brief's prose: Inter body at `size`, headings a clear step above it.
fn home_prose(t: &Theme, k: &Kit, size: f32, line: f32) -> MarkdownStyle {
    MarkdownStyle::from_kit(k)
        .text(t.foreground)
        .body_font(TextStyle::new(size, 400.0).lh(line))
        .strong_weight(600.0)
        .heading_font(1, TextStyle::new(26.0, 600.0).lh(34.0).tracking(-0.4))
        .heading_font(2, TextStyle::new(21.0, 600.0).lh(28.0).tracking(-0.3))
        .heading_font(3, TextStyle::new(17.0, 600.0).lh(26.0))
}

/// What waits in the Inbox, low in the report column: each decision opens there to be
/// decided. `scroll` lets its items scroll in the space left (the wide layout).
fn home_inbox(s: &App, t: &Theme, scroll: bool) -> El {
    let items = s.inbox();
    let now = crate::format::now();
    let count = match items.len() {
        0 => "Nothing waiting".to_string(),
        1 => "1 waiting".to_string(),
        n => format!("{n} waiting"),
    };
    let header = row()
        .w_full()
        .h(28.0)
        .center_y()
        .child(label("Inbox", TextStyle::new(16.0, 600.0).lh(22.0), t.foreground).role("heading").grow(1.0))
        .child(label(count, type_::XS, t.muted_foreground));
    let mut c = col().key("home-inbox").w_full().gap(8.0).pt(28.0).child(header);
    if scroll {
        c = c.grow(1.0).min_h(0.0);
    }
    if items.is_empty() {
        return c.child(label("Nothing is waiting on you. Work the agent prepares for your approval shows up here.", type_::XS.lh(18.0), t.muted_foreground).wrap());
    }
    let mut list = col().key("home-inbox-list").w_full().gap(8.0);
    for d in items.iter() {
        let key = d.key.clone();
        list = list.child(
            col()
                .key(format!("home-inbox-{}", d.key))
                .w_full()
                .px(16.0)
                .py(12.0)
                .gap(4.0)
                .radius(12.0)
                .border(1.0, t.border)
                .fill(t.card)
                .role("button")
                .label(d.title.clone())
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover(t.hover_tint)
                .motion(CONTROL)
                .on_press(move |s: &mut App| {
                    s.show_page(Page::Inbox);
                    s.select_decision(&key);
                })
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(label(d.label.clone(), type_::XS11, t.muted_foreground).truncate().grow(1.0).min_w(0.0))
                        .child(label(crate::format::relative(d.created_at.as_deref(), now), type_::XS11, t.muted_foreground)),
                )
                .child(label(d.title.clone(), type_::SM_MEDIUM, t.foreground).wrap().max_lines(2)),
        );
    }
    if scroll {
        c.child(col().key("home-inbox-scroll").w_full().grow(1.0).min_h(0.0).child(list).scroll(ScrollSpec { stick_bottom: false }))
    } else {
        c.child(list)
    }
}

fn home_figure(t: &Theme, key: &str, value: &str, name: &str) -> El {
    col()
        .key(key)
        .w(0.0)
        .grow(1.0)
        .gap(2.0)
        .child(label(value, TextStyle::new(22.0, 500.0).lh(28.0).features("'tnum' 1"), t.foreground))
        .child(label(name, type_::XS, t.muted_foreground))
}

fn home_row(t: &Theme, key: &str, kind: &str, body: &str, dot: rune::Color, page: Page) -> El {
    col()
        .key(key)
        .w_full()
        .px(16.0)
        .py(13.0)
        .gap(6.0)
        .radius(12.0)
        .border(1.0, t.border)
        .fill(t.card)
        .role("button")
        .label(format!("{kind}. {body}"))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .hover(t.hover_tint)
        .motion(CONTROL)
        .on_press(move |s: &mut App| s.show_page(page))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
                .child(label(kind, type_::SM_MEDIUM, t.foreground).grow(1.0).min_w(0.0))
                .child(ico(&icons::MAXIMIZE_2, 13.0, t.muted_foreground)),
        )
        .child(label(body, type_::XS.lh(18.0), t.muted_foreground).wrap().pl(16.0))
}

/// Visibility score, how often the brand is named, its usual position, and how often its site is cited.
fn home_figures(s: &App) -> (String, String, String, String) {
    let Some(report) = s.ai_search.ready().and_then(|p| p.report.as_ref()) else {
        return ("—".into(), "—".into(), "—".into(), "—".into());
    };
    let h = &report.headline;
    let score = h.visibility_score.map(|n| format!("{n:.0}")).unwrap_or_else(|| "—".into());
    let named = h.mentioned.share.map(|n| format!("{n:.0}%")).unwrap_or_else(|| if h.mentioned.d == 0 { "—".into() } else { format!("{} of {}", h.mentioned.n, h.mentioned.d) });
    let position = h.average_position.map(|n| format!("#{n:.1}")).unwrap_or_else(|| "—".into());
    let cited = h.answers_citing_own_site.share.map(|n| format!("{n:.0}%")).unwrap_or_else(|| if h.answers_citing_own_site.d == 0 { "—".into() } else { format!("{} of {}", h.answers_citing_own_site.n, h.answers_citing_own_site.d) });
    (score, named, position, cited)
}

/// A share as a whole percent, or "n of d" when no share was recorded.
fn frac_text(f: &crate::ai_search::Frac) -> String {
    f.share.map(|p| format!("{p:.0}%")).unwrap_or_else(|| format!("{} of {}", f.n, f.d))
}

/// The brief's copy: a one-line takeaway (figures as inline code), when it was last checked,
/// and the one next step as its title, its reason and the request it sends the agent.
fn home_copy(s: &App, brand: &str) -> (String, Option<String>, Option<(String, String, String)>) {
    use std::fmt::Write;
    let Some(page) = s.ai_search.ready() else {
        let lead = match &s.ai_search {
            Load::Failed(e) => format!("The latest answers could not be read. {e}"),
            _ => format!("{brand} has no checked AI answers on screen yet."),
        };
        return (lead, None, None);
    };
    let tr = &page.tracking;
    let now = crate::format::now();
    let fresh = if tr.running {
        Some("Asking the tracked questions now. This page updates when the answers are in.".to_string())
    } else {
        tr.last_run_at.as_deref().map(|last| {
            let mut f = format!("Checked {}", crate::format::relative(Some(last), now));
            if !tr.prompts.is_empty() {
                let _ = write!(f, " across {} questions", tr.prompts.len());
            }
            if let Some(next) = tr.next_run_at.as_deref() {
                let _ = write!(f, ". The next check is {}", crate::format::relative(Some(next), now));
            }
            f.push('.');
            f
        })
    };
    let Some(report) = &page.report else {
        return (format!("{brand} has not been checked in AI answers yet. The first check fills this page with where you stand and what to do next."), fresh, None);
    };
    let h = &report.headline;
    let days = page.days.max(1);
    let halves = (report.trend.len() >= 4).then(|| {
        let half = report.trend.len() / 2;
        let share = |d: &[crate::ai_search::Day]| {
            let (n, a) = d.iter().fold((0u32, 0u32), |(n, a), x| (n + x.brand_mentioned, a + x.answers));
            (a > 0).then(|| n as f64 * 100.0 / a as f64)
        };
        (share(&report.trend[..half]), share(&report.trend[half..]))
    });
    // The takeaway.
    let lead = if h.mentioned.d == 0 {
        format!("How often AI answers name {brand} is not measured yet.")
    } else {
        let mut l = format!("**{brand} is named in `{}` of AI answers** over the last {days} days", frac_text(&h.mentioned));
        match halves {
            Some((Some(a), Some(b))) if (b - a).abs() >= 3.0 => {
                let _ = write!(l, ", {} from `{a:.0}%` early in the period to `{b:.0}%` lately.", if b > a { "rising" } else { "falling" });
            }
            _ => l.push('.'),
        }
        if let Some(p) = h.average_position {
            let _ = write!(l, " When named, you land around position `#{p:.1}`.");
        }
        l
    };
    // The one next step.
    let next = report.content_gaps.first().map(|gap| {
        let who = if gap.competitors_named.is_empty() { "other brands".to_string() } else { gap.competitors_named.join(", ") };
        let mut body = format!("Buyers ask \"{}\" and the answers name **{who}**, not {brand}.", gap.prompt);
        if !gap.sources_cited.is_empty() {
            let cited: Vec<String> = gap.sources_cited.iter().take(3).map(|x| format!("`{x}`")).collect();
            let _ = write!(body, " Those answers cite {}.", cited.join(", "));
        }
        match &gap.closest_own_page {
            Some(p) => {
                let _ = write!(body, " Your closest page is `{p}`, and the answers do not use it yet.");
            }
            None => body.push_str(" No page on your site answers it yet."),
        }
        let request = format!(
            "Buyers ask \"{}\" and AI answers name {who} instead of {brand}. Look at what those answers cite and propose the page or change that would get {brand} named there, for me to approve.",
            gap.prompt
        );
        ("Get into the answers you're missing".to_string(), body, request)
    });
    (lead, fresh, next)
}

fn home_competitor(s: &App) -> String {
    let Some(report) = s.ai_search.ready().and_then(|p| p.report.as_ref()) else {
        return "No competitor mentions are saved yet.".into();
    };
    let Some(leader) = report.share_of_voice.iter().filter(|b| !b.is_business).max_by_key(|b| b.answers.n) else {
        return "No competitor was named in the saved answers.".into();
    };
    let pos = leader.average_position.map(|p| format!(" around position {p:.1}")).unwrap_or_default();
    format!("{} showed up in {} of {} answers{pos}.", leader.brand, leader.answers.n, leader.answers.d.max(leader.answers.n))
}

fn home_brand(s: &App, brand: &str) -> String {
    let Some(report) = s.ai_search.ready().and_then(|p| p.report.as_ref()) else {
        return format!("Nothing saved yet about how answers describe {brand}.");
    };
    let own = &report.headline.answers_citing_own_site;
    let cite = if own.d == 0 { "Citations of the site are not measured yet.".into() } else { format!("The site was cited in {} of {} answers.", own.n, own.d) };
    let tone = match report.headline.negative_mentions {
        0 => "None of the saved answers read as negative.".into(),
        1 => "1 saved answer reads as negative.".into(),
        n => format!("{n} saved answers read as negative."),
    };
    format!("{cite} {tone}")
}

fn home_improvement(s: &App) -> String {
    if let Some(gap) = s.ai_search.ready().and_then(|p| p.report.as_ref()).and_then(|r| r.content_gaps.first()) {
        let who = if gap.competitors_named.is_empty() { "other brands".into() } else { gap.competitors_named.join(", ") };
        return format!("Buyers ask \"{}\" and the answers name {who} instead.", gap.prompt);
    }
    let wrong = s.issues.ready().map(|list| list.iter().filter(|i| i.state == "WRONG").count()).unwrap_or(0);
    if wrong > 0 {
        return format!("{wrong} saved answers still disagree with an approved fact.");
    }
    "No gap is waiting in the saved answers.".into()
}

fn chat_session(s: &App, t: &Theme, k: &Kit, layout: ChatLayout) -> El {
    let side = layout == ChatLayout::Side;
    if !side && s.home && s.chat_id.is_none() && !s.general {
        return home_board(s, t, k);
    }
    // The side chat keeps the same reading width: dragged wide in split view, its lines would otherwise run edge to edge.
    let column = s.prefs.chat_width.max();
    let split = !side && s.side_shown() && !s.side_panel_duplicates_page();
    let business = s.active_business().map(|b| b.name.clone()).unwrap_or_else(|| "this business".into());
    // Beside Analytics the native transcript is off (`ui::view`), so this one is drawn.
    // Words WKWebView needs a non-zero layout rect; native Rune transcript is the reliable default.
    if s.prefs.words_webview && s.words_transcript_webview() && !side && !s.side_shows_overview() {
        return words_webview(s, t, k, column, &business);
    }
    let messages = s.transcript();

    // Messages land where they belong: no rise and no glide, so opening a chat
    // or starting a turn never slides the column up the window. Another chat
    // crossfades in over the last one instead of blanking and popping.
    let shown = s
        .chat_id
        .as_deref()
        .or_else(|| s.conversation.ready().map(|c| c.id.as_str()))
        .unwrap_or(if matches!(s.turn, Turn::Working { .. } | Turn::Failed { .. }) {
            "sending"
        } else {
            "none"
        });
    let turns: Vec<usize> = messages.iter().enumerate().filter(|(_, m)| m.role == "user").map(|(i, _)| i).collect();
    let mut list = col()
        .key(format!("{}{shown}", if side { "side-messages-" } else { "messages-" }))
        .w_full()
        .gap(if side { 8.0 } else { 12.0 })
        .pt(if side { 8.0 } else { 24.0 })
        .pb(if side { 8.0 } else { 16.0 })
        .transition(Transition::opacity());
    list = list.max_w(column);
    match &s.conversation {
        // Only a slow load says so: a quick one goes straight to the chat.
        Load::Loading if messages.is_empty() => {
            list = list.child(label("Opening the chat…", type_::SM_13, t.muted_foreground).key("chat-loading").transition(Transition::opacity()).enter_delay(0.4));
        }
        Load::Failed(e) => {
            let e = e.clone();
            list = list.child(failure(t, "chat-failed", &e, |s: &mut App| s.refresh()));
        }
        _ => {}
    }
    if let Some(info) = s.conversation.ready().and_then(|c| c.session.clone()) {
        if let Some(parent) = info.parent_session_id.clone() {
            list = list.child(helper_banner(t, &info, parent));
        }
    }
    let statuses = task_statuses(&messages);
    // The message just sent opens a fresh page: it and all that follows sit in
    // a block at least as tall as the chat, so it rests at the top with the
    // reply growing under it, rather than at the bottom under the last answer.
    let pin = if side || !s.pin_latest_turn { None } else { turns.last().copied() };
    let mut head: Option<El> = None;
    for (i, m) in messages.iter().enumerate() {
        if Some(i) == pin {
            head = Some(std::mem::replace(&mut list, col().key("latest-turn").w_full().gap(12.0)));
        }
        if let Some(note) = handover(s, &messages, i) {
            list = list.child(divider(t, &format!("handover-{i}"), Some(&brand_of(m)), &note));
        }
        if m.origin.as_ref().is_some_and(|o| o.kind == "wake") {
            let title = m.origin.as_ref().and_then(|o| o.title.clone()).unwrap_or_else(|| "Helper results arrived. Continuing".into());
            list = list.child(divider(t, &format!("wake-{i}"), None, &title));
            continue;
        }
        // The weekly brief's instructions are OpenRecord's, not the person's words.
        if m.role == "user" && crate::chat::is_brief_request(&m.text) {
            list = list.child(divider(t, &format!("brief-{i}"), None, "Scheduled weekly brief"));
            continue;
        }
        let mut item = message(s, t, k, i, m, &statuses);
        if !side && m.role == "user" {
            let owner = shown.to_string();
            item = item.on_layout(move |s: &mut App, rect: [f32; 4]| s.timeline.mark(&owner, i, rect[1]));
        }
        list = list.child(item);
    }
    match &s.turn {
        Turn::Working { progress, .. } => {
            // The steps it is following, ticking off as they finish.
            if let Some(plan) = &progress.plan {
                list = list.child(plan_card(t, "plan-live", plan, true));
            }
            // Questions it left while it carries on, answerable now.
            for b in &progress.blanks {
                list = list.child(blank_card(s, t, b));
            }
            // What the person sent while it works, where they sent it, with whether the agent has it yet.
            for n in &s.steer {
                list = list.child(steer_note(s, t, n));
            }
            if !progress.answer.is_empty() {
                list = list.child(live_reply(t, k, &progress.answer));
            }
            // What it is doing now, under the person's message and the reply
            // as it streams, as Claude Code keeps it: never at the top of the chat.
            list = list.children(live_status(s, t, k));
        }
        Turn::Failed { error, message } => {
            // The web's failed note: right-aligned, small, with Retry when there is a message to resend.
            let mut note = row().key("turn-failed").self_end().gap(6.0).center_y().live_region(LiveRegion::Polite).child(label(error.clone(), type_::XS11, t.muted_foreground).wrap());
            if !message.is_empty() {
                note = note.child(
                    label("Retry", TextStyle::new(11.0, 500.0).lh(16.0), t.foreground)
                        .key("turn-retry")
                        .role("button")
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .on_press_tx(|s: &mut App, tx| s.retry(tx)),
                );
            }
            // The model was the problem: one press tries the message on another ready model.
            if let Some(other) = s.retry_model() {
                let (value, name) = (other.value.clone(), other.name.clone());
                note = note.child(
                    label(format!("Try with {name}"), TextStyle::new(11.0, 500.0).lh(16.0), t.foreground)
                        .key("turn-retry-other")
                        .role("button")
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .on_press_tx(move |s: &mut App, tx| s.retry_with(value.clone(), tx)),
                );
            }
            list = list.child(note);
        }
        Turn::Idle => {
            if let Some(text) = &s.pending_answer {
                list = list.child(live_reply(t, k, text));
            }
        }
    }
    if let Some(w) = work_pane(s, t, &messages) {
        list = list.child(w.pt(12.0));
    }
    if let Some(h) = head {
        // The chat's height less the list's bottom padding and a little air above the message.
        let tail = list.min_h((s.transcript_h - 16.0 - 12.0).max(0.0));
        list = h.child(tail);
    }

    let transcript = col()
        .key("transcript")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        // Both sides as the composer's, so replies start at its left edge and
        // the person's bubbles end at its right edge.
        // Split view gives each pane wider margins, so neither reads as a full-width wall of text.
        .px(if split { 36.0 } else { 24.0 })
        .on_layout({
            let track_timeline = !side;
            move |s: &mut App, rect: [f32; 4]| {
                if track_timeline {
                    s.timeline.top = rect[1];
                    s.transcript_h = rect[3];
                }
            }
        })
        .child(col().w_full().items_center().child(list))
        .scroll(ScrollSpec { stick_bottom: true })
        .scroll_edge_fade(if side { 10.0 } else { 16.0 });

    let mut body = col()
        .key(if side { "side-transcript-body" } else { "transcript-body" })
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(transcript);
    // Not in split view: beside an open side panel the chat is narrow and the rail crowds it.
    if !side && !split {
        body = body.children(timeline_rail(s, t, shown, &messages, &turns));
    }
    // A helper opened from here draws beside the panel, as an artifact does (`ui::workspace`).
    let lit = !side
        && messages.is_empty()
        && s.chat_id.is_none()
        && matches!(s.conversation, Load::Idle)
        && matches!(s.turn, Turn::Idle)
        && (s.home || s.general);
    let slot = if side { ComposerSlot::Side } else { ComposerSlot::Main };
    col()
        .key(if side { "side-agent-session" } else { "agent" })
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .children(if lit { window_light(s, t) } else { None })
        .child(body)
        .child(composer(s, t, &business, slot, false))
}

/// Agent chat with the transcript in `@pierre/words` (WKWebView); composer stays native Rune.
fn words_webview(s: &App, t: &Theme, k: &Kit, column: f32, business: &str) -> El {
    let messages = s.transcript();
    // Keep the transcript slot mounted so the Words webview always has a layout rect (never swap it for Home).
    let stack = col().key("words-stack").w_full().grow(1.0).min_h(0.0).child(
        col()
            .key("words-transcript-slot")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(el().key("words-slot-spacer").w_full().h_full()),
    );
    let body = col()
        .key("transcript-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .on_layout(|s: &mut App, rect: [f32; 4]| s.words_rect = Some(rect))
        .child(
            col()
                .w_full()
                .max_w(column)
                .grow(1.0)
                .min_h(0.0)
                .h_full()
                .child(stack.w_full().h_full()),
        );
    let lit = messages.is_empty()
        && s.chat_id.is_none()
        && matches!(s.conversation, Load::Idle)
        && matches!(s.turn, Turn::Idle)
        && (s.home || s.general);
    col()
        .key("agent")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .children(if lit { window_light(s, t) } else { None })
        .child(body)
        .children(words_working_status(s, t, k, column))
        .child(composer(s, t, business, ComposerSlot::Main, false))
}

/// Home's backdrop while idle: the chosen picture (or the built-in scene for
/// this theme) as a dither (`crate::backdrop`). Faded back so the composer
/// stays the brightest thing; it takes no input and is hidden from assistive tech.
fn window_light(s: &App, t: &Theme) -> Option<El> {
    let pixels = crate::backdrop::current(s.prefs.home_background, t.dark)?;
    Some(
        el()
            .key("home-bg")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pixels_fit(&pixels, rune::SurfaceFit::Fill)
            .opacity(if t.dark { 0.5 } else { 0.6 })
            .clip_rounded(0.0)
            .a11y_hidden(),
    )
}

fn timeline_rail(s: &App, t: &Theme, owner: &str, messages: &[Message], turns: &[usize]) -> Option<El> {
    if turns.len() < 2 { return None; }
    let active = s.timeline.active(owner, turns);
    let mut marks = col().key("timeline-marks").w(20.0).gap(2.0);
    for (number, &index) in turns.iter().enumerate() {
        let key = format!("timeline-turn-{index}");
        let hovered = s.row_hover.as_deref() == Some(key.as_str());
        let on = active == Some(index);
        let text = messages[index].text.split_whitespace().collect::<Vec<_>>().join(" ");
        let preview: String = text.chars().take(120).collect();
        let preview = if text.chars().count() > 120 { format!("{preview}…") } else { preview };
        marks = marks.child(row().key(key.clone()).w(20.0).h(10.0).center_y()
            .role("button").label(format!("Go to turn {}: {preview}", number + 1)).help(preview)
            .focusable(true).cursor(Cursor::Pointer)
            .on_hover_change(super::widgets::track_hover(key))
            .on_press_tx(move |_s: &mut App, tx| tx.scroll_key_to(format!("msg-{index}"), 16.0))
            .child(el().key(format!("timeline-tick-{index}")).w(if on || hovered { 14.0 } else { 6.0 }).h(1.5).radius(0.75)
                .fill(t.foreground.alpha(if on || hovered { 0.65 } else { 0.22 })).motion(CONTROL)));
    }
    Some(col().key("conversation-timeline").w(20.0).pin(Some(4.0), Some(16.0), None, Some(16.0)).justify_center()
        .child(marks.max_h(360.0).min_h(0.0).shrink().scroll(ScrollSpec { stick_bottom: false })))
}

/// Vertical offset for Home and the side launcher so they line up in a tall window.
pub(super) fn home_stack_top(s: &App) -> f32 {
    let height = if s.window.1 > 0.0 { s.window.1 / s.zoom().max(0.1) } else { 800.0 };
    ((height - 48.0 - 150.0) * 0.32).max(32.0)
}

/// Home before the first message: empty room above the composer until we add content here.
fn start(s: &App, _t: &Theme, _business: &str) -> El {
    el()
        .key("start-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
}

/// What the agent produced in this chat (`WorkPane`): the proposals its replies
/// saved that still wait for a decision, and the drafts that were accepted.
fn work_pane(s: &App, t: &Theme, messages: &[Message]) -> Option<El> {
    let proposals = s.proposals.ready()?;
    let ids: std::collections::HashSet<&str> =
        messages.iter().filter(|m| m.role != "user").flat_map(|m| m.decisions.iter()).filter(|r| r.kind == "AGENT_PROPOSAL").map(|r| r.id.as_str()).collect();
    let linked: Vec<&crate::api::Proposal> = proposals.iter().filter(|p| ids.contains(p.id.as_str())).collect();
    let open: Vec<chat::DecisionRef> = linked.iter().filter(|p| p.status == "PROPOSED").map(|p| chat::DecisionRef { kind: "AGENT_PROPOSAL".into(), id: p.id.clone() }).collect();
    let kept: Vec<&&crate::api::Proposal> = linked.iter().filter(|p| p.status == "APPROVED" && p.is_draft()).collect();
    if open.is_empty() && kept.is_empty() {
        return None;
    }
    let mut c = col().key("work-pane").w_full().gap(20.0);
    let cards = decisions(s, t, usize::MAX - 1, &open);
    if !cards.is_empty() {
        c = c.child(
            col()
                .w_full()
                .gap(8.0)
                .label("Waiting for your decision")
                .child(row().gap(6.0).center_y().child(el().size(6.0, 6.0).radius(3.0).fill(t.review)).child(label(format!("Waiting for your decision ({})", cards.len()), type_::XS_MEDIUM, t.foreground)))
                .children(cards),
        );
    }
    if !kept.is_empty() {
        let open_ = s.drafts_open;
        let mut d = col().w_full().gap(8.0).child(
            label(format!("Accepted drafts ({}), {}", kept.len(), if open_ { "hide" } else { "view" }), type_::XS_MEDIUM, t.muted_foreground)
                .key("drafts-toggle")
                .role("button")
                .expanded(open_)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover_group()
                .group_color(t.foreground)
                .on_press(|s: &mut App| s.drafts_open = !s.drafts_open),
        );
        if open_ {
            for p in kept {
                d = d.child(draft_card(s, t, p));
            }
        }
        c = c.child(d);
    }
    Some(c)
}

/// An accepted draft (`SavedDraft`): what it is, its text to copy, and its evidence.
fn draft_card(s: &App, t: &Theme, p: &crate::api::Proposal) -> El {
    let mut c = col().key(format!("draft-{}", p.id)).w_full().gap(10.0).padding(16.0).radius(10.0).fill(t.card).hover_group().child(label(format!("{} (accepted)", p.draft_name()), type_::XS_MEDIUM, t.foreground)).child(label(p.message.clone(), type_::XS, t.foreground).wrap());
    match &p.payload {
        Some(pl) => {
            let when = pl.generated_at.as_deref().map(crate::format::date_time).unwrap_or_default();
            c = c.child(label(format!("Prepared {when}. Accepting it saves the draft. Nothing is published or sent."), type_::XS, t.muted_foreground).wrap());
            if let Some(text_) = pl.text.clone().filter(|x| !x.is_empty()) {
                let copy = text_.clone();
                let copied = s.copied == Some(usize::MAX - 2);
                c = c
                    .child(col().w_full().max_h(384.0).child(label(text_, type_::XS.lh(20.0), t.foreground).wrap().selectable(true)).scroll(ScrollSpec { stick_bottom: false }))
                    .child(
                        row()
                            .key(format!("draft-copy-{}", p.id))
                            .size(24.0, 24.0)
                            .radius(6.0)
                            .center()
                            .role("button")
                            .label(if copied { "Copied" } else { "Copy draft" })
                            .help(if copied { "Copied" } else { "Copy" })
                            .cursor(Cursor::Pointer)
                            .hover(t.hover_tint)
                            .on_press_tx(move |s: &mut App, tx| {
                                tx.copy(copy.clone());
                                s.copied = Some(usize::MAX - 2);
                            })
                            .child(ico(if copied { &icons::CHECK } else { &icons::COPY }, 14.0, t.muted_foreground)),
                    );
            }
            if !pl.references.is_empty() {
                let mut refs = row().w_full().gap(8.0).flex_wrap().label("Where this came from");
                for (j, r) in pl.references.iter().enumerate() {
                    let mut l = label(if r.text.is_empty() { "Source".to_string() } else { r.text.clone() }, type_::XS, t.foreground).key(format!("draft-ref-{j}"));
                    if let Some(u) = r.url().map(str::to_string) {
                        l = l.role("link").cursor(Cursor::Pointer).help(u.clone()).on_press_tx(move |s: &mut App, tx| {
                            s.open_link(&u, tx);
                        });
                    }
                    refs = refs.child(l);
                }
                c = c.child(refs);
            }
        }
        None => c = c.child(label("Sources not available", type_::XS, t.muted_foreground)),
    }
    shadows(c, &t.card_shadow)
}

/// A helper session opened from the conversation, to review (`HelperPane`): its
/// own card beside the panel, as an artifact opens, sliding in from the right.
/// Read-only; "Open as main chat" lives on the panel strip, beside widen. Escape
/// or the close button slides it away.
pub fn helper_pane(s: &App, t: &Theme, k: &Kit, id: &str, load: &Load<crate::api::Conversation>) -> El {
    let body = match load {
        Load::Ready(c) => {
            let statuses = task_statuses(&c.messages);
            // A reading column, as the main chat keeps one: lines stay short
            // enough to read however wide the panel is.
            let mut list = col().w_full().max_w(s.prefs.chat_width.max()).gap(12.0);
            for (i, m) in c.messages.iter().enumerate() {
                // Keys and folds of their own, apart from the main conversation's.
                list = list.child(message(s, t, k, 100_000 + i, m, &statuses));
            }
            // What was sent to the helper from the panel, while it answers (`panel_thread`).
            if let Some(th) = s.panel_threads.get(&format!("helper:{id}")) {
                list = list.children(panel_turn(s, t, k, &th.turn, &c.messages));
            }
            col().w_full().items_center().px(24.0).pb(24.0).child(list)
        }
        Load::Failed(e) => col().w_full().padding(20.0).child(label(e.clone(), type_::SM_13, t.muted_foreground).wrap()),
        _ => col().w_full().padding(20.0).child(label("Opening the helper…", type_::SM_13, t.muted_foreground)),
    };
    col()
        .key(format!("helper-{id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.background)
        .role("complementary")
        .label("Helper session")
        .child(col().w_full().grow(1.0).min_h(0.0).child(body).scroll(ScrollSpec { stick_bottom: true }))
}

/// A panel thread's turn under way, after what is stored: the message on its
/// way (until it is stored) and the live status; or why it failed.
fn panel_turn(s: &App, t: &Theme, k: &Kit, turn: &Turn, stored: &[Message]) -> Vec<El> {
    let mut out = Vec::new();
    match turn {
        Turn::Working { message, progress, started, stopping, .. } => {
            let already = stored.iter().rev().find(|m| m.role == "user").is_some_and(|m| &m.text == message);
            if !already && !message.is_empty() {
                out.push(col().key("panel-sending").w_full().items_end().child(user_bubble(s, t, message)));
            }
            if !progress.answer.is_empty() {
                out.push(live_reply(t, k, &progress.answer).key("panel-live-reply"));
            }
            let ms = started.elapsed().as_millis() as i64;
            out.push(col().key("panel-working-status").w_full().pt(4.0).child(live_trace(s, t, k, progress, ms, *stopping).w_full().min_w(0.0)));
        }
        Turn::Failed { error, .. } => out.push(label(error.clone(), type_::XS11, t.muted_foreground).key("panel-failed").wrap()),
        Turn::Idle => {}
    }
    out
}

/// A document's or the browser's own thread, above the panel's chat box:
/// what was asked here and answered here, scrolling within a card that never
/// takes more than about half the panel. Folded away, the next message brings it back.
pub fn panel_thread_card(s: &App, t: &Theme, k: &Kit) -> Option<El> {
    let key = s.panel_key().filter(|k| !k.starts_with("helper:"))?;
    let th = s.panel_threads.get(&key)?;
    let messages = s.panel_messages(th);
    if th.hidden || (messages.is_empty() && matches!(th.turn, Turn::Idle)) {
        return None;
    }
    let statuses = task_statuses(&messages);
    let mut list = col().key(format!("panel-thread-{key}")).w_full().gap(10.0).px(14.0).pt(10.0).pb(12.0);
    let stored = th.log.ready().map(|c| c.messages.len()).unwrap_or(0);
    for (i, m) in messages.iter().enumerate().take(stored) {
        // Keys and folds of their own, apart from the main chat's and a helper's.
        list = list.child(message(s, t, k, 200_000 + i, m, &statuses));
    }
    list = list.children(panel_turn(s, t, k, &th.turn, &messages[..stored.min(messages.len())]));
    let head = row()
        .w_full()
        .px(14.0)
        .pt(10.0)
        .gap(8.0)
        .center_y()
        .child(ico(&icons::MESSAGES_SQUARE, 13.0, t.muted_foreground))
        .child(label("Asked here", type_::XS_MEDIUM, t.muted_foreground).grow(1.0))
        .child(
            row()
                .key("panel-thread-hide")
                .size(22.0, 22.0)
                .radius(6.0)
                .center()
                .role("button")
                .label("Hide this conversation")
                .help("Hide")
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover(t.hover_tint)
                .on_press(|s: &mut App| s.hide_panel_thread())
                .child(ico(&icons::X, 12.0, t.muted_foreground)),
        );
    Some(shadows(
        col()
            .key("panel-thread")
            .w_full()
            .radius(12.0)
            .fill(t.card)
            .border(1.0, t.border)
            .clip_rounded(12.0)
            .child(head)
            .child(col().key("panel-thread-scroll").w_full().max_h(320.0).child(list).scroll(ScrollSpec { stick_bottom: true })),
        &t.card_shadow,
    ))
}

/// The left edge of the card beside the panel (an artifact or a helper): drag
/// to resize within 30 to 70 percent of the split, double-click for half, arrow
/// keys to nudge, as the sidebar's edge does. The share is kept between launches.
pub fn side_edge(what: &str) -> El {
    use crate::prefs::HELPER_DEFAULT;
    el().key(format!("{what}-edge"))
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(8.0)
        .role("separator")
        .label("Resize side panel")
        .help("Drag to resize; double-click for half and half")
        .focusable(true)
        .cursor(Cursor::ResizeColumn)
        .on_drag(|s: &mut App, d: &mut rune::Drag, tx: &mut rune::Tx| {
            tx.instant();
            match d.phase {
                rune::Phase::Down => {
                    d.data = s.prefs.helper();
                    s.resizing = Some(crate::ui::Resize::Helper);
                }
                // Dragging left widens the card.
                rune::Phase::Move if s.split_w > 0.0 => s.prefs.helper_width = (d.data - d.dx / s.zoom() / s.split_w * 100.0).clamp(30.0, 70.0),
                rune::Phase::Move => {}
                rune::Phase::Up => {
                    if d.cancelled() {
                        s.prefs.helper_width = d.data;
                    }
                    s.resizing = None;
                    s.prefs.save();
                }
            }
        })
        .on_double_press(|s: &mut App| {
            s.prefs.helper_width = HELPER_DEFAULT;
            s.prefs.save();
        })
        .on_key(|s: &mut App, ev: &rune::KeyEvent, _tx: &mut rune::Tx| {
            let step = match ev.key {
                rune::Key::Left => 2.0,
                rune::Key::Right => -2.0,
                _ => return false,
            };
            s.prefs.helper_width = (s.prefs.helper() + step).clamp(30.0, 70.0);
            s.prefs.save();
            true
        })
}

// ---- Motion (the web's `chip-in`) -------------------------------------------

/// Chips follow one another in, 50 milliseconds apart.
fn chip_in(el_: El, n: usize) -> El {
    el_.transition(Transition::offset(0.0, 3.0).combined(Transition::opacity()).combined(Transition::scale(0.97))).enter_delay(0.05 * n.min(4) as f32)
}

// ---- Messages ---------------------------------------------------------------

/// The provider and model that answered a reply.
fn model_of(m: &Message) -> Option<(String, String)> {
    let i = m.inference.as_ref().filter(|_| m.role != "user")?;
    Some((i.provider.clone(), i.model.clone().unwrap_or_default()))
}

fn brand_of(m: &Message) -> String {
    let (p, model) = model_of(m).unwrap_or_default();
    brands::model_brand(&model, &p)
}

/// A model's name as the model picker shows it ("Claude Sonnet 5.5"), from
/// the catalog when it still lists the model; otherwise its own id, or the
/// provider's name when the reply did not say which model.
pub(crate) fn model_name(s: &App, provider: &str, model: &str) -> String {
    let listed = s.catalog.ready().and_then(|list| {
        list.iter().find(|o| {
            o.value.split_once(':').map(|(_, m)| m) == Some(model) || (o.value == "hosted" && !o.vendor.is_empty() && o.vendor == provider)
        })
    });
    match listed {
        Some(o) => o.name.clone(),
        None if model.is_empty() => brands::brand(provider).0,
        None => model.to_string(),
    }
}

/// The note between two replies written by different models: which model took
/// over from which, and how much of the conversation it was given (the
/// server records it with the reply; older messages are summarized to fit).
pub(crate) fn handover(s: &App, messages: &[Message], i: usize) -> Option<String> {
    let now = model_of(&messages[i])?;
    let before = messages[..i].iter().rev().find_map(model_of)?;
    if before == now {
        return None;
    }
    let (from, to) = (model_name(s, &before.0, &before.1), model_name(s, &now.0, &now.1));
    let given = match &messages[i].context {
        Some(c) if c.compacted + c.omitted > 0 => {
            let full = format!("{} recent message{} in full", c.verbatim, if c.verbatim == 1 { "" } else { "s" });
            let summarized = (c.compacted > 0).then(|| format!("{} older summarized", c.compacted));
            let left = (c.omitted > 0).then(|| format!("{} left out to fit", c.omitted));
            let rest: Vec<String> = [summarized, left].into_iter().flatten().collect();
            format!("It was given the conversation: {full}, {}.", rest.join(", "))
        }
        _ => "It was given the whole conversation so far.".to_string(),
    };
    Some(format!("Switched from {from} to {to}. {given}"))
}

/// A thin rule with a note in the middle.
fn divider(t: &Theme, key: &str, logo: Option<&str>, note: &str) -> El {
    let line = || el().grow(1.0).h(1.0).fill(t.border);
    let mut mid = row().gap(6.0).center_y();
    if let Some(b) = logo {
        mid = mid.child(brands::mark(t, b, 12.0));
    }
    row().key(key).w_full().py(4.0).gap(8.0).center_y().role("note").child(line()).child(mid.child(label(note.to_string(), type_::XS11, t.muted_foreground))).child(line())
}

/// Each helper's latest status: a later message (its posted result) supersedes the card that started it.
fn task_statuses(messages: &[Message]) -> std::collections::HashMap<String, String> {
    messages.iter().flat_map(|m| m.tasks.iter()).map(|t| (t.id.clone(), t.status.clone())).collect()
}

/// An agent reply drawn as the chat draws it, outside the chat: Markdown with
/// its ```chart blocks as charts, ```ui blocks as generated views and
/// ```mermaid blocks as diagrams.
pub(crate) fn reply_body(s: &App, t: &Theme, k: &Kit, key: &str, text_: &str) -> El {
    let mut reply = col().key(key.to_string()).w_full().gap(6.0);
    for (j, part) in crate::visual::split(text_).into_iter().enumerate() {
        reply = reply.child(match part {
            crate::visual::Part::Text(md) => words_markdown(&md, Some(s), t, k)
                .selectable(true)
                .build(k)
                .w_full(),
            crate::visual::Part::Chart(raw) => crate::ui::visual::view(s, t, format!("{key}-visual-{j}"), &raw).my(4.0),
            crate::visual::Part::Ui(raw) => crate::ui::surface::view(s, t, format!("{key}-surface-{j}"), &raw).my(4.0),
        });
    }
    reply
}

/// Agent prose with Pierre syntax colouring (same stack as `@pierre/words` / highlights on web).
fn words_markdown(md: &str, s: Option<&App>, t: &Theme, k: &Kit) -> Markdown {
    // A link in a reply opens its page beside the chat (the panel's browser),
    // or its place in the app.
    let m = Markdown::new(md).style(prose(t, k)).highlighter(crate::ui::words::highlighter(k)).on_link_tx(|s: &mut App, url: &str, tx: &mut rune::Tx| s.open_source(url, tx));
    match s {
        Some(s) => with_diagram_tools(m, s, t),
        // While a reply streams in, a diagram only scrolls sideways when wide.
        None => m.diagram_frame(|card, _| col().w_full().child(card).scroll_x()),
    }
}

/// A diagram's own hash, by its source: how it is remembered as shown as code.
pub fn diagram_id(source: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut h);
    h.finish()
}

/// Each diagram with its tools along its top, shown under the pointer: its
/// code in place of the drawing (and back), a copy of the code, and the
/// diagram opened over the window to zoom and move about in.
fn with_diagram_tools(m: Markdown, s: &App, t: &Theme) -> Markdown {
    let code = s.diagram_code.clone();
    let (muted, fg, hover, card, border) = (t.muted_foreground, t.foreground, t.hover_tint, t.card, t.border);
    let copied = s.copied_diagram;
    m.diagram_frame(move |drawn, d| {
        let id = diagram_id(d.source);
        let source = d.source.to_string();
        let as_code = code.contains(&id);
        let tool = |key: String, icon: &'static rune::Icon, name: &str| {
            row()
                .key(key)
                .size(26.0, 26.0)
                .radius(6.0)
                .center()
                .role("button")
                .label(name.to_string())
                .help(name.to_string())
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover(hover)
                .child(ico(icon, 14.0, muted))
        };
        let src_copy = source.clone();
        let src_open = source.clone();
        let tools = row()
            .key(format!("diagram-tools-{id}"))
            .w_full()
            .gap(2.0)
            .center_y()
            .group_opacity(0.0, 1.0)
            .child(el().grow(1.0))
            .child(tool(format!("diagram-code-{id}"), if as_code { &icons::NETWORK } else { &icons::CODE_XML }, if as_code { "Show the diagram" } else { "Show the code" }).checked(as_code).on_press(move |s: &mut App| {
                if !s.diagram_code.remove(&id) {
                    s.diagram_code.insert(id);
                }
            }))
            .child(tool(format!("diagram-copy-{id}"), if copied == Some(id) { &icons::CHECK } else { &icons::COPY }, if copied == Some(id) { "Copied" } else { "Copy the diagram's code" }).on_press_tx(move |s: &mut App, tx| {
                tx.copy(src_copy.clone());
                s.copied_diagram = Some(id);
            }))
            .child(tool(format!("diagram-open-{id}"), &icons::MAXIMIZE_2, "Open larger").on_press(move |s: &mut App| {
                s.diagram_view = Some(crate::state::DiagramView { source: src_open.clone(), zoom: 1.0, pan: [0.0, 0.0], grab: [0.0, 0.0] });
            }));
        let body = if as_code {
            col()
                .key(format!("diagram-source-{id}"))
                .w_full()
                .padding(14.0)
                .radius(8.0)
                .fill(card)
                .border(1.0, border)
                .child(col().w_full().child(label(source.trim_end().to_string(), type_::XS.mono(), fg).selectable(true)).scroll_x())
        } else {
            // A diagram wider than a narrow pane scrolls sideways instead of spilling out of it.
            col().w_full().child(drawn).scroll_x()
        };
        col().key(format!("diagram-{}-{id}", d.index)).w_full().gap(4.0).hover_group().child(tools).child(body)
    })
}

/// The diagram opened over the window: zoom in and out with the buttons (or
/// ⌘+ and ⌘−), drag to move about, Escape or a click outside to close.
pub fn diagram_viewer(s: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(v) = &s.diagram_view else { return };
    let id = diagram_id(&v.source);
    let zoom_by = |f: f32| move |s: &mut App| {
        if let Some(v) = &mut s.diagram_view {
            v.zoom = (v.zoom * f).clamp(0.25, 6.0);
        }
    };
    let tool = |key: &str, icon: &'static rune::Icon, name: &str| {
        row()
            .key(key.to_string())
            .size(30.0, 30.0)
            .radius(7.0)
            .center()
            .role("button")
            .label(name.to_string())
            .help(name.to_string())
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover(t.hover_tint)
            .child(ico(icon, 15.0, t.foreground))
    };
    let source = v.source.clone();
    let bar = row()
        .key("diagram-viewer-bar")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(4.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(label("Diagram", type_::SM_MEDIUM, t.foreground).grow(1.0))
        .child(tool("diagram-zoom-out", &icons::MINUS, "Zoom out").on_press(zoom_by(1.0 / 1.25)))
        .child(
            label(format!("{}%", (v.zoom * 100.0).round() as i32), type_::XS.features("'tnum' 1"), t.muted_foreground)
                .key("diagram-zoom-reset")
                .w(48.0)
                .role("button")
                .label("Reset zoom")
                .help("Back to 100%")
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut App| {
                    if let Some(v) = &mut s.diagram_view {
                        v.zoom = 1.0;
                        v.pan = [0.0, 0.0];
                    }
                }),
        )
        .child(tool("diagram-zoom-in", &icons::PLUS, "Zoom in").on_press(zoom_by(1.25)))
        .child(el().w(8.0))
        .child(tool("diagram-viewer-copy", if s.copied_diagram == Some(id) { &icons::CHECK } else { &icons::COPY }, "Copy the diagram's code").on_press_tx(move |s: &mut App, tx| {
            tx.copy(source.clone());
            s.copied_diagram = Some(id);
        }))
        .child(tool("diagram-viewer-close", &icons::X, "Close").on_press(|s: &mut App| s.diagram_view = None));
    let drawing = Markdown::new(format!("```mermaid\n{}\n```", v.source.trim_end())).style(prose(t, k)).build(k);
    let stage = col()
        .key("diagram-viewer-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .clip_rounded(0.0)
        .cursor(Cursor::Grab)
        .on_drag(|s: &mut App, d: &mut rune::Drag, tx: &mut rune::Tx| {
            tx.instant();
            let Some(v) = &mut s.diagram_view else { return };
            match d.phase {
                rune::Phase::Down => v.grab = v.pan,
                rune::Phase::Move => v.pan = [v.grab[0] + d.dx, v.grab[1] + d.dy],
                rune::Phase::Up => {}
            }
        })
        .child(col().key("diagram-viewer-drawing").max_w(1100.0).padding(32.0).offset(v.pan[0], v.pan[1]).scale(v.zoom).child(drawing));
    let card = shadows(
        col()
            .key("diagram-viewer")
            .role("dialog")
            .label("Diagram")
            .w_full()
            .h_full()
            .radius(14.0)
            .fill(t.background)
            .border(1.0, t.border)
            .clip_rounded(14.0)
            .focusable(true)
            .on_key(|s: &mut App, ev: &rune::KeyEvent, _tx| {
                let Some(v) = &mut s.diagram_view else { return false };
                match ev.key {
                    rune::Key::Escape => s.diagram_view = None,
                    rune::Key::Command('=') | rune::Key::Command('+') => v.zoom = (v.zoom * 1.25).clamp(0.25, 6.0),
                    rune::Key::Command('-') => v.zoom = (v.zoom / 1.25).clamp(0.25, 6.0),
                    rune::Key::Command('0') => {
                        v.zoom = 1.0;
                        v.pan = [0.0, 0.0];
                    }
                    _ => return false,
                }
                true
            })
            .autofocus()
            .child(bar)
            .child(stage)
            .modal(true, |s: &mut App| s.diagram_view = None)
            .modal_click_outside(true),
        &t.float_shadow,
    );
    layer.push(
        col()
            .key("diagram-viewer-layer")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .padding(48.0)
            .center()
            .fill(rune::Color::BLACK.alpha(0.45))
            .child(card),
    );
}

/// A reply's prose, as Rune's chat sets it: 14 point Inter on a 22.4 line,
/// bold at 600 rather than 670, and headings only a step above the body.
fn prose(t: &Theme, k: &Kit) -> MarkdownStyle {
    let body = TextStyle::new(14.0, 400.0).lh(22.4);
    MarkdownStyle::from_kit(k)
        .text(t.foreground)
        .body_font(body)
        .strong_weight(600.0)
        .heading_font(1, TextStyle::new(16.0, 600.0).lh(24.0))
        .heading_font(2, TextStyle::new(15.0, 600.0).lh(24.0))
        .heading_font(3, TextStyle::new(14.0, 600.0).lh(22.4))
        .heading_font(4, TextStyle::new(14.0, 600.0).lh(22.4))
}

/// A question the agent left without stopping: the question, its answers to
/// pick, and the answer it assumes until one is picked. Picking one while the
/// agent works reaches it at its next step; afterwards it asks it to update
/// what it made. "Other" types an answer of the person's own.
/// The agent's plan as a checklist: done steps ticked, the one under way
/// marked, the rest waiting. `live` while the turn still works.
fn plan_card(t: &Theme, key: &str, plan: &chat::Plan, live: bool) -> El {
    let done = plan.done();
    let mut card = col()
        .key(key.to_string())
        .w_full()
        .gap(6.0)
        .padding(12.0)
        .radius(10.0)
        .border(1.0, t.border)
        .live_region(LiveRegion::Polite)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(ico(&icons::LIST_CHECKS, 14.0, t.muted_foreground))
                .child(label(if live { "Plan" } else { "Plan followed" }, type_::XS_MEDIUM, t.foreground))
                .child(label(format!("{done} of {} done", plan.steps.len()), type_::XS11, t.muted_foreground)),
        );
    for (j, st) in plan.steps.iter().enumerate() {
        let (icon, color, text_color) = match st.status.as_str() {
            "completed" => (&icons::CHECK, t.muted_foreground, t.muted_foreground),
            "in_progress" if live => (&icons::LOADER, t.foreground, t.foreground),
            _ => (&icons::CIRCLE_DASHED, t.muted_foreground, t.muted_foreground),
        };
        card = card.child(
            row()
                .key(format!("{key}-{j}"))
                .gap(8.0)
                .items_start()
                .child(el().pt(1.0).child(ico(icon, 14.0, color)))
                .child(label(st.step.clone(), type_::XS, text_color).wrap().grow(1.0).min_w(0.0)),
        );
    }
    if let Some(n) = plan.note.as_ref().filter(|n| !n.trim().is_empty()) {
        card = card.child(label(n.clone(), type_::XS11, t.muted_foreground).wrap());
    }
    card
}

fn blank_card(s: &App, t: &Theme, b: &chat::Blank) -> El {
    let answer = s.blank_answer(b);
    let mut choices = row().gap(6.0).flex_wrap().center_y();
    let mut options = b.options.clone();
    if !options.iter().any(|o| o.eq_ignore_ascii_case(&b.assumed)) {
        options.insert(0, b.assumed.clone());
    }
    for (j, o) in options.iter().enumerate() {
        let picked = answer.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(o));
        let (blank, choice) = (b.clone(), o.clone());
        let mut chip = row()
            .key(format!("blank-{}-{j}", b.id))
            .h(28.0)
            .px(12.0)
            .radius(14.0)
            .center_y()
            .role("button")
            .label(format!("Answer {}: {o}", b.question))
            .checked(picked)
            .focusable(answer.is_none())
            .border(1.0, if picked { t.primary } else { t.border })
            .motion(CONTROL)
            .child(label(o.clone(), type_::XS_MEDIUM, if picked { t.foreground } else { t.muted_foreground }));
        if answer.is_none() {
            chip = chip.cursor(Cursor::Pointer).hover(t.hover_tint).on_press_tx(move |s: &mut App, tx| s.answer_blank(&blank, &choice, tx));
        } else if picked {
            chip = chip.fill(t.accent);
        }
        choices = choices.child(chip);
    }
    if answer.is_none() {
        let blank = b.clone();
        choices = choices.child(
            label("Other…", type_::XS_MEDIUM, t.muted_foreground)
                .key(format!("blank-{}-other", b.id))
                .role("button")
                .px(8.0)
                .py(6.0)
                .radius(6.0)
                .cursor(Cursor::Pointer)
                .hover(t.hover_tint)
                .on_press_tx(move |s: &mut App, tx| s.answer_blank_freely(&blank, tx)),
        );
    }
    let status = match &answer {
        Some(a) => format!("You answered: {a}"),
        None => format!("Assuming {} until you answer", b.assumed),
    };
    shadows(
        col()
            .key(format!("blank-{}", b.id))
            .w_full()
            .max_w(560.0)
            .px(14.0)
            .py(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(t.card)
            .role("group")
            .label(format!("Question from the agent: {}", b.question))
            .transition(chip_in_t())
            .child(label(b.question.clone(), type_::SM_MEDIUM, t.foreground).wrap())
            .child(choices)
            .child(label(status, type_::XS11, t.muted_foreground)),
        &t.card_shadow,
    )
}

/// A message sent while the agent worked: the user's bubble, and under it
/// whether the run has read it yet (it reads between steps).
fn steer_note(s: &App, t: &Theme, n: &chat::Steer) -> El {
    let state = if n.read { "Read by the agent" } else if n.id.is_some() { "The agent reads it at its next step" } else { "Sending…" };
    col()
        .key(format!("steer-{}", n.local))
        .w_full()
        .items_end()
        .gap(4.0)
        .transition(chip_in_t())
        .child(user_bubble(s, t, &n.text))
        .child(
            row()
                .gap(4.0)
                .center_y()
                .live_region(LiveRegion::Polite)
                .child(ico(if n.read { &icons::CHECK } else { &icons::CORNER_DOWN_RIGHT }, 12.0, t.muted_foreground))
                .child(label(state, type_::XS11, t.muted_foreground)),
        )
}

/// The person's message bubble.
fn user_bubble(s: &App, t: &Theme, text: &str) -> El {
    col()
        .max_w(s.prefs.chat_width.max().min(900.0) * 0.85)
        .px(16.0)
        .py(10.0)
        .radius(16.0)
        .fill(t.accent)
        .child(label(text.to_string(), type_::SM.lh(22.0), t.foreground).wrap().selectable(true))
}

fn message(s: &App, t: &Theme, k: &Kit, i: usize, m: &Message, statuses: &std::collections::HashMap<String, String>) -> El {
    let user = m.role == "user";
    let mut c = col().key(format!("msg-{i}")).w_full().gap(4.0).hover_group();
    c = if user { c.items_end() } else { c.items_start() };
    if let Some(o) = &m.origin {
        c = c.child(row().gap(4.0).center_y().child(ico(&icons::CORNER_DOWN_RIGHT, 12.0, t.muted_foreground)).child(label(o.text(), type_::XS11, t.muted_foreground)));
    }
    if user {
        if !m.attachments.is_empty() {
            let mut files = row().gap(6.0).flex_wrap();
            for (j, a) in m.attachments.iter().enumerate() {
                files = files.child(attachment_chip(t, &format!("attachment-{i}-{j}"), &a.name, a.lines(), None));
            }
            c = c.child(files);
        }
        if !m.text.is_empty() {
            c = c.child(user_bubble(s, t, &m.text));
        }
        let mut acts = row().gap(2.0).center_y().child(copy_button(s, t, i, &m.text));
        // The person's own message can undo the chat from there.
        if m.origin.is_none() && s.chat_id.is_some() && !matches!(s.turn, Turn::Working { .. }) {
            acts = acts.child(
                row()
                    .key(format!("undo-{i}"))
                    .size(24.0, 24.0)
                    .radius(6.0)
                    .center()
                    .role("button")
                    .label("Undo from here")
                    .help("Undo from here")
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .hover(t.hover_tint)
                    .group_opacity(0.0, 1.0)
                    .child(ico(&icons::UNDO_2, 14.0, t.muted_foreground))
                    .on_press(move |s: &mut App| s.ask_undo(i)),
            );
        }
        c = c.child(acts);
        // What the person added while that turn worked, as sent.
        for note in &m.notes {
            c = c.child(user_bubble(s, t, note)).child(label("Sent while the agent worked", type_::XS11, t.muted_foreground));
        }
        return c;
    }
    let mut body = col().w_full().gap(6.0);
    body = body.child(run_trace(s, t, k, i, &m.work_log(), m.duration_ms));
    if let Some(plan) = m.plan.as_ref().filter(|p| !p.steps.is_empty()) {
        body = body.child(plan_card(t, &format!("plan-{i}"), plan, false));
    }
    let muted = m.run.as_ref().is_some_and(|r| r.status != "COMPLETED" && !r.status.is_empty());
    // Markdown (Pierre / rune-kit — native sibling of `@pierre/words` on web), with ```chart
    // blocks as charts. A fresh reply streams the full text with a 180ms fade; tap to settle.
    let animating = s.words_revealing(&m.text);
    let mut reply = col().key(format!("reply-{i}")).w_full().gap(6.0);
    for (j, part) in crate::visual::split(&m.text).into_iter().enumerate() {
        reply = reply.child(match part {
            crate::visual::Part::Text(md) => words_markdown(&md, Some(s), t, k)
                .selectable(!animating)
                .streaming(animating)
                .reveal(if animating { 0.18 } else { 0.0 })
                .build(k)
                .w_full()
                .opacity(if muted { 0.7 } else { 1.0 }),
            crate::visual::Part::Chart(raw) => crate::ui::visual::view(s, t, format!("visual-{i}-{j}"), &raw).my(4.0),
            crate::visual::Part::Ui(raw) => crate::ui::surface::view(s, t, format!("surface-{i}-{j}"), &raw).my(4.0),
        });
    }
    if animating {
        reply = reply.cursor(Cursor::Default).on_press(|s: &mut App| s.reveal = None);
    }
    body = body.child(reply);
    if let Some(r) = &m.run {
        if !r.gaps.is_empty() {
            body = body.child(label(format!("Not fully checked: {}", r.gaps.join("; ")), type_::XS11, t.partial).wrap());
        }
    }
    if !m.tasks.is_empty() && m.origin.as_ref().is_none_or(|o| o.kind != "result") {
        body = body.child(tasks(s, t, i, m, statuses));
    }
    if !m.artifacts.is_empty() {
        body = body.children(artifacts(t, i, &m.artifacts));
        // The questions it left while it worked stay on the reply, answerable.
        for b in &m.blanks {
            body = body.child(blank_card(s, t, b));
        }
    }
    if !m.decisions.is_empty() {
        body = body.children(decisions(s, t, i, &m.decisions));
    }
    // A turn paused for these decisions picks up from exactly here once they are all made.
    if let Some(w) = m.waiting.as_ref().filter(|w| !w.item_ids.is_empty()) {
        // Still open while it is in the inbox.
        let open = w.item_ids.iter().filter(|id| s.decisions.iter().any(|d| d.key.rsplit(':').next() == Some(id.as_str()))).count();
        let note = if open == 0 { "Decided. The agent continues from here.".to_string() }
            else if w.item_ids.len() == 1 { "Paused for your decision above. The agent continues from here once you decide.".to_string() }
            else { format!("Paused for your decisions above, {open} of {} still open. The agent continues from here once you decide them all.", w.item_ids.len()) };
        body = body.child(
            row()
                .key(format!("waiting-{i}"))
                .gap(6.0)
                .center_y()
                .child(ico(&icons::CORNER_DOWN_RIGHT, 12.0, t.muted_foreground))
                .child(label(note, type_::XS11, t.muted_foreground).wrap()),
        );
    }
    // What it read, under all it made and saved, just above who wrote it.
    if !m.citations.is_empty() {
        body = body.child(resources(s, t, i, m));
    }
    // Which model wrote it, shown under the pointer with the actions beside it.
    let mut foot = row().w_full().gap(10.0).center_y();
    if let Some((provider, model)) = model_of(m) {
        let name = model_name(s, &provider, &model);
        foot = foot.child(
            row()
                .key(format!("reply-model-{i}"))
                .gap(5.0)
                .center_y()
                .group_opacity(0.0, 1.0)
                .label(format!("Written by {name}"))
                .child(brands::mark(t, &brand_of(m), 12.0))
                .child(label(name, type_::XS11, t.muted_foreground)),
        );
    }
    c.child(body).child(foot.child(reply_actions(s, t, i, &m.text)))
}

/// Under a reply: copy, helpful, not helpful, and (on the latest) ask again.
/// They show under the pointer, as copy did.
fn reply_actions(s: &App, t: &Theme, i: usize, text_: &str) -> El {
    let rated = s.rated.get(&(s.chat_id.clone().unwrap_or_default(), i)).copied();
    let latest = s.transcript().iter().rposition(|m| m.role != "user") == Some(i) && !matches!(s.turn, Turn::Working { .. });
    let act = |key: String, icon: &'static rune::Icon, name: &str, on: bool| {
        row()
            .key(key)
            .size(24.0, 24.0)
            .radius(6.0)
            .center()
            .role("button")
            .label(name.to_string())
            .help(name.to_string())
            .checked(on)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover(t.hover_tint)
            .child(ico(icon, 14.0, if on { t.foreground } else { t.muted_foreground }))
    };
    let mut r = row()
        .gap(2.0)
        .center_y()
        .group_opacity(if rated.is_some() { 1.0 } else { 0.0 }, 1.0)
        .child(copy_button(s, t, i, text_))
        .child(act(format!("good-{i}"), &icons::THUMBS_UP, "Helpful", rated == Some(true)).on_press(move |s: &mut App| s.rate_reply(i, true)))
        .child(act(format!("bad-{i}"), &icons::THUMBS_DOWN, "Not helpful", rated == Some(false)).on_press(move |s: &mut App| s.rate_reply(i, false)));
    if latest {
        r = r.child(act(format!("retry-{i}"), &icons::REFRESH_CW, "Ask again", false).on_press_tx(|s: &mut App, tx| s.retry_reply(tx)));
    }
    // A saved reply can start a new chat that carries everything up to it.
    if s.chat_id.is_some() && !matches!(s.turn, Turn::Working { .. }) {
        r = r.child(act(format!("branch-{i}"), &icons::GIT_BRANCH, "Branch into a new chat", false).on_press(move |s: &mut App| s.branch_reply(i)));
    }
    r
}

fn copy_button(s: &App, t: &Theme, i: usize, text_: &str) -> El {
    let copied = s.copied == Some(i);
    let text_ = text_.to_string();
    row()
        .key(format!("copy-{i}"))
        .size(24.0, 24.0)
        .radius(6.0)
        .center()
        .role("button")
        .label(if copied { "Copied" } else { "Copy message" })
        .help(if copied { "Copied" } else { "Copy" })
        .focusable(true)
        .cursor(Cursor::Pointer)
        .hover(t.hover_tint)
        .group_opacity(if copied { 1.0 } else { 0.0 }, 1.0)
        .on_press_tx(move |s: &mut App, tx| {
            tx.copy(text_.clone());
            s.copied = Some(i);
        })
        .child(ico(if copied { &icons::CHECK } else { &icons::COPY }, 14.0, t.muted_foreground))
}

// ---- The work log -----------------------------------------------------------

/// The periwinkle the web's thinking glyph takes (`text-secondary`).
fn secondary(t: &Theme) -> rune::Color {
    if t.dark { hex("#8aa8fa") } else { hex("#7096f9") }
}

/// A finished reply's process: one "Thought for 12s" line (Rune's collapsible)
/// at the top of the reply; open, it shows every thought and tool call in the
/// order they ran. The reply itself follows under it.
fn run_trace(s: &App, t: &Theme, k: &Kit, i: usize, activity: &[Activity], duration: Option<i64>) -> El {
    let thought: i64 = activity.iter().map(|a| if let Activity::Thought { ms, .. } = a { *ms } else { 0 }).sum();
    let ms = duration.filter(|d| *d > 0).unwrap_or(thought);
    if activity.is_empty() && ms <= 0 {
        return el();
    }
    let at = (i, 0);
    let open = s.open_logs.contains(&at);
    let title = if ms > 0 { format!("Thought for {}", chat::elapsed(ms)) } else { "Thought".to_string() };
    let mut rail = col().key(format!("trace-{i}-rail")).w_full().pt(2.0).pb(6.0);
    for (j, a) in activity.iter().enumerate() {
        rail = rail.child(step(t, a, j == 0, j + 1 == activity.len()).key(format!("trace-{i}-step-{j}")));
    }
    if activity.is_empty() {
        rail = rail.child(label("No steps were recorded for this reply.", type_::XS, t.muted_foreground));
    }
    let _ = k;
    disclosure(t, &format!("trace-{i}"), &title, open, at, rail)
}

/// A quiet fold, as Claude Code draws a reply's thinking: a muted line with a
/// chevron that turns as it opens, and the steps fading in under it.
fn disclosure(t: &Theme, key: &str, title: &str, open: bool, at: (usize, usize), body: El) -> El {
    disclosure_with(t, key, title, label(title.to_string(), type_::SM, t.muted_foreground), open, at, body)
}

/// A disclosure whose visible title is its own element (a rolling count), with
/// `title` as its spoken label.
fn disclosure_with(t: &Theme, key: &str, title: &str, shown: El, open: bool, at: (usize, usize), body: El) -> El {
    let chevron = row()
        .key(format!("{key}-chevron"))
        .size(14.0, 14.0)
        .center()
        .rotate(if open { std::f32::consts::FRAC_PI_2 } else { 0.0 })
        .motion(CONTROL)
        .child(ico(&icons::CHEVRON_RIGHT, 12.0, t.muted_foreground));
    let head = row()
        .key(format!("{key}-head"))
        .role("button")
        .label(title.to_string())
        .expanded(open)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .self_start()
        .h(26.0)
        .px(6.0)
        .ml(-6.0)
        .gap(4.0)
        .center_y()
        .radius(6.0)
        .hover(t.hover_tint)
        .child(shown)
        .child(chevron)
        .on_press(move |s: &mut App| {
            if !s.open_logs.remove(&at) {
                s.open_logs.insert(at);
            }
        });
    let mut c = col().key(key.to_string()).w_full().role("group").label(title.to_string()).child(head);
    if open {
        c = c.child(col().key(format!("{key}-body")).w_full().pt(2.0).transition(Transition::offset(0.0, -4.0).combined(Transition::opacity())).child(body));
    }
    c
}

// ---- The turn still running (the web's `LiveTrace`) -----------------------------

/// Thinking and working: a ring of eight grey dots with a light running round
/// it, as Claude's desktop app draws it. Still when motion is reduced.
/// Status words with a slow light passing over them, left to right: each
/// letter brightens a beat after the one before it, so a soft band travels
/// across and starts again. Under Reduce Motion the words are plain.
fn shimmer(t: &Theme, text: &str, reduce: bool) -> El {
    let style = type_::SM_MEDIUM;
    if reduce {
        return label(text.to_string(), style, t.foreground.alpha(0.82));
    }
    // Letters with their trailing space, so spacing survives the split.
    let mut parts: Vec<String> = Vec::new();
    for ch in text.chars() {
        match parts.last_mut() {
            Some(last) if ch == ' ' => last.push(ch),
            _ => parts.push(ch.to_string()),
        }
    }
    const PERIOD: f64 = 2.4;
    let step = 0.9 / parts.len().max(1) as f64;
    let mut r = row().key(format!("shimmer-{text}")).center_y().role("text").label(text.to_string());
    for (i, p) in parts.into_iter().enumerate() {
        r = r.child(
            label(p, style, t.foreground)
                .key(format!("shimmer-{i}"))
                .a11y_hidden()
                .looping(rune::LoopSpec::opacity(PERIOD, i as f64 * step, 0.5, 1.0)),
        );
    }
    r
}

/// A small deterministic hash: the same moves for the same moment, on every redraw.
fn mix(n: u64) -> u64 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 29)
}

const GLYPH: f32 = 20.0;

/// Thinking: two soft glass rings of light drifting round each other, with a
/// faint lavender glow breathing behind them and a bright glint where they
/// overlap. The rings move on the poll's beat and spring between, so the
/// motion stays smooth without a redraw every frame.
/// The glyph a running chat shows, as its own status shows it: this chat's
/// thinking or working as it is now, timed from its start; a chat at work
/// elsewhere, the working glyph on the app's own clock.
pub(crate) fn live_glyph(s: &App, t: &Theme) -> El {
    let reduce = s.prefs.reduce_motion;
    match &s.turn {
        Turn::Working { progress, started, .. } => {
            let ms = started.elapsed().as_millis() as i64;
            if progress.phase == chat::Phase::Thinking { thinking_glyph(t, ms, reduce) } else { working_glyph(t, ms, reduce) }
        }
        _ => {
            static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            working_glyph(t, START.get_or_init(std::time::Instant::now).elapsed().as_millis() as i64, reduce)
        }
    }
}

fn thinking_glyph(t: &Theme, ms: i64, reduce: bool) -> El {
    const RING: f32 = 11.0;
    let secs = if reduce { 0.0 } else { ms as f32 / 1000.0 };
    let c = GLYPH / 2.0;
    // Light rings on dark; on a light page the same shapes in ink.
    let (light, glow) = if t.dark { (rune::Color::WHITE, crate::theme::hex("#b9a8ff")) } else { (t.foreground, crate::theme::hex("#7d6bd6")) };
    // Each ring circles the centre on its own slow orbit, half a turn apart.
    let orbit = |phase: f32, speed: f32, r: f32| {
        let a = secs * speed + phase;
        (c + r * a.cos() - RING / 2.0, c + r * (a * 0.9).sin() - RING / 2.0)
    };
    let ring = |key: &str, (x, y): (f32, f32), alpha: f32| {
        el().key(key.to_string())
            .pin(Some(x), Some(y), None, None)
            .size(RING, RING)
            .radius(RING / 2.0)
            .fill(light.alpha(alpha * 0.16))
            .border(1.0, light.alpha(alpha * 0.7))
            .motion(rune::Spring::new(0.4, 0.0))
    };
    let a = orbit(0.0, 1.7, 2.6);
    let b = orbit(std::f32::consts::PI, 1.7, 2.6);
    let glint = ((a.0 + b.0) / 2.0 + RING / 2.0 - 1.5, (a.1 + b.1) / 2.0 + RING / 2.0 - 1.5);
    let halo = el().key("think-halo").pin(Some(0.0), Some(0.0), None, None).size(GLYPH, GLYPH).radius(GLYPH / 2.0).fill(glow.alpha(if t.dark { 0.16 } else { 0.12 }));
    let halo = if reduce { halo } else { halo.looping(rune::LoopSpec::opacity(2.6, 0.0, 0.35, 1.0)) };
    let spark = el().key("think-glint").pin(Some(glint.0), Some(glint.1), None, None).size(3.0, 3.0).radius(1.5).fill(light.alpha(0.95)).motion(rune::Spring::new(0.4, 0.0));
    let spark = if reduce { spark } else { spark.looping(rune::LoopSpec::opacity(1.4, 0.3, 0.4, 1.0)) };
    let orb = el().key("think-orb").size(GLYPH, GLYPH)
        .child(halo)
        .child(ring("think-ring-a", a, 1.0))
        .child(ring("think-ring-b", b, 0.75))
        .child(spark);
    row().size(GLYPH, GLYPH).center().a11y_hidden().child(orb)
}

/// Working: a neuron firing. Six spokes of different lengths reach out from a
/// centre to violet and blue nodes; each spoke stretches and eases back on its
/// own rhythm, the nodes pulse in turn, and the whole cell slowly turns.
fn working_glyph(t: &Theme, ms: i64, reduce: bool) -> El {
    const SPOKES: usize = 6;
    let c = GLYPH / 2.0;
    let secs = if reduce { 0.0 } else { ms as f32 / 1000.0 };
    let tones: [&str; 4] = if t.dark { ["#a594f9", "#7c8cf8", "#8f7ff0", "#6f9bff"] } else { ["#4a2fb0", "#3b4fd8", "#2f1e7a", "#3d6ef0"] };
    let wire = t.foreground.alpha(if t.dark { 0.42 } else { 0.55 });
    let mut cell = el().key("work-cell").size(GLYPH, GLYPH).rotate(secs * 0.55).rotate_motion(rune::Spring::new(0.3, 0.0));
    for i in 0..SPOKES {
        let r = mix(i as u64 + 17);
        // A fixed spread of angles, each nudged, as in a drawn neuron.
        let angle = i as f32 / SPOKES as f32 * std::f32::consts::TAU + ((r % 100) as f32 / 100.0 - 0.5) * 0.5;
        let base = 5.6 + ((r >> 8) % 100) as f32 / 100.0 * 2.6;
        let speed = 1.6 + ((r >> 16) % 100) as f32 / 100.0 * 1.8;
        let len = base * (1.0 + 0.22 * (secs * speed + i as f32).sin());
        let node = if i % 2 == 0 { 2.8 } else { 2.3 };
        let tone = crate::theme::hex(tones[i % tones.len()]);
        // The spoke lies along +x inside a square turned to its angle.
        let arm = el()
            .key(format!("work-arm-{i}"))
            .pin(Some(0.0), Some(0.0), None, None)
            .size(GLYPH, GLYPH)
            .rotate(angle)
            .child(el().key(format!("work-wire-{i}")).pin(Some(c), Some(c - 0.4), None, None).size(len, 0.8).fill(wire).motion(rune::Spring::new(0.24, 0.0)))
            .child({
                let dot = el()
                    .key(format!("work-node-{i}"))
                    .pin(Some(c + len - node / 2.0), Some(c - node / 2.0), None, None)
                    .size(node, node)
                    .radius(node / 2.0)
                    .fill(tone)
                    .motion(rune::Spring::new(0.24, 0.0));
                if reduce { dot } else { dot.looping(rune::LoopSpec::opacity(1.3, i as f64 * 0.12, 0.45, 1.0)) }
            });
        cell = cell.child(arm);
    }
    cell = cell.child(el().key("work-hub").pin(Some(c - 1.3), Some(c - 1.3), None, None).size(2.6, 2.6).radius(1.3).fill(t.foreground.alpha(0.8)));
    row().size(GLYPH, GLYPH).center().a11y_hidden().child(cell)
}

/// A finished thought's mark, as Claude Code sets one: a quiet "∴".
fn thought_mark(t: &Theme) -> El {
    row().size(16.0, 16.0).center().a11y_hidden().child(rune::text("∴").font(type_::SM).color(t.muted_foreground))
}

/// One line on the rail: a node and its text. Tool steps sit in a small round
/// node; reasoning is a lighter aside with its glyph. The rail runs between
/// nodes in short pieces that stop 4 points short of each icon, so no line
/// touches one.
fn log_row(t: &Theme, node: El, body: El, boxed: bool, wrap: bool, first: bool, last: bool) -> El {
    let mut n = row().size(24.0, 24.0).center().child(node);
    if boxed {
        n = shadows(n.radius(12.0).fill(t.background), &t.control_shadow);
    }
    // The icon spans 8 to 20 points down the row (a 12-point glyph centred in
    // a 24-point node under 2 points of padding).
    let wire = |key: &str, top: f32, bottom: Option<f32>, h: Option<f32>| {
        let w = el().key(key.to_string()).pin(Some(11.5), Some(top), None, bottom).w(1.0).fill(t.border);
        match h { Some(h) => w.h(h), None => w }
    };
    let mut r = row().w_full().min_h(28.0).py(2.0).gap(8.0);
    if !first {
        r = r.child(wire("rail-in", 0.0, None, Some(4.0)));
    }
    if !last {
        r = r.child(wire("rail-out", 24.0, Some(0.0), None));
    }
    let r = r.child(n).child(col().grow(1.0).min_w(0.0).child(body));
    if wrap { r.items_start() } else { r.center_y() }
}

/// A step's icon colour, from the same calm palette as the resources: web
/// pages blue, site and analytics checks teal, goals amber, research and
/// helpers violet, drafts and changes rose, facts and checks green.
fn step_tone(t: &Theme, icon: &'static rune::Icon) -> rune::Color {
    let is = |other: &'static rune::Icon| std::ptr::eq(icon, other);
    let tone = |i: usize| t.chart.tone(i);
    if is(&icons::GLOBE) || is(&icons::SEARCH) || is(&icons::FILE_TEXT) {
        tone(0)
    } else if is(&icons::GAUGE) || is(&icons::NETWORK) || is(&icons::CHART_LINE) || is(&icons::CHART_COLUMN) {
        tone(1)
    } else if is(&icons::TARGET) || is(&icons::BRIEFCASE) || is(&icons::CALENDAR_CLOCK) {
        tone(2)
    } else if is(&icons::TELESCOPE) || is(&icons::RADAR) || is(&icons::USERS) || is(&icons::SPARKLES) || is(&icons::MESSAGE_CIRCLE_QUESTION) {
        tone(3)
    } else if is(&icons::GIT_COMPARE) || is(&icons::PEN_LINE) {
        tone(4)
    } else if is(&icons::LIST_CHECKS) || is(&icons::BOOK_CHECK) || is(&icons::FILE_CHECK) {
        tone(5)
    } else {
        t.muted_foreground.alpha(0.88)
    }
}

fn step(t: &Theme, a: &Activity, first: bool, last: bool) -> El {
    match a {
        Activity::Thought { text: x, .. } => log_row(t, thought_mark(t), label(x.clone(), type_::SM.italic(), t.muted_foreground.alpha(0.8)).wrap().max_lines(4).pt(2.0), false, true, first, last),
        Activity::Tool { tool, text: x, failed } => {
            let icon = if *failed {
                ico(&icons::X, 12.0, t.wrong)
            } else {
                let glyph = chat::step_icon(tool, x);
                ico(glyph, 12.0, step_tone(t, glyph))
            };
            log_row(t, icon, label(x.clone(), type_::SM, if *failed { t.wrong.alpha(0.8) } else { t.foreground.alpha(0.8) }).truncate(), false, false, first, last)
        }
    }
}

/// The turn under way, as the last thing in the conversation: it fades and
/// slides up into place when the turn starts, and away when the reply lands.
fn live_status(s: &App, t: &Theme, k: &Kit) -> Option<El> {
    let Turn::Working { progress, started, stopping, .. } = &s.turn else {
        return None;
    };
    let ms = started.elapsed().as_millis() as i64;
    Some(
        col()
            .key("agent-working-status")
            .w_full()
            .min_w(0.0)
            .pt(4.0)
            .transition(Transition::offset(0.0, 8.0).combined(Transition::opacity()))
            .child(live_trace(s, t, k, progress, ms, *stopping).w_full().min_w(0.0)),
    )
}

/// With the transcript in its web view, the status sits under it, above the composer.
fn words_working_status(s: &App, t: &Theme, k: &Kit, column: f32) -> Option<El> {
    let width = s.prefs.chat_width.max().min(column);
    live_status(s, t, k).map(|status| col().key("words-working-status").w_full().px(24.0).pb(6.0).items_center().child(status.max_w(width)))
}

/// A turn still running: the loader turning beside "Thinking" (or "Working"
/// once a tool runs) and a rolling timer; under it the step under way, which
/// slides in each time it changes; and the steps already done, folded into one
/// of Rune's collapsibles.
fn live_trace(s: &App, t: &Theme, k: &Kit, p: &Progress, ms: i64, stopping: bool) -> El {
    let reduce = s.prefs.reduce_motion;
    // What it is doing now: thinking between tools reads as thinking, a tool
    // under way as working, so the headline never says one and the line under
    // it the other.
    let working = p.phase != chat::Phase::Thinking;
    let head = if stopping { "Stopping" } else if working { "Working" } else { "Thinking" };
    let tool = match (p.phase, &p.current_tool) {
        (chat::Phase::Working, Some(tool)) => Some(tool.clone()),
        _ => None,
    };
    // While tools run, the headline says what they are doing ("Browsing
    // tonychen.xyz"), turning to each one running side by side; between tools
    // it says "Working through it".
    let doing = if stopping { None } else { p.doing(ms) };
    let mut c = col().key("working").w_full().gap(4.0).role("status").live_region(LiveRegion::Polite).label(format!("{head}, {}. {}", chat::elapsed(ms), p.live()));
    if !p.trace.is_empty() {
        let at = (usize::MAX, 0);
        let n = p.trace.len();
        let mut rail = col().key("live-steps").w_full().pt(2.0).pb(4.0);
        for (i, a) in p.trace.iter().enumerate() {
            rail = rail.child(step(t, a, i == 0, i + 1 == n).key(format!("live-step-{i}")));
        }
        // The count rolls as each step lands, like the timer.
        let title = format!("{n} {} so far", if n == 1 { "step" } else { "steps" });
        let shown = row()
            .key("live-steps-shown")
            .gap(4.0)
            .center_y()
            .child(rune_kit::RollingText::new("live-steps-count", n.to_string()).font(type_::SM.features("'tnum' 1")).color(t.muted_foreground).build(k))
            .child(label(if n == 1 { "step so far" } else { "steps so far" }, type_::SM, t.muted_foreground));
        c = c.child(disclosure_with(t, "live-trace", &title, shown, s.open_logs.contains(&at), at, rail));
    }
    let headline = row()
        .key("live-head")
        .h(24.0)
        .gap(6.0)
        .center_y()
        .child(if head == "Thinking" { thinking_glyph(t, ms, reduce) } else { working_glyph(t, ms, reduce) })
        // Plain words at the chat's own size; the time taken stays in the
        // status's spoken label.
        .child(match &doing {
            // Each new step rolls up into place as the last leaves.
            Some((_, text)) => row()
                .key(format!("live-doing:{text}"))
                .min_w(0.0)
                .transition(Transition::offset(0.0, 8.0).combined(Transition::opacity()))
                .child(shimmer(t, text, reduce)),
            None => shimmer(t, match head { "Thinking" => "Thinking it through", "Working" => "Working through it", other => other }, reduce),
        })
        // The time taken, its digits rolling in ten-second steps, from ten
        // seconds on: a count every second was busy beside the words.
        .children((ms >= 10_000).then(|| rune_kit::RollingText::new("live-elapsed", chat::elapsed(ms / 10_000 * 10_000)).font(type_::SM.features("'tnum' 1")).color(t.muted_foreground).build(k)));
    // Which model is working on it, as sent.
    let headline = match &p.model {
        Some((brand, name)) => row()
            .key("live-head-row")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(headline.grow(1.0).min_w(0.0))
            .child(row().key("live-model").gap(6.0).center_y().help(format!("Sent to {name}")).child(brands::mark(t, brand, 14.0)).child(label(name.clone(), type_::XS11, t.muted_foreground).truncate())),
        None => headline,
    };
    // The step under way: each new one slides up into place as the last leaves.
    let now_text = p.live();
    let show_now = !stopping
        && doing.is_none()
        && match head {
            "Thinking" => now_text != "Thinking",
            "Working" => tool.is_some() || (now_text != "Working" && !now_text.is_empty()),
            _ => !now_text.is_empty(),
        };
    let mut now = row()
        .key(format!("live-now:{}", now_text))
        .w_full()
        .min_h(22.0)
        .pl(26.0)
        .gap(8.0)
        .center_y()
        .transition(Transition::offset(0.0, 6.0).combined(Transition::opacity()));
    if let Some(tool) = &tool {
        now = now.child(ico(chat::step_icon(tool, &now_text), 12.0, t.muted_foreground.alpha(0.88)));
    }
    now = now.child(label(now_text, if tool.is_some() { type_::SM_13 } else { type_::SM_13.italic() }, t.muted_foreground).truncate().grow(1.0).min_w(0.0));
    if show_now {
        c.child(headline).child(now)
    } else {
        c.child(headline)
    }
}

/// The answer while it is being written, drawn as it will be once it is stored.
fn live_reply(t: &Theme, k: &Kit, text: &str) -> El {
    let live = chat::live_answer(text);
    col().key("live-reply").w_full().pt(4.0).child(
        words_markdown(&live, None, t, k)
            .streaming(true)
            .reveal(0.18)
            .build(k)
            .w_full(),
    )
}

/// At the top of a helper session: what it is for and where it came from.
fn helper_banner(t: &Theme, info: &chat::SessionInfo, parent: String) -> El {
    let name = format!("{} helper{}", chat::role_label(info.role.as_deref().unwrap_or("general")), info.title.as_ref().map(|x| format!(", {x}")).unwrap_or_default());
    shadows(
        row()
            .key("helper-banner")
            .w_full()
            .px(14.0)
            .py(10.0)
            .gap(8.0)
            .center_y()
            .radius(10.0)
            .fill(t.card)
            .child(ico(&icons::USERS, 14.0, t.muted_foreground))
            .child(label(name, type_::XS, t.muted_foreground).truncate().grow(1.0).min_w(0.0))
            .child(
                label("Open the session that started it", type_::XS_MEDIUM, t.foreground)
                    .key("open-parent")
                    .role("link")
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut App| s.open_session(&parent)),
            ),
        &t.card_shadow,
    )
}

// ---- What a reply points to -------------------------------------------------

/// A source's icon and colour by what it is, so a list of them reads at a
/// glance: web pages blue, approved facts green, goals and opportunities
/// amber, issues rose, analytics teal, questions and drafts violet. Colours
/// are the analytics palette's calm tones; unknown kinds stay grey.
pub(crate) fn source_mark(t: &Theme, kind: &str, web: bool) -> (&'static rune::Icon, Option<rune::Color>) {
    let tone = |i: usize| Some(t.chart.tone(i));
    match kind {
        "web" => (&icons::GLOBE, tone(0)),
        "fact" | "representation" => (&icons::BOOK_CHECK, tone(5)),
        "growth_goal" | "growth_opportunity" | "discovery_scope" => (&icons::TARGET, tone(2)),
        "issue" => (&icons::CIRCLE_ALERT, tone(4)),
        "acquisition" | "search_console" | "ad_account" | "revenue" => (&icons::CHART_LINE, tone(1)),
        "question" => (&icons::MESSAGE_CIRCLE_QUESTION, tone(3)),
        "proposal" => (&icons::FILE_CHECK, tone(3)),
        "local_profile" => (&icons::BUILDING, tone(1)),
        "artifact" | "record" | "observation" => (&icons::FILE_TEXT, tone(0)),
        _ if web => (&icons::GLOBE, tone(0)),
        _ => (&icons::FILE_TEXT, None),
    }
}

/// A web source's site icon in a round frame, once it has loaded.
pub(crate) fn site_face(s: &App, url: Option<&str>, size: f32) -> Option<El> {
    let px = s.logo(&crate::logos::site_key(&crate::logos::host(url?)?))?;
    Some(el().size(size, size).radius(size / 2.0).clip_rounded(size / 2.0).fill(rune::Color::WHITE).pixels_fit(px, rune::SurfaceFit::Fill).a11y_hidden())
}

fn resources(s: &App, t: &Theme, i: usize, m: &Message) -> El {
    let open = s.open_sources.contains(&i);
    // Folded: the icons of the first few sites it read, overlapping, then how many sources.
    let mut peek = row().key(format!("resources-peek-{i}")).center_y();
    let mut hosts: Vec<String> = Vec::new();
    let mut others = 0;
    for c in &m.citations {
        match c.url().and_then(crate::logos::host) {
            Some(h) if !hosts.contains(&h) => hosts.push(h),
            Some(_) => {}
            None => others += 1,
        }
    }
    for (j, h) in hosts.iter().take(4).enumerate() {
        let face = match s.logo(&crate::logos::site_key(h)) {
            Some(px) => el().size(16.0, 16.0).radius(8.0).clip_rounded(8.0).fill(rune::Color::WHITE).pixels_fit(px, rune::SurfaceFit::Fill),
            None => row().size(16.0, 16.0).radius(8.0).center().fill(t.accent).child(ico(&icons::GLOBE, 10.0, t.muted_foreground)),
        };
        // Each overlaps the one before, ringed in the page's colour so they read apart.
        peek = peek.child(row().key(format!("resources-peek-{i}-{j}")).size(19.0, 19.0).radius(9.5).center().fill(t.background).ml(if j == 0 { 0.0 } else { -6.0 }).child(face).a11y_hidden());
    }
    if hosts.is_empty() && others > 0 {
        peek = peek.child(ico(&icons::FILE_TEXT, 13.0, t.muted_foreground));
    }
    let n = m.citations.len();
    let toggle = row()
        .gap(8.0)
        .center_y()
        .child(label("Resources", type_::XS_MEDIUM, t.muted_foreground).group_color(t.foreground))
        .children((!open).then_some(peek))
        .child(label(format!("{n} {}", if n == 1 { "source" } else { "sources" }), type_::XS.features("'tnum' 1"), t.muted_foreground))
        .label(format!("Resources, {n} {}", if n == 1 { "source" } else { "sources" }))
        .hover_group()
        .key(format!("resources-{i}"))
        .role("button")
        .expanded(open)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut App| {
            if !s.open_sources.remove(&i) {
                s.open_sources.insert(i);
            }
        });
    let mut c = col().w_full().pt(2.0).gap(8.0).child(toggle);
    if open {
        let mut chips = row().gap(8.0).flex_wrap();
        // A helper's reply (keyed from 100,000 in its own pane) lists them all:
        // the resources tab reads the main chat.
        let helper = i >= 100_000;
        let shown_n = if helper { usize::MAX } else { 7 };
        for (j, cit) in m.citations.iter().take(shown_n).enumerate() {
            let url = cit.url().map(str::to_string);
            let name = if cit.text.is_empty() { url.clone().unwrap_or_else(|| "Open source".into()) } else { cit.text.clone() };
            // The chat box's shape at a smaller size: a pill on the card
            // colour with a hairline border, its icon in a round frame.
            let (glyph, tone) = source_mark(t, &cit.kind, url.is_some());
            // A web page shows its site's icon once it has loaded, as the folded peek does.
            let icon = site_face(s, url.as_deref(), 20.0).unwrap_or_else(|| {
                row()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .center()
                    .fill(tone.map_or(t.accent, |c| c.alpha(if t.dark { 0.2 } else { 0.13 })))
                    .child(ico(glyph, 11.0, tone.unwrap_or(t.muted_foreground)))
            });
            let mut chip = row()
                .key(format!("source-{i}-{j}"))
                .h(28.0)
                .gap(6.0)
                .center_y()
                .pl(4.0)
                .pr(12.0)
                .radius(14.0)
                .border(1.0, t.border)
                .fill(t.card)
                .hover(t.accent.alpha(0.5))
                .hover_group()
                .motion(CONTROL)
                .max_w(288.0)
                .child(icon)
                .child(label(name, type_::XS, t.muted_foreground).group_color(t.foreground).truncate());
            if let Some(u) = url {
                chip = chip.role("link").help(u.clone()).cursor(Cursor::Pointer).on_press_tx(move |s: &mut App, tx| {
                    s.open_source(&u, tx);
                });
            }
            chips = chips.child(chip_in(chip, j));
        }
        // Past seven, the rest are one press away, as a list beside the chat.
        if m.citations.len() > shown_n {
            let all = row()
                .key(format!("sources-all-{i}"))
                .h(28.0)
                .px(12.0)
                .gap(6.0)
                .center_y()
                .radius(14.0)
                .border(1.0, t.border)
                .fill(t.card)
                .hover(t.accent.alpha(0.5))
                .role("button")
                .label("View all resources")
                .focusable(true)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut App| s.open_sources(i))
                .child(label(format!("View all {}", m.citations.len()), type_::XS_MEDIUM, t.foreground))
                .child(ico(&icons::PANEL_RIGHT, 12.0, t.muted_foreground));
            chips = chips.child(chip_in(all, shown_n));
        }
        c = c.child(chips);
    }
    c
}

fn tasks(s: &App, t: &Theme, i: usize, m: &Message, statuses: &std::collections::HashMap<String, String>) -> El {
    // A helper: what it is doing, which kind of helper, and where it stands.
    let mut c = col().w_full().pt(4.0).gap(6.0);
    for task in &m.tasks {
        let status = statuses.get(&task.id).unwrap_or(&task.status).as_str();
        let state = match status {
            "RUNNING" => {
                let spin = ico(&icons::LOADER, 14.0, t.working);
                if s.prefs.reduce_motion { spin } else { spin.looping(rune::LoopSpec::rotation(1.0)) }
            }
            "COMPLETED" => ico(&icons::CHECK, 14.0, t.muted_foreground),
            _ => ico(&icons::CIRCLE_ALERT, 14.0, t.wrong),
        };
        let detail = format!("{} helper, {}", chat::role_label(if task.role.is_empty() { "general" } else { &task.role }), chat::task_status(status).to_lowercase());
        let mut card = item_card(t, format!("task-{i}-{}", task.id), &icons::USERS, &task.title, &detail, state);
        if !task.session_id.is_empty() {
            let id = task.session_id.clone();
            card = card
                .role("link")
                .label(format!("Open the helper session: {}", task.title))
                .help(task.model.clone().unwrap_or_else(|| "Open the helper session".into()))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut App| s.open_helper(&id));
        }
        let n = c_count(&m.tasks, &task.id);
        c = c.child(chip_in(card, n));
    }
    c
}

/// What a reply made or started (a landing page, a helper at work): a small
/// card with its kind in a rounded tile, the title over one quiet line that
/// says what it is, and where it stands on the right.
fn item_card(t: &Theme, key: String, icon: &'static rune::Icon, title: &str, detail: &str, trailing: El) -> El {
    row()
        .key(key)
        .w_full()
        .max_w(440.0)
        .pl(8.0)
        .pr(14.0)
        .py(8.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .border(1.0, t.border)
        .fill(t.card)
        .hover(t.accent.alpha(0.5))
        .hover_group()
        .motion(CONTROL)
        .child(row().size(36.0, 36.0).radius(9.0).center().fill(t.accent).child(ico(icon, 16.0, t.muted_foreground).group_color(t.foreground)))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(label(title.to_string(), type_::SM_MEDIUM, t.foreground).truncate().min_w(0.0))
                .child(label(detail.to_string(), type_::XS, t.muted_foreground).truncate().min_w(0.0)),
        )
        .child(trailing)
}

fn c_count(tasks: &[chat::TaskRef], id: &str) -> usize {
    tasks.iter().position(|x| x.id == id).unwrap_or(0)
}

/// The proposals a reply saved that still wait for a decision, each opening in the inbox.
/// What a reply wrote, opened beside its conversation.
fn artifacts(t: &Theme, i: usize, refs: &[chat::ArtifactRef]) -> Vec<El> {
    // Just the title; a press opens it as a tab of the right panel.
    refs.iter()
        .map(|r| {
            let id = r.id.clone();
            let page = crate::artifacts::is_page(&r.kind);
            let detail = format!("{}, version {}", r.kind_label(), r.version.max(1));
            let icon = if page { &icons::GLOBE } else { &icons::FILE_TEXT };
            row()
                .w_full()
                .transition(chip_in_t())
                .child(
                    item_card(t, format!("artifact-{i}-{}", r.id), icon, &r.title, &detail, ico(&icons::CHEVRON_RIGHT, 14.0, t.muted_foreground).group_color(t.foreground))
                        .role("link")
                        .label(format!("Open {}", r.title))
                        .help(r.caption())
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut App| if page { s.open_page_artifact(&id) } else { s.open_artifact(&id) }),
                )
        })
        .collect()
}

fn decisions(s: &App, t: &Theme, i: usize, refs: &[chat::DecisionRef]) -> Vec<El> {
    use crate::ui::widgets::{Variant, button};
    let mut out = Vec::new();
    for r in refs {
        let key = r.key();
        let Some(d) = s.decisions.iter().find(|d| d.key == key) else { continue };
        if let crate::decisions::Act::Connect { channel, .. } = &d.act {
            out.push(connect_card(s, t, i, d, channel));
            continue;
        }
        let busy = s.deciding.as_deref() == Some(key.as_str());
        let here = s.decision.as_deref() == Some(key.as_str());
        // Kind, title, then what it is about: three steps of the type scale,
        // one weight for the title only, the footer set apart by a hairline.
        let summary = if d.summary.is_empty() { None } else { Some(label(d.summary.clone(), type_::SM_13, t.muted_foreground).wrap().max_lines(3).pt(4.0)) };
        let eyebrow = row()
            .gap(8.0)
            .center_y()
            .pb(8.0)
            .child(el().size(6.0, 6.0).radius(3.0).fill(t.review))
            .child(label(d.label.clone(), type_::XS, t.muted_foreground));
        let mut c = col()
            .key(format!("decision-{i}-{key}"))
            .w_full()
            .padding(16.0)
            .radius(12.0)
            .border(1.0, t.border)
            .fill(t.card)
            .role("group")
            .label("Waiting for your decision")
            .transition(chip_in_t())
            .child(eyebrow)
            .child(label(d.title.clone(), type_::SM_MEDIUM, t.foreground).wrap())
            .children(summary);
        if let Some((k, e)) = &s.decision_error {
            if k == &key {
                c = c.child(label(e.clone(), type_::SM_13, t.wrong).wrap().live_region(LiveRegion::Polite));
            }
        }
        // Decided where it was proposed, as the web's cards do. A re-check needs its
        // measurement model chosen, which the inbox offers.
        let actions = if d.act == crate::decisions::Act::Check {
            let open = key.clone();
            row().pt(6.0).gap(8.0).child(button(t, &format!("review-{i}-{key}"), "Choose a model and decide", Variant::Primary).on_press(move |s: &mut App| {
                s.show_view(View::Workspace);
                s.show_page(Page::Inbox);
                s.select_decision(&open);
            }))
        } else if here && s.declining {
            let input = text_input(&s.decline_reason, type_::SM)
                .key("decline-reason")
                .placeholder("Why not? Optional, saved for the agent", t.muted_foreground)
                .label("Reason for declining")
                .w_full()
                .color(t.foreground)
                .on_edit(|s: &mut App| &mut s.decline_reason)
                .on_submit(|s: &mut App, _| s.confirm_decline());
            let confirm = button(t, &format!("decline-confirm-{i}"), if busy { "Declining…" } else { d.decline.as_str() }, Variant::Primary);
            col()
                .w_full()
                .pt(6.0)
                .gap(8.0)
                .child(shadows(row().w_full().h(36.0).px(12.0).radius(8.0).center_y().fill(t.control).child(input), &t.control_shadow))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(el().grow(1.0))
                        .child(button(t, &format!("decline-cancel-{i}"), "Cancel", Variant::Outline).on_press(|s: &mut App| s.cancel_decline()))
                        .child(if busy { confirm.opacity(0.5) } else { confirm.on_press(|s: &mut App| s.confirm_decline()) }),
                )
        } else {
            let blocked = d.blocked(None);
            let (k1, k2) = (key.clone(), key.clone());
            let decline = button(t, &format!("decline-{i}-{key}"), d.decline.as_str(), Variant::Outline);
            let approve = button(t, &format!("approve-{i}-{key}"), if busy { "Working…" } else { d.approve.as_str() }, Variant::Primary);
            let mut bar = row().w_full().mt(14.0).pt(12.0).border_sides([1.0, 0.0, 0.0, 0.0], t.border).gap(12.0).center_y().flex_wrap();
            bar = bar.child(match blocked.map(str::to_string).or_else(|| d.note.clone()) {
                Some(n) => label(n, type_::XS, t.muted_foreground.alpha(0.8)).wrap().grow(1.0).min_w(200.0),
                None => el().grow(1.0),
            });
            bar.child(if busy { decline.opacity(0.5) } else { decline.on_press_tx(move |s: &mut App, tx| s.decline_in_chat(&k1, tx)) })
                .child(if busy || blocked.is_some() { approve.opacity(0.5).cursor(Cursor::Default) } else { approve.on_press(move |s: &mut App| s.approve_in_chat(&k2)) })
        };
        out.push(shadows(c.child(actions), &t.card_shadow));
    }
    out
}

/// A card asking to connect what the agent needs: the service's own mark, what it
/// is for, and the connection itself. A key is typed into the card's hidden field
/// and saved through the same call as Channels, so it shows there as connected and
/// never enters the chat; a Google, Meta or LinkedIn account signs in from here.
fn connect_card(s: &App, t: &Theme, i: usize, d: &crate::decisions::Decision, channel: &str) -> El {
    use crate::channel_setup::Kind;
    use crate::ui::widgets::{Variant, button};
    let key = d.key.clone();
    let kind = Kind::from_key(channel);
    let keyed = kind.is_some_and(Kind::keyed);
    let busy = s.deciding.as_deref() == Some(key.as_str()) || s.connecting.as_deref() == Some(key.as_str());
    let signing_in = s.connect_signin.as_ref().is_some_and(|(k, _)| k == &key);
    let mark_key = match channel {
        "google" => "ga4",
        "revenue" => "stripe",
        "github_data" => "github",
        other => other,
    };
    let logo = if crate::channel_marks::for_channel(mark_key).is_some() {
        crate::ui::channels::mark(t, mark_key, 44.0)
    } else {
        let initial = d.title.trim_start_matches("Connect ").chars().next().unwrap_or('?').to_uppercase().to_string();
        shadows(row().size(44.0, 44.0).radius(8.0).center().fill(t.foreground).child(label(initial, type_::SM_MEDIUM, t.background)), &t.control_shadow)
    };
    let (decline_d, open) = (d.clone(), (key.clone(), channel.to_string()));
    let later = button(t, &format!("connect-later-{i}-{key}"), "Not now", Variant::Outline);
    let later = if busy { later.opacity(0.5) } else { later.on_press(move |s: &mut App| {
        s.deciding = Some(decline_d.key.clone());
        s.net.decide(decline_d.clone(), false, None, None);
    }) };
    let connect = button(t, &format!("connect-{i}-{key}-go"), if signing_in { "Waiting for sign-in…" } else if busy { "Connecting…" } else { "Connect" }, Variant::Primary);
    let go = open.clone();
    let connect = if busy { connect.opacity(0.5) } else { connect.on_press(move |s: &mut App| s.connect_from_card(&go.0, &go.1)) };
    let head = row()
        .w_full()
        .gap(14.0)
        .center_y()
        .child(logo)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(label(d.title.clone(), type_::SM_MEDIUM, t.foreground).wrap())
                .children((!d.summary.is_empty()).then(|| label(d.summary.clone(), type_::SM_13, t.muted_foreground).wrap().max_lines(2))),
        );
    // What the card asks for, and where to get it.
    let help = match &d.act {
        crate::decisions::Act::Connect { help: Some((url, example)), .. } => Some((url.clone(), example.clone())),
        _ => None,
    };
    let fields: Vec<(usize, String)> = match kind {
        _ if !keyed => Vec::new(),
        Some(Kind::WordPress) => vec![(1, "Site address, https://…".into()), (2, "WordPress username".into()), (0, "Application password".into())],
        Some(Kind::Stripe) => vec![(0, "Restricted key, rk_live_…".into())],
        Some(Kind::Webflow) => vec![(0, "Site API token".into())],
        _ => vec![(0, help.as_ref().map(|(_, e)| e.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| "API key".into()))],
    };
    let blank = [rune::TextEdit::new("").secure(), rune::TextEdit::new(""), rune::TextEdit::new("")];
    let edits = s.connect_fields.get(&key).unwrap_or(&blank);
    // Each service's own key page; WordPress's lives on the person's own site.
    let get_key: Option<(&str, String)> = match kind {
        Some(Kind::Stripe) => Some(("Get a key", "https://dashboard.stripe.com/apikeys".into())),
        Some(Kind::Webflow) => Some(("Where to find it", "https://developers.webflow.com/data/reference/site-token".into())),
        Some(Kind::WordPress) => {
            let site = edits[1].text.trim().trim_end_matches('/').to_string();
            let site = if site.is_empty() || site.starts_with("http") { site } else { format!("https://{site}") };
            Some(("Get a password", if site.is_empty() { "https://wordpress.org/documentation/article/application-passwords/".into() } else { format!("{site}/wp-admin/profile.php#application-passwords-section") }))
        }
        _ if keyed => help.map(|(u, _)| ("Get a key", u)).filter(|(_, u)| !u.is_empty()),
        _ => None,
    };
    let mut c = col()
        .key(format!("connect-{i}-{key}"))
        .w_full()
        .max_w(560.0)
        .padding(14.0)
        .gap(12.0)
        .radius(12.0)
        .border(1.0, t.border)
        .fill(t.card)
        .role("group")
        .label("Connection needed")
        .transition(chip_in_t())
        .child(head);
    for (slot, placeholder) in fields {
        let (k, submit) = (key.clone(), open.clone());
        let input = text_input(&edits[slot], type_::SM)
            .key(format!("connect-field-{i}-{slot}-{key}"))
            .placeholder(placeholder.clone(), t.muted_foreground)
            .label(placeholder)
            .w_full()
            .color(t.foreground)
            .on_edit(move |s: &mut App| &mut s.card_fields(&k)[slot])
            .on_submit(move |s: &mut App, _| s.connect_from_card(&submit.0, &submit.1));
        c = c.child(shadows(row().w_full().h(36.0).px(12.0).radius(8.0).center_y().fill(t.control).child(input), &t.control_shadow));
    }
    if keyed {
        c = c.child(label("Saved privately to Channels. It never appears in the chat.", type_::XS, t.muted_foreground.alpha(0.8)).wrap());
    }
    if let Some((k, e)) = &s.connect_error {
        if k == &key {
            c = c.child(label(e.clone(), type_::SM_13, t.wrong).wrap().live_region(LiveRegion::Polite));
        }
    }
    // One action row on every card: the key's page on the left, the answer on the right.
    let mut bar = row().w_full().gap(8.0).center_y();
    bar = match get_key {
        Some((text, url)) => bar.child(button(t, &format!("connect-help-{i}-{key}"), text, Variant::Ghost).on_press_tx(move |_s: &mut App, tx| {
            let _ = tx.open_url(&url);
        })),
        None => bar,
    };
    c = c.child(bar.child(el().grow(1.0)).child(later).child(connect));
    shadows(c, &t.card_shadow)
}

fn chip_in_t() -> Transition {
    Transition::offset(0.0, 3.0).combined(Transition::opacity()).combined(Transition::scale(0.97))
}

// ---- The composer -----------------------------------------------------------

/// The box's inset around its round buttons, the same on every side, so the
/// buttons sit concentric with the pill's ends (radius = inset + 16).
pub(super) const COMPOSER_INSET: f32 = 6.0;
pub(super) const COMPOSER_BUTTON: f32 = 32.0;
pub(super) const COMPOSER_PILL: f32 = COMPOSER_INSET + COMPOSER_BUTTON / 2.0;

/// Equalizer bars for the composer's idle voice affordance.
fn waveform_bars(ink: rune::Color) -> El {
    row()
        .gap(2.0)
        .center_y()
        .child(el().size(2.0, 8.0).radius(1.0).fill(ink))
        .child(el().size(2.0, 14.0).radius(1.0).fill(ink))
        .child(el().size(2.0, 10.0).radius(1.0).fill(ink))
        .child(el().size(2.0, 16.0).radius(1.0).fill(ink))
}

/// The chat box. The right panel draws the same one under an artifact or a
/// helper (`ComposerSlot::Side`): its own text, the same model, files and
/// buttons, and what is sent goes to the chat about the tab in front.
pub fn composer(s: &App, t: &Theme, business: &str, slot: ComposerSlot, float_on_page: bool) -> El {
    let side = slot == ComposerSlot::Side;
    let text_state = if side { &s.side.composer } else { &s.composer };
    // The panel's box follows its own thread when the tab has one (`panel_thread`).
    let panel = if side { s.panel_thread() } else { None };
    let own_turn = match (side, panel) {
        (true, Some(p)) => &p.turn,
        (true, None) if s.panel_key().is_some() => &Turn::Idle,
        _ => &s.turn,
    };
    let working = matches!(own_turn, Turn::Working { .. });
    let blocked = !s.can_send_turn();
    let has_text = !text_state.text.trim().is_empty();
    let placeholder = if blocked && matches!(s.catalog, Load::Loading) {
        "Loading agent models…"
    } else if blocked {
        "No agent model is available. Connect one in Settings, Agent"
    } else if working {
        "Add to what the agent is doing"
    } else if side && matches!(s.side_tab(), crate::side::SideTab::Helper(_)) {
        "Ask about this helper's work"
    } else if side && matches!(s.side_tab(), crate::side::SideTab::Page(Page::Campaigns)) {
        "Reply to the agent about campaigns"
    } else if side {
        "Ask for a change to this page"
    } else if !s.transcript().is_empty() {
        "Reply to the agent, or type / for commands"
    } else {
        "Describe a task or ask a question"
    };
    let mut input = crate::ui::widgets::field_input(text_state, type_::BASE, t)
        .key(slot.key("composer-input"))
        .placeholder(placeholder, t.muted_foreground)
        .label("Message the agent")
        .w_full()
        .py(4.0)
        .max_h(192.0)
        .on_edit(move |s: &mut App| {
            // The "/" menu follows the box being typed in.
            if s.composer_slot != slot {
                s.composer_slot = slot;
                s.command_index = 0;
            }
            if side { &mut s.side.composer } else { &mut s.composer }
        })
        .on_input_paste(|s: &mut App, content, _tx| s.composer_paste(content))
        // Return sends, or with "Send with Enter" off adds a line (⌘Return sends then).
        .on_submit(move |s: &mut App, tx| {
            if s.prefs.enter_to_send {
                s.send_from(slot, tx);
            } else if side {
                s.side.composer.insert("\n");
            } else {
                s.composer.insert("\n");
            }
        });
    // While the "/" menu is open, arrows, Tab, Return and Escape drive it, in either box.
    input = input.on_input_key(move |s: &mut App, ev, tx| {
        s.composer_slot = slot;
        s.composer_key(ev, tx)
    });
    if !side {
        input = input.autofocus();
    }
    // The buttons at the box's right end, as the web composer draws them: while a
    // turn runs, a queue button (once something is typed) and Stop; otherwise Send,
    // only once something is typed.
    let circle = |key: &str, name: &str, help: &str, fill: rune::Color| {
        row().key(slot.key(key)).size(COMPOSER_BUTTON, COMPOSER_BUTTON).radius(COMPOSER_BUTTON / 2.0).center().role("button").label(name).help(help).focusable(true).cursor(Cursor::Pointer).fill(fill).motion(CONTROL)
    };
    let action_fill = if t.dark { t.foreground.alpha(0.12) } else { t.foreground.alpha(0.10) };
    let action_hover = t.foreground.alpha(if t.dark { 0.18 } else { 0.16 });
    let action_ink = t.foreground.alpha(0.85);
    /// Round composer control with the same accent hover as the "+" action menu.
    let action_btn = |key: &str, name: &str, help: &str, chosen: bool, child: El| {
        let hover_key = format!("hover:{}", slot.key(key));
        let hovered = s.row_hover.as_deref() == Some(hover_key.as_str());
        let b = row()
            .key(slot.key(key))
            .size(COMPOSER_BUTTON, COMPOSER_BUTTON)
            .radius(COMPOSER_BUTTON / 2.0)
            .center()
            .role("button")
            .label(name)
            .help(help)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_hover_change(crate::ui::widgets::track_hover(hover_key))
            .child(child);
        crate::ui::widgets::highlight(t, b, hovered, chosen)
    };
    let mut actions = row().gap(4.0).center_y().self_end();
    if working && has_text {
        // One control while the agent works: with a follow-up typed, stop
        // becomes send; once it is sent (the box empties) it is stop again.
        let can = !blocked;
        actions = actions.child(
            circle("stop", "Send follow-up", "Send the follow-up. It goes to the agent when this step finishes.", action_fill)
                .disabled(!can)
                .opacity(if can { 1.0 } else { 0.5 })
                .hover(action_hover)
                .on_press_tx(move |s: &mut App, tx| s.send_from(slot, tx))
                .child(ico(&icons::CORNER_DOWN_LEFT, 15.0, action_ink)),
        );
    } else if working {
        let stopping = matches!(own_turn, Turn::Working { stopping: true, .. });
        actions = actions.child(
            circle("stop", "Stop the agent", "Stop the agent", action_fill)
                .disabled(stopping)
                .hover(action_hover)
                .on_press(move |s: &mut App| if side && s.panel_key().is_some() { s.stop_panel() } else { s.stop_turn() })
                .child(el().size(10.0, 10.0).radius(2.0).fill(action_ink)),
        );
    } else if has_text {
        let can = !blocked;
        let send_help = if s.prefs.enter_to_send {
            "Send (Enter). Shift Enter adds a new line."
        } else {
            "Send (⌘ Enter). Enter adds a new line."
        };
        actions = actions.child(
            action_btn("send", "Send message", send_help, false, ico(&icons::CORNER_DOWN_LEFT, 16.0, action_ink))
                .disabled(!can)
                .opacity(if can { 1.0 } else { 0.5 })
                .on_press_tx(move |s: &mut App, tx| s.send_from(slot, tx)),
        );
    }
    // Voice input shares the subdued treatment of the send control.
    let mut trailing = row().gap(4.0).center_y().self_end();
    if !working && !has_text && s.prefs.voice_input {
        trailing = trailing.child(
            action_btn("voice-affordance", "Start voice input", "Voice input (macOS dictation)", false, waveform_bars(action_ink)).on_press_tx(
                move |_s: &mut App, tx| {
                    tx.focus(&slot.key("composer-input"), false);
                    crate::dictation::start();
                },
            ),
        );
    } else {
        trailing = trailing.child(actions);
    }
    // Quick actions beside the message input.
    let plus_open = s.chat_actions && s.composer_slot == slot;
    let plus_hover_key = format!("hover:{}", slot.key("chat-actions-trigger"));
    let plus_hovered = s.row_hover.as_deref() == Some(plus_hover_key.as_str());
    let plus = action_btn(
        "chat-actions-trigger",
        "Chat actions",
        "Chat actions",
        plus_open,
        ico(
            &icons::PLUS,
            18.0,
            if plus_hovered || plus_open { t.foreground } else { t.muted_foreground },
        ),
    )
    .self_end()
    .expanded(plus_open)
    .on_press_tx(move |s: &mut App, tx| {
        s.composer_slot = slot;
        s.chat_actions = !s.chat_actions;
        if s.chat_actions {
            tx.focus("chat-action-attach", false);
        }
    });

    let field_row = row()
        .key(slot.key("composer"))
        .w_full()
        .on_layout(move |s: &mut App, rect: [f32; 4]| s.composer_widths[side as usize] = rect[2])
        .min_h(COMPOSER_BUTTON + 2.0 * COMPOSER_INSET)
        .padding(COMPOSER_INSET)
        .gap(8.0)
        .items_end()
        .radius(COMPOSER_PILL)
        .border(1.0, t.border)
        // Solid over a page too: text read through it was hard to follow.
        .fill(t.card)
        // Files dropped on the box are attached, as on the web.
        .on_drop_files(|s: &mut App, paths, _tx| {
            for p in paths {
                s.attach_path(p);
            }
        })
        .child(plus)
        .child(col().grow(1.0).min_w(0.0).self_center().px(2.0).child(input))
        .child(trailing);
    let field = shadows(field_row, &t.control_shadow);

    // "Chat options" under the box: the business on the left; follow-ups, the
    // memory meter, the model and reasoning on the right, 12 points apart.
    let mut options = row()
        .w_full()
        .min_h(24.0)
        .px(12.0)
        .gap(16.0)
        .flex_wrap()
        .center_y()
        .child({
            // "Change the business": opens the business deck to choose what the next chat is about.
            let name = if s.general { "General chat".to_string() } else { business.to_string() };
            row()
                .key(slot.key("chat-context"))
                .gap(4.0)
                .center_y()
                .max_w(224.0)
                .min_w(0.0)
                .role("button")
                .label(format!("Change the business or client, now chatting about {name}"))
                .help(format!("Chatting about {name}"))
                .disabled(working)
                .focusable(!working)
                .cursor(if working { Cursor::Default } else { Cursor::Pointer })
                .hover_group()
                .on_press(move |s: &mut App| {
                    if !matches!(s.turn, Turn::Working { .. }) {
                        s.open_chat_picker();
                    }
                })
                .child(if s.general {
                    ico(&icons::FOLDER, 14.0, t.muted_foreground).group_color(t.foreground)
                } else if let Some(b) = s.active_business() {
                    business_logo(s, t, &b.id, &b.name, 14.0, 4.0)
                } else {
                    ico(&icons::FOLDER, 14.0, t.muted_foreground).group_color(t.foreground)
                })
                .child(label(name, type_::XS, t.muted_foreground).group_color(t.foreground).truncate())
        })
        .child(el().grow(1.0));
    let mut right = row().gap(12.0).center_y();
    if let Some(f) = followups_trigger(s, t, slot) {
        right = right.child(f);
    }
    if let Some(m) = context_meter(s, t, slot) {
        right = right.child(m);
    }
    right = right.child(model_trigger(s, t, working, slot));
    right = right.child(reasoning_trigger(s, t, working, slot));
    options = options.child(right);

    // Feedforward: once the person pauses, what the agent will take as given,
    // to correct before sending. The reply style changes with a press.
    let ahead = if side { Vec::new() } else { s.feedforward() };
    let ahead = (!ahead.is_empty()).then(|| {
        let mut r = row().key("feedforward").w_full().px(12.0).pb(4.0).gap(6.0).flex_wrap().center_y().role("note").label("What the agent will assume").transition(Transition::opacity());
        for (j, f) in ahead.iter().enumerate() {
            let style = matches!(f, chat::Forward::Style(_));
            let mut chip = row()
                .key(format!("forward-{j}"))
                .h(24.0)
                .px(10.0)
                .gap(4.0)
                .radius(12.0)
                .center_y()
                .border(1.0, t.border)
                .child(label(f.text(), type_::XS, t.muted_foreground));
            if style {
                chip = chip
                    .role("button")
                    .label(format!("{}, press to change", f.text()))
                    .help("Change how the agent answers")
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .hover(t.hover_tint)
                    .child(ico(&icons::CHEVRON_DOWN, 12.0, t.muted_foreground))
                    .on_press(|s: &mut App| s.cycle_style());
            }
            r = r.child(chip);
        }
        r
    });

    // The web's `space-y-0.5`: queued messages, attached files, the box, then its options.
    let mut stack = col().w_full().min_w(0.0).max_w(s.prefs.chat_width.max()).gap(2.0);
    if !s.attachments.is_empty() {
        let mut files = row().gap(6.0).flex_wrap().mb(4.0).label("Attached files");
        for (j, a) in s.attachments.iter().enumerate() {
            files = files.child(attachment_chip(t, &format!("pending-{j}"), &a.name, a.lines(), Some(j)));
        }
        stack = stack.child(files);
    }
    if let Some(e) = &s.attach_error {
        stack = stack.child(label(e.clone(), type_::XS, t.wrong).px(12.0).wrap().live_region(LiveRegion::Polite));
    }
    stack = stack.children(ahead);
    let rows = s.queue_rows();
    if !rows.is_empty() && !side {
        let held = s.queue_held();
        stack = stack.child(
            col()
                .key("queued-composer-band")
                .w_full()
                .gap(4.0)
                .child(label(if held { "Queued follow-ups, paused after the turn stopped" } else { "Queued follow-ups" }, type_::XS2.lh(14.0), t.muted_foreground))
                .child(queued(t, &rows, s.editing_queued.as_deref(), held)),
        );
    }
    if !side {
        if let Some(pills) = composer_pills(s, t) {
            stack = stack.child(pills);
        }
    }
    // Centred up to `chat_width`; still shrinks with the column when the side panel is open.
    col()
        .w_full()
        .min_w(0.0)
        .px(24.0)
        .pb(8.0)
        .items_center()
        .child(stack.child(field.w_full().min_w(0.0)).child(options.w_full().min_w(0.0)))
}

fn composer_pills(s: &App, t: &Theme) -> Option<El> {
    let pill = |key: &str, title: String, icon: &'static rune::Icon| {
        row().key(key.to_string()).h(28.0).px(10.0).gap(6.0).radius(14.0).center_y()
            .border(1.0, t.border).fill(t.card).role("button").label(title.clone())
            .focusable(true).cursor(Cursor::Pointer).hover(t.accent)
            .child(ico(icon, 14.0, t.muted_foreground))
            .child(label(title, type_::XS, t.foreground))
    };
    let mut pills = row().key("composer-pills").w_full().gap(8.0).flex_wrap().pb(8.0);
    let mut count = 0;
    if s.brief_schedule_here() {
        count += 1;
        let title = if s.brief_schedule.saving { "Weekly brief · Saving…" } else { "Weekly brief · Turn off" };
        pills = pills.child(pill("brief-schedule-toggle", title.into(), &icons::CALENDAR_CLOCK)
            .disabled(s.brief_schedule.saving || !matches!(s.turn, Turn::Idle))
            .on_press(|s: &mut App| s.toggle_brief_schedule()));
    }
    let changes = s.chat_artifacts();
    if !changes.is_empty() {
        count += 1;
        let (added, removed) = s.chat_change_totals();
        let pending = s.artifact_diff_pending.len();
        let mut chip = row()
            .key("composer-changes")
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .radius(14.0)
            .center_y()
            .border(1.0, t.border)
            .fill(t.card)
            .role("button")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover(t.accent)
            .child(ico(&icons::GIT_COMPARE, 14.0, t.muted_foreground))
            .child(label("Changes", type_::XS, t.foreground));
        let help = if added > 0 || removed > 0 {
            format!("{added} added, {removed} removed in this chat")
        } else if pending > 0 {
            "Counting what changed…".into()
        } else {
            format!("{} in this chat", changes.len())
        };
        chip = chip.label(help);
        if added > 0 {
            chip = chip.child(label(format!("+{added}"), type_::XS.features("'tnum' 1"), t.supported));
        }
        if removed > 0 {
            chip = chip.child(label(format!("−{removed}"), type_::XS.features("'tnum' 1"), t.wrong));
        } else if added == 0 && removed == 0 && pending == 0 && changes.len() > 1 {
            chip = chip.child(label(format!("· {}", changes.len()), type_::XS.features("'tnum' 1"), t.muted_foreground));
        }
        pills = pills.child(chip.on_press(|s: &mut App| s.launch(crate::side::Launch::Changes)));
    }
    // The helpers this chat started, as the changes are: running ones turn their
    // loader; each opens its session beside the chat.
    let helpers = chat_helpers(s);
    let starting = matches!(&s.turn, Turn::Working { progress, .. } if progress.running.iter().any(|r| r.1 == "delegate_task"));
    const SHOWN: usize = 3;
    for task in helpers.iter().take(SHOWN) {
        count += 1;
        let running = task.status == "RUNNING";
        let mark = if running {
            let spin = ico(&icons::LOADER, 14.0, t.working);
            if s.prefs.reduce_motion { spin } else { spin.looping(rune::LoopSpec::rotation(1.0)) }
        } else if task.status == "COMPLETED" {
            ico(&icons::CHECK, 14.0, t.muted_foreground)
        } else {
            ico(&icons::USERS, 14.0, t.muted_foreground)
        };
        let title = if task.title.trim().is_empty() { chat::role_label(&task.role).to_string() } else { task.title.trim().to_string() };
        let mut chip = row()
            .key(format!("composer-helper-{}", task.id))
            .h(28.0)
            .max_w(260.0)
            .px(10.0)
            .gap(6.0)
            .radius(14.0)
            .center_y()
            .border(1.0, t.border)
            .fill(t.card)
            .hover(t.accent)
            .label(format!("{} helper, {}: {title}", chat::role_label(&task.role), chat::task_status(&task.status).to_lowercase()))
            .help(task.model.clone().unwrap_or_else(|| "Open the helper session".into()))
            .child(mark)
            .child(label(title, type_::XS, t.foreground).truncate().min_w(0.0));
        if !task.session_id.is_empty() {
            let id = task.session_id.clone();
            chip = chip.role("button").focusable(true).cursor(Cursor::Pointer).on_press(move |s: &mut App| s.open_helper(&id));
        }
        pills = pills.child(chip);
    }
    if helpers.len() > SHOWN {
        count += 1;
        pills = pills.child(pill("composer-helpers-more", format!("+{} helpers", helpers.len() - SHOWN), &icons::USERS));
    } else if starting && helpers.iter().all(|h| h.status != "RUNNING") {
        count += 1;
        let spin = ico(&icons::LOADER, 14.0, t.working);
        pills = pills.child(
            row().key("composer-helper-starting").h(28.0).px(10.0).gap(6.0).radius(14.0).center_y().border(1.0, t.border).fill(t.card)
                // A slow turn: starting a helper takes a while, and a quick spin would hurry it.
                .child(if s.prefs.reduce_motion { spin } else { spin.looping(rune::LoopSpec::rotation(4.0)) })
                .child(label("Starting a helper", type_::XS, t.foreground)),
        );
    }
    let n = s.queue_rows().len();
    if n > 0 {
        count += 1;
        let title = if n == 1 { "1 queued follow-up".to_string() } else { format!("{n} queued follow-ups") };
        pills = pills.child(pill("composer-queued", title, &icons::CORNER_DOWN_RIGHT));
    }
  (count > 0).then_some(pills)
}

/// The helpers this chat started, newest status of each, running ones first:
/// those in stored replies and those the turn under way started.
fn chat_helpers(s: &App) -> Vec<chat::TaskRef> {
    let mut out: Vec<chat::TaskRef> = Vec::new();
    let messages = s.transcript();
    let live = match &s.turn {
        Turn::Working { progress, .. } => progress.tasks.clone(),
        _ => Vec::new(),
    };
    for t in messages.iter().flat_map(|m| m.tasks.iter()).chain(live.iter()) {
        match out.iter_mut().find(|x| x.id == t.id) {
            Some(x) => {
                x.status = t.status.clone();
                if x.session_id.is_empty() {
                    x.session_id = t.session_id.clone();
                }
            }
            None => out.push(t.clone()),
        }
    }
    out.sort_by_key(|t| t.status != "RUNNING");
    out
}

/// A file attached to a message: its name and length, removable before sending.
fn attachment_chip(t: &Theme, key: &str, name: &str, lines: usize, remove: Option<usize>) -> El {
    let mut c = row()
        .key(key.to_string())
        .h(32.0)
        .max_w(256.0)
        .pl(10.0)
        .pr(if remove.is_some() { 4.0 } else { 10.0 })
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(t.card)
        .help(name.to_string())
        .child(ico(&icons::FILE_TEXT, 14.0, t.muted_foreground))
        .child(label(name.to_string(), type_::XS_MEDIUM.lh(16.0), t.foreground).truncate().min_w(0.0))
        .child(label(format!("{} line{}", crate::insights::int(lines as f64), if lines == 1 { "" } else { "s" }), type_::XS, t.muted_foreground));
    if let Some(j) = remove {
        c = c.child(
            row()
                .key(format!("{key}-remove"))
                .size(24.0, 24.0)
                .radius(5.0)
                .center()
                .role("button")
                .label(format!("Remove {name}"))
                .cursor(Cursor::Pointer)
                .hover(t.accent)
                .on_press(move |s: &mut App| {
                    if j < s.attachments.len() {
                        s.attachments.remove(j);
                    }
                })
                .child(ico(&icons::X, 14.0, t.muted_foreground)),
        );
    }
    shadows(c, &t.card_shadow)
}

/// The slash commands matching what's typed; pressing one sends it.

/// Messages waiting for the turn under way. Each can go now (stopping the
/// agent), move up, be edited in the chat box or be removed; a queue paused
/// after a stop or a failure offers Resume. A message still being saved shows
/// without buttons.
fn queued(t: &Theme, list: &[(Option<String>, String)], editing: Option<&str>, held: bool) -> El {
    let mut c = col().key("queued").w_full().gap(4.0).role("list").label("Queued messages");
    let button = |key: String, text: &'static str, act: Box<dyn Fn(&mut App)>| {
        row()
            .key(key)
            .h(28.0)
            .px(10.0)
            .radius(6.0)
            .center()
            .role("button")
            .label(text)
            .cursor(Cursor::Pointer)
            .fill(t.accent)
            .hover(t.hover_tint)
            .on_press(move |s: &mut App| act(s))
            .child(label(text, type_::XS_MEDIUM, t.foreground))
    };
    let icon_button = |key: String, name: &'static str, icon: &'static rune::Icon, act: Box<dyn Fn(&mut App)>| {
        row()
            .key(key)
            .size(28.0, 28.0)
            .radius(6.0)
            .center()
            .role("button")
            .label(name)
            .cursor(Cursor::Pointer)
            .hover(t.hover_tint)
            .on_press(move |s: &mut App| act(s))
            .child(ico(icon, 14.0, t.muted_foreground))
    };
    for (i, (id, m)) in list.iter().enumerate() {
        let is_editing = id.is_some() && id.as_deref() == editing;
        let status = if is_editing { "Editing".to_string() } else if i == 0 { if held { "Paused".to_string() } else { "Next".to_string() } } else { format!("Queued {}", i + 1) };
        let mut line = row()
            .key(format!("queued-{i}"))
            .w_full()
            .min_h(36.0)
            .pl(12.0)
            .pr(4.0)
            .py(4.0)
            .gap(8.0)
            .center_y()
            .radius(10.0)
            .fill(t.card)
            .child(ico(&icons::CORNER_DOWN_RIGHT, 14.0, t.muted_foreground))
            .child(label(m.clone(), type_::SM, t.foreground).truncate().grow(1.0).min_w(0.0))
            .child(label(status, type_::XS, t.muted_foreground));
        let saved = id.is_some();
        if held && i == 0 && saved {
            line = line.child(button("queued-resume".into(), "Resume", Box::new(|s: &mut App| s.resume_queue())));
        }
        if saved || !list.iter().any(|(x, _)| x.is_some()) {
            line = line.child(button(format!("queued-now-{i}"), "Send now", Box::new(move |s: &mut App| s.send_queued_now(i))));
            if i > 0 {
                line = line.child(icon_button(format!("queued-up-{i}"), "Move up", &icons::ARROW_UP, Box::new(move |s: &mut App| s.queue_up(i))));
            }
            if saved {
                line = line.child(
                    row()
                        .key(format!("queued-edit-{i}"))
                        .size(28.0, 28.0)
                        .radius(6.0)
                        .center()
                        .role("button")
                        .label(if is_editing { "Stop editing" } else { "Edit queued message" })
                        .cursor(Cursor::Pointer)
                        .hover(t.hover_tint)
                        .on_press_tx(move |s: &mut App, tx| s.edit_queued(i, tx))
                        .child(ico(&icons::PEN_LINE, 14.0, if is_editing { t.foreground } else { t.muted_foreground })),
                );
            }
            line = line.child(icon_button(format!("queued-remove-{i}"), "Remove queued message", &icons::X, Box::new(move |s: &mut App| s.unqueue(i))));
        }
        c = c.child(shadows(line, &t.card_shadow));
    }
    c
}

/// How full the chat's memory was on the last turn, as a small ring and percent.
fn context_meter(s: &App, t: &Theme, slot: ComposerSlot) -> Option<El> {
    let messages = s.conversation.ready()?.messages.as_slice();
    let use_ = messages.iter().rev().find_map(|m| m.context.as_ref()).filter(|c| c.budget_chars > 0)?;
    let pct = use_.percent();
    let tone = if pct >= 90 { t.partial } else { t.muted_foreground };
    let r = 6.0f32;
    let ring = |from: f32, to: f32| -> Vec<[f32; 2]> {
        let n = 48;
        (0..=n).map(|k| {
            let a = (from + (to - from) * k as f32 / n as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            [8.0 + r * a.cos(), 8.0 + r * a.sin()]
        }).collect()
    };
    let mut shape = rune::Shape::new().stroke(ring(0.0, 1.0), 2.0, t.muted_foreground.alpha(0.25));
    if pct > 0 {
        shape = shape.stroke(ring(0.0, pct as f32 / 100.0), 2.0, tone);
    }
    Some(
        row()
            .key(slot.key("context-meter"))
            .gap(4.0)
            .center_y()
            .role("img")
            .label(format!("Chat memory {pct}% full"))
            .help(use_.note())
            .focusable(true)
            .child(rune::canvas(shape).size(16.0, 16.0))
            .child(label(format!("{pct}%"), type_::XS.features("'tnum' 1"), tone)),
    )
}

/// Says which model runs in place of the picked one, while that one is unavailable.
fn stand_in_note(s: &App) -> Option<String> {
    let stand_in = s.model_stand_in()?;
    let picked = s.agent_model.as_deref()?;
    let picked = picked.split_once(':').map_or(picked, |(_, m)| m);
    Some(format!("{picked} isn't available right now, so the agent uses {} instead. It goes back to {picked} once that works again.", stand_in.name))
}

/// The composer's model button: the chosen model's logo and name.
fn model_trigger(s: &App, t: &Theme, locked: bool, slot: ComposerSlot) -> El {
    let chosen = s.chosen_model();
    let name = match (&s.catalog, chosen) {
        (_, Some(o)) if !s.model_unavailable() => o.name.clone(),
        (_, _) if s.model_unavailable() => "Model unavailable".into(),
        (Load::Loading | Load::Idle, _) => "Checking providers…".into(),
        _ => "Choose a model".into(),
    };
    let mut r = row()
        .key(slot.key("model-picker"))
        .gap(4.0)
        .center_y()
        .max_w(224.0)
        .role("button")
        .label("Agent model")
        .disabled(locked)
        .focusable(true)
        .cursor(if locked { Cursor::Default } else { Cursor::Pointer })
        .opacity(if locked { 0.5 } else { 1.0 })
        .hover_group()
        .on_press(move |s: &mut App| {
            if !matches!(s.turn, Turn::Working { .. }) {
                s.composer_slot = slot;
                s.open_model_menu();
            }
        });
    if let Some(note) = stand_in_note(s) {
        r = r.help(note);
    }
    if let Some(o) = chosen.filter(|_| !s.model_unavailable()) {
        r = r.child(brands::mark(t, &o.brand, 16.0));
    }
    let ink = if s.model_unavailable() { t.wrong } else { t.muted_foreground };
    r.child(label(name, type_::XS, ink).group_color(if s.model_unavailable() { t.wrong } else { t.foreground }).truncate()).child(ico(&icons::CHEVRON_DOWN, 14.0, t.muted_foreground).group_color(t.foreground))
}

/// The reasoning effort for the next reply, beside the model, when the model reports any.
fn reasoning_trigger(s: &App, t: &Theme, locked: bool, slot: ComposerSlot) -> El {
    // Always shown, as on the web; disabled while the model reports no reasoning controls.
    let none = s.chosen_model().filter(|_| !s.model_unavailable()).is_none_or(|m| m.efforts.is_empty());
    let locked = locked || none;
    let name = s.reasoning_effort().map(chat::effort_label).unwrap_or_else(|| "Reasoning".into());
    row()
        .key(slot.key("reasoning-picker"))
        .gap(4.0)
        .center_y()
        .role("button")
        .label("Reasoning effort")
        .help(if none { "This provider hasn't reported reasoning controls for this model." } else { "Reasoning effort for the next reply" })
        .disabled(locked)
        .focusable(!locked)
        .cursor(if locked { Cursor::Default } else { Cursor::Pointer })
        .hover_group()
        .on_press(move |s: &mut App| {
            if !locked && !matches!(s.turn, Turn::Working { .. }) {
                s.composer_slot = slot;
                s.menu = Some(crate::state::Menu::Reasoning);
            }
        })
        .child(label(name, type_::XS, t.muted_foreground).group_color(if locked { t.muted_foreground } else { t.foreground }))
        .child(ico(&icons::CHEVRON_DOWN, 16.0, t.muted_foreground).group_color(if locked { t.muted_foreground } else { t.foreground }))
}

/// Default and the efforts the model offers, each a 40-point row as the web's select draws them.
pub fn reasoning_menu(s: &App, t: &Theme) -> El {
    let efforts = s.chosen_model().map(|m| m.efforts.clone()).unwrap_or_default();
    let current = s.reasoning_effort().map(str::to_string);
    let mut m = shadows(col().key("reasoning-menu").w(176.0).padding(4.0).gap(1.0).radius(12.0).fill(t.popover), &t.float_shadow).focus_group().role("listbox").label("Reasoning effort");
    let row_ = |key: String, name: String, on: bool, effort: Option<String>| {
        let hk = format!("effort:{key}");
        let r = row()
            .key(key)
            .w_full()
            .h(40.0)
            .px(12.0)
            .radius(8.0)
            .center_y()
            .role("option")
            .label(name.clone())
            .checked(on)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_hover_change(hover_key(hk.clone()))
            .focus_highlight(t.accent)
            .on_press(move |s: &mut App| s.choose_reasoning(effort.clone()))
            .child(label(name, type_::SM, t.foreground).grow(1.0))
            .children(on.then(|| ico(&icons::CHECK, 14.0, secondary(t))));
        let r = if on { r.autofocus() } else { r };
        let hovered = s.row_hover.as_deref() == Some(hk.as_str());
        crate::ui::widgets::highlight(t, r, hovered, false)
    };
    m = m.child(row_("effort-default".into(), "Default".into(), current.is_none(), None));
    for e in efforts {
        m = m.child(row_(format!("effort-{e}"), chat::effort_label(&e), current.as_deref() == Some(e.as_str()), Some(e.clone())));
    }
    m.anchored(s.composer_slot.key("reasoning-picker"), Side::Top, Align::End, 8.0).modal(true, |s: &mut App| s.menu = None)
}

/// Remembers which menu row the pointer is over, so its highlight eases in and out.
fn hover_key(key: String) -> impl Fn(&mut App, bool, &mut rune::Tx) + 'static {
    move |s: &mut App, inside, _tx| {
        if inside {
            s.row_hover = Some(key.clone());
        } else if s.row_hover.as_deref() == Some(key.as_str()) {
            s.row_hover = None;
        }
    }
}

/// The model picker, opened over the composer: provider logos to filter by,
/// then each model with its logo and the connection it runs on.
pub fn model_menu(s: &App, t: &Theme) -> El {
    let options = s.catalog.ready().cloned().unwrap_or_default();
    // Opened from Settings, it picks the model helpers run on instead.
    let helper = s.menu == Some(crate::state::Menu::HelperModel);
    let chosen = if helper { s.prefs.helper_model.clone() } else { s.chosen_model().map(|o| o.value.clone()) };
    let mut providers: Vec<String> = Vec::new();
    for o in &options {
        if !providers.contains(&o.provider) {
            providers.push(o.provider.clone());
        }
    }
    let filter = s.model_filter.clone().filter(|f| providers.contains(f));
    let query = s.model_query.as_ref().map(|q| q.text.trim().to_lowercase()).unwrap_or_default();

    // The providers as bare logos, or the search field in their place.
    let mut tabs = row().w_full().h(32.0).gap(2.0).center_y().role("group").label("Model providers");
    match &s.model_query {
        Some(q) => {
            tabs = tabs.child(ico(&icons::SEARCH, 14.0, t.muted_foreground).ml(8.0)).child(
                text_input(q, type_::SM)
                    .key("model-search")
                    .placeholder("Search models…", t.muted_foreground)
                    .label("Search models")
                    .grow(1.0)
                    .min_w(0.0)
                    .color(t.foreground)
                    .on_edit(|s: &mut App| s.model_query.get_or_insert_with(|| rune::TextEdit::new(""))),
            );
        }
        None => {
            for p in &providers {
                let on = filter.as_deref() == Some(p.as_str());
                let logo = if p == "hosted" { options.iter().find(|o| o.provider == "hosted").map(|o| o.brand.clone()).unwrap_or_else(|| "gemini".into()) } else if p == "claude" { "claude-code".into() } else { p.clone() };
                let key = p.clone();
                tabs = tabs.child(
                    row()
                        .key(format!("provider-{p}"))
                        .size(32.0, 32.0)
                        .radius(6.0)
                        .center()
                        .role("button")
                        .label(chat::driver_name(p))
                        .help(chat::driver_name(p))
                        .checked(on)
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .opacity(if on { 1.0 } else { 0.5 })
                        .hover(t.hover_tint)
                        .on_press(move |s: &mut App| s.model_filter = if s.model_filter.as_deref() == Some(key.as_str()) { None } else { Some(key.clone()) })
                        .child(brands::mark(t, &logo, 18.0)),
                );
            }
            tabs = tabs.child(el().grow(1.0));
        }
    }
    let searching = s.model_query.is_some();
    tabs = tabs.child(
        row()
            .key("model-search-toggle")
            .size(28.0, 28.0)
            .radius(6.0)
            .center()
            .role("button")
            .label(if searching { "Close search" } else { "Search models" })
            .help(if searching { "Close search" } else { "Search models" })
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover(t.hover_tint)
            .on_press_tx(move |s: &mut App, tx| {
                if s.model_query.take().is_none() {
                    s.model_query = Some(rune::TextEdit::new(""));
                    tx.focus("model-search", false);
                }
            })
            .child(ico(if searching { &icons::X } else { &icons::SEARCH }, 14.0, t.muted_foreground)),
    );

    // One line per model, the computer it runs on after its name; the list scrolls past eight.
    let visible: Vec<_> = options
        .iter()
        .filter(|o| searching || filter.as_deref().is_none_or(|f| f == o.provider))
        .filter(|o| query.is_empty() || o.name.to_lowercase().contains(&query) || o.instance.as_deref().is_some_and(|i| i.to_lowercase().contains(&query)))
        .filter(|o| chosen.as_deref() == Some(o.value.as_str()) || !crate::chat::is_alias_twin(o, &options))
        .collect();
    let mut list = col().w_full().gap(1.0).focus_group().role("listbox").label("Models");
    if helper && query.is_empty() {
        // The two choices that are not one model.
        for (value, name, note) in [(None, "Let the agent choose", "It picks a model for each helper"), (Some("chat"), "Same as the chat", "Helpers use the chat's own model")] {
            let on = chosen.as_deref() == value;
            let key = format!("helper-choice:{}", value.unwrap_or("agent"));
            let mut r = row()
                .key(key.clone())
                .w_full()
                .px(8.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .role("option")
                .label(name)
                .checked(on)
                .focusable(true)
                .focus_highlight(t.accent)
                .cursor(Cursor::Pointer)
                .on_hover_change(hover_key(key.clone()))
                .on_press(move |s: &mut App| {
                    s.set_pref(|p| p.helper_model = value.map(str::to_string));
                    s.menu = None;
                })
                .child(row().size(16.0, 16.0).center().child(ico(&icons::USERS, 14.0, t.muted_foreground)))
                .child(col().grow(1.0).min_w(0.0).child(label(name, type_::SM, t.foreground).truncate()).child(label(note, type_::XS, t.muted_foreground).truncate()));
            if on {
                r = r.child(ico(&icons::CHECK, 16.0, secondary(t)));
            }
            let hovered = s.row_hover.as_deref() == Some(key.as_str());
            list = list.child(crate::ui::widgets::highlight(t, r, hovered, on));
        }
    }
    for o in &visible {
        let on = chosen.as_deref() == Some(o.value.as_str());
        let value = o.value.clone();
        let mut r = row()
            .key(format!("model-{}", o.value))
            .w_full()
            .px(8.0)
            .py(8.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .role("option")
            .label(o.name.clone())
            .checked(on)
            .focusable(true)
            .autofocus_if(on)
            .focus_highlight(t.accent)
            .cursor(Cursor::Pointer)
            .on_hover_change(hover_key(format!("model:{}", o.value)))
            .on_press(move |s: &mut App| {
                if helper {
                    let v = value.clone();
                    s.set_pref(|p| p.helper_model = Some(v));
                    s.menu = None;
                } else {
                    s.choose_agent_model(value.clone());
                }
            })
            .child(brands::mark(t, &o.brand, 16.0))
            // The web's row: the model's name, and the computer it runs on under it.
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(label(o.name.clone(), type_::SM, t.foreground).truncate())
                    .children(o.instance.clone().map(|i| label(i, type_::XS, t.muted_foreground).truncate())),
            );
        if on {
            r = r.child(ico(&icons::CHECK, 16.0, secondary(t)));
        }
        let hovered = s.row_hover.as_deref() == Some(format!("model:{}", o.value).as_str());
        list = list.child(crate::ui::widgets::highlight(t, r, hovered, on));
    }
    // The web's `max-h-64` list, inset 4 points, 6 above and below.
    let list = col().key("model-list").w_full().max_h(256.0).mt(4.0).px(4.0).py(6.0).child(list).scroll(ScrollSpec { stick_bottom: false });
    let status = match &s.catalog {
        Load::Loading | Load::Idle if options.is_empty() => Some("Checking providers…".to_string()),
        Load::Failed(e) => Some(format!("Providers could not load. {e}")),
        _ if options.is_empty() => Some("No agent model is ready. Connect a provider in Settings.".into()),
        _ if visible.is_empty() => Some("No model matches.".into()),
        _ => None,
    };
    let manage = label("Manage providers…", type_::SM_13, t.foreground)
        .key("manage-providers")
        .w_full()
        .h(32.0)
        .px(8.0)
        .radius(6.0)
        .center_y()
        .role("button")
        .cursor(Cursor::Pointer)
        .hover(t.hover_tint)
        .on_press(|s: &mut App| s.open_settings(crate::state::SettingsPage::Agent));
    // The web's picker: 21rem wide, 8 points in, a hairline border; in dark mode
    // the lighter #303030 surface with a #414141 border, so rows hover darker.
    let (surface, rim) = if t.dark { (crate::theme::hex("#303030"), crate::theme::hex("#414141")) } else { (t.popover, t.border) };
    let mut m = shadows(col().key("model-menu").w(336.0).padding(8.0).radius(12.0).fill(surface).border(1.0, rim), &t.float_shadow).child(tabs).child(list);
    if let Some(st) = status {
        m = m.child(label(st, type_::XS, t.muted_foreground).px(8.0).py(12.0).wrap());
    }
    if helper {
    } else if s.model_unavailable() {
        m = m.child(label("No model is available right now. Connect one under Manage.", type_::XS, t.wrong).px(8.0).py(8.0).wrap());
    } else if let Some(note) = stand_in_note(s) {
        m = m.child(label(note, type_::XS, t.muted_foreground).px(8.0).py(8.0).wrap());
    }
    if helper {
        return m.role("dialog").label("Choose the helpers' model").anchored("settings-helper-model".to_string(), Side::Bottom, Align::End, 6.0).modal(true, |s: &mut App| s.menu = None);
    }
    m.child(el().w_full().h(1.0).mt(6.0).mb(4.0).fill(t.border))
        .child(manage)
        .role("dialog")
        .label("Choose an agent model")
        .anchored(s.composer_slot.key("model-picker"), Side::Top, Align::End, 8.0)
        .modal(true, |s: &mut App| s.menu = None)
}

/// The composer's "/" menu (`role="listbox" aria-label="Commands"` in
/// `agent-chat.tsx`): commands, then playbooks, by name only, 28-point rows in
/// small medium-weight text; the highlighted row (arrows or pointer) takes the
/// accent fill and the control shadow.
fn command_menu(s: &App, t: &Theme) -> Option<El> {
    let entries = s.menu_entries();
    if entries.is_empty() {
        return None;
    }
    let active = s.command_index.min(entries.len() - 1);
    let width = s.composer_widths[(s.composer_slot == ComposerSlot::Side) as usize].max(1.0);
    let mut items = col().key("command-menu-list").w_full().min_h(0.0);
    for (i, e) in entries.iter().enumerate() {
        let on = i == active;
        let id = e.id();
        let r = crate::ui::widgets::highlight(
            t,
            row()
                .key(format!("command-{id}"))
                .w_full()
                .h(36.0)
                .px(10.0)
                .radius(6.0)
                .center_y()
                .role("option")
                .label(e.name().to_string())
                .checked(on)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .on_hover_change(move |s: &mut App, inside, _tx| {
                    if inside {
                        s.command_index = i;
                    }
                })
                .on_press_tx(move |s: &mut App, tx| s.choose_entry(&id, tx))
                .child(label(e.name().to_string(), type_::XS_MEDIUM, t.foreground).truncate().grow(1.0).min_w(0.0)),
            on,
            false,
        );
        items = items.child(r);
    }
    let menu = col()
        .key("command-menu")
        .w(width)
        .min_h(0.0)
        .padding(4.0)
        .radius(10.0)
        .fill(t.popover)
        .border(1.0, t.border)
        .role("listbox")
        .label("Commands")
        .focus_group()
        .child(items.max_h(332.0).min_h(0.0).shrink().scroll(ScrollSpec { stick_bottom: false }))
        .anchored_fit(s.composer_slot.key("composer"), Side::Top, Align::Start, 12.0);
    Some(shadows(menu, &t.control_shadow))
}

/// "Start a new chat" (`new-chat-dialog.tsx`): a search, "Start without a
/// business", then the businesses and client records, each listed once.
pub fn new_chat_dialog(s: &App, t: &Theme, k: &Kit, n: &crate::state::NewChat, layer: &mut Vec<El>) {
    let search = crate::ui::widgets::field_input(&n.query, type_::SM, t)
        .key("new-chat-search")
        .placeholder("Search businesses", t.muted_foreground)
        .label("Search businesses")
        .w_full()
        .on_edit(|s: &mut App| &mut s.new_chat.as_mut().expect("dialog open").query);
    // The "/" menu's surface: popover fill and border, with its accent highlight under the pointer.
    let field_hovered = s.row_hover.as_deref() == Some("new:search");
    let field = shadows(
        crate::ui::widgets::highlight(
            t,
            row().key("new-chat-field").w_full().h(44.0).px(12.0).gap(10.0).radius(10.0).center_y().border(1.0, t.border)
                .on_hover_change(hover_key("new:search".into()))
                .child(ico(&icons::SEARCH, 16.0, t.muted_foreground)).child(col().grow(1.0).min_w(0.0).child(search)),
            field_hovered,
            false,
        ).fill(if field_hovered { t.accent } else { t.card }),
        &t.float_shadow,
    );
    let hover = |key: String, r: El| {
        let hovered = s.row_hover.as_deref() == Some(key.as_str());
        crate::ui::widgets::highlight(t, r.on_hover_change(hover_key(key)), hovered, false)
    };
    let general = hover(
        "new:general".into(),
        row()
            .key("new-chat-general")
            .w_full()
            .px(12.0)
            .py(12.0)
            .gap(12.0)
            .radius(8.0)
            .center_y()
            .role("button")
            .label("Start without a business")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut App| s.start_chat(None))
            .child(ico(&icons::MESSAGES_SQUARE, 20.0, t.muted_foreground))
            .child(col().child(label("Start without a business", type_::SM_MEDIUM, t.foreground)).child(label("A general chat, without business context", type_::SM_13, t.muted_foreground))),
    );
    // A client record is the same business seen from the agency side: listed once, by its own name.
    let q = n.query.text.trim().to_lowercase();
    let body = match &n.clients {
        Load::Ready(clients) => {
            let ids: std::collections::HashSet<&str> = clients.iter().map(|c| c.0.as_str()).collect();
            let targets: Vec<(String, String)> = s
                .businesses
                .iter()
                .filter(|b| !ids.contains(b.id.as_str()))
                .map(|b| (b.id.clone(), b.name.clone()))
                .chain(clients.iter().cloned())
                .filter(|(_, name)| name.to_lowercase().contains(&q))
                .collect();
            if targets.is_empty() {
                label(if q.is_empty() { "No businesses yet. You can start a general chat." } else { "No matching businesses." }, type_::SM, t.muted_foreground).px(8.0).py(16.0)
            } else {
                let mut list = col().w_full().py(4.0).label("Businesses").child(label("Businesses", type_::SM_13, t.muted_foreground).px(12.0).py(6.0));
                for (id, name) in targets {
                    let pick = id.clone();
                    list = list.child(hover(
                        format!("new:{id}"),
                        row()
                            .key(format!("new-chat-{id}"))
                            .w_full()
                            .px(12.0)
                            .py(10.0)
                            .gap(12.0)
                            .radius(8.0)
                            .center_y()
                            .role("button")
                            .label(name.clone())
                            .focusable(true)
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut App| s.start_chat(Some(pick.clone())))
                            .child(crate::ui::widgets::business_logo(s, t, &id, &name, 20.0, 5.0))
                            .child(label(name, type_::SM, t.foreground).truncate()),
                    ));
                }
                list
            }
        }
        Load::Failed(_) => row()
            .px(8.0)
            .py(16.0)
            .gap(4.0)
            .child(label("Couldn't load your businesses.", type_::SM, t.foreground))
            .child(label("Try again", type_::SM, t.foreground).role("button").cursor(Cursor::Pointer).on_press_tx(|s: &mut App, tx| s.open_new_chat(tx))),
        _ => label("Loading workspaces…", type_::SM, t.muted_foreground).px(8.0).py(16.0),
    };
    // Managing and adding businesses live in the business picker (the sidebar's top).

    let list = col()
        .w_full()
        .radius(10.0)
        .fill(t.popover)
        .border(1.0, t.border)
        .clip_rounded(10.0)
        .child(col().w_full().px(4.0).pt(4.0).child(general))
        .child(col().key("new-chat-list").w_full().max_h(360.0).px(4.0).py(4.0).border_sides([1.0, 0.0, 0.0, 0.0], t.border).child(body).scroll(ScrollSpec { stick_bottom: false }));
    let close = |s: &mut App| s.new_chat = None;
    let panel = col()
        .key("new-chat-dialog")
        .role("dialog")
        .label("Start a new chat")
        .w_full()
        .max_w(672.0)
        .gap(6.0)
        .child(field)
        .child(shadows(list, &t.float_shadow))
        .token_motion(k.motion.overlay)
        .modal(true, close)
        .modal_click_outside(true);
    layer.push(col().key("new-chat-layer").absolute(0.0, 0.0).w_full().h_full().pt(96.0).px(12.0).items_center().child(panel));
}

// ---- Overlays: the "/" menu, the "+" menu and their dialogs ---------------------

/// What the agent view floats over the window, built with Rune's kit: the "/"
/// menu as a `PopupList` above the composer, the "+" menu, and its dialogs.
/// Whether the composer's "/" menu is showing: it floats over the chat
/// without blurring it, since the composer it belongs to stays in use.
pub fn command_menu_open(s: &App) -> bool {
    s.view == View::Agent && !s.chat_actions && !s.menu_entries().is_empty()
}

pub fn layers(s: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    if s.view == View::Agent && !s.chat_actions {
        if let Some(menu) = command_menu(s, t) { layer.push(menu); }
    }
    diagram_viewer(s, t, k, layer);
    if s.chat_actions {
        layer.push(chat_actions_menu(s, t));
    }
    if let Some(f) = &s.save_playbook {
        save_playbook_dialog(s, t, k, f, layer);
    }
    if let Some(sh) = &s.share {
        share_dialog(t, k, sh, layer);
    }
    if s.followups_open {
        followups_dialog(s, t, k, layer);
    }
    if let Some(u) = &s.undo {
        undo_dialog(t, k, u, layer);
    }
}

/// Confirms undoing the chat from one of the person's messages.
fn undo_dialog(t: &Theme, k: &Kit, u: &crate::state::UndoTurn, layer: &mut Vec<El>) {
    let undo = crate::ui::widgets::button(t, "undo-confirm", if u.busy { "Undoing…" } else { "Undo" }, crate::ui::widgets::Variant::Primary);
    let undo = if u.busy { undo.opacity(0.5).cursor(Cursor::Default) } else { undo.on_press(|s: &mut App| s.confirm_undo()) };
    let quoted: String = u.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
    let mut body = col()
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(10.0)
        .child(label(format!("«{quoted}» and everything after it leave this chat. The message comes back to the box so you can change it and send it again."), type_::SM_13, t.foreground).wrap())
        .child(label("Changes, proposals and drafts those turns saved that you haven't decided are withdrawn. Pieces they wrote go back to how they were, unless someone edited them since. Helpers they started stop.", type_::SM_13, t.muted_foreground).wrap())
        .child(label("Anything you already approved or published stays as it is. Research and notes the agent saved stay too.", type_::SM_13, t.muted_foreground).wrap());
    if let Some(e) = &u.error {
        body = body.child(label(e.clone(), type_::XS, t.wrong).wrap().live_region(LiveRegion::Polite));
    }
    body = body.child(
        row()
            .w_full()
            .gap(8.0)
            .child(el().grow(1.0))
            .child(crate::ui::widgets::button(t, "undo-cancel", "Cancel", crate::ui::widgets::Variant::Outline).on_press(|s: &mut App| s.undo = None))
            .child(undo),
    );
    Dialog::new("undo-turn", "Undo from here")
        .description("Take the chat back to before this message.")
        .width(460.0)
        .fit()
        .open(true)
        .child(body)
        .on_close(|s: &mut App| {
            if s.undo.as_ref().is_some_and(|u| !u.busy) {
                s.undo = None;
            }
        })
        .build(k, layer);
}

/// Quick actions aligned with the message box.
fn chat_actions_menu(s: &App, t: &Theme) -> El {
    let item = |key: &str, name: &str, icon: &'static rune::Icon| {
        let hovered = s.row_hover.as_deref() == Some(key);
        let r = row().key(key.to_string()).w_full().h(36.0).px(10.0).gap(10.0).center_y().radius(6.0)
            .role("menuitem").label(name.to_string()).focusable(true).cursor(Cursor::Pointer)
            .on_hover_change(super::widgets::track_hover(key.to_string()))
            .child(ico(icon, 16.0, t.foreground))
            .child(label(name, type_::XS_MEDIUM, t.foreground).grow(1.0).min_w(0.0).truncate());
        super::widgets::highlight(t, r, hovered, false)
    };
    let width = s.composer_widths[(s.composer_slot == ComposerSlot::Side) as usize];
    let mut menu = col().key("chat-actions-menu").w(width.max(1.0)).min_h(0.0).padding(4.0)
        .radius(10.0).fill(t.popover).border(1.0, t.border).role("menu").label("Chat actions").focus_group()
        .child(item("chat-action-attach", "Attach", &icons::PAPERCLIP)
            .on_press_tx(|s: &mut App, tx| s.attach(tx)))
        .child(item("chat-action-connect", "Connect", &icons::NAV_CHANNELS)
            .on_press(|s: &mut App| s.open_channel_connections()))
        .child(item("chat-action-plan", "Plan", &icons::TARGET)
            .on_press_tx(|s: &mut App, tx| {
                s.prepare_composer_command("plan");
                tx.focus(&s.composer_slot.key("composer-input"), false);
            }));
    if !s.general && s.active.is_some() {
        let title = if s.brief_schedule.saving { "Saving weekly brief…" }
            else if s.brief_schedule_here() { "Turn off weekly brief" } else { "Weekly brief" };
        menu = menu.child(item("chat-action-weekly-brief", title, &icons::CALENDAR_CLOCK)
            .help(s.brief_schedule.error.clone().unwrap_or_else(|| if s.brief_schedule_here() {
                "Turn off weekly briefs for this chat. You can also change this per business in Settings → Agent.".into()
            } else {
                "Enable weekly briefs for this chat, or set each business in Settings → Agent.".into()
            }))
            .disabled(s.brief_schedule.saving || !matches!(s.turn, Turn::Idle) || matches!(s.brief_schedule.value, Load::Loading))
            .on_press(|s: &mut App| s.toggle_brief_schedule()));
    }
    let menu = menu
        .anchored_fit(s.composer_slot.key("composer"), Side::Top, Align::Start, 12.0)
        .focus_return(s.composer_slot.key("chat-actions-trigger"))
        .modal(true, |s: &mut App| s.chat_actions = false);
    shadows(menu, &t.control_shadow)
}

/// "Follow-ups", "Follow-ups on" or "Follow-ups elsewhere", by the model picker.
/// Only on a person's own chat, not a helper session.
fn followups_trigger(s: &App, t: &Theme, slot: ComposerSlot) -> Option<El> {
    if s.general {
        return None;
    }
    let chat = s.chat_id.as_deref()?;
    let conv = s.conversation.ready().filter(|c| c.id == chat)?;
    if conv.session.as_ref().is_some_and(|i| i.parent_session_id.is_some()) {
        return None;
    }
    let state = match s.followups.ready().map(|f| f.location(chat)) {
        Some(crate::followups::Location::Here) => " on",
        Some(crate::followups::Location::Elsewhere) => " elsewhere",
        _ => "",
    };
    Some(
        row()
            .key(slot.key("followups-trigger"))
            .gap(5.0)
            .center_y()
            .role("button")
            .label("Manage automatic follow-ups")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut App| s.open_followups())
            .hover_group()
            .child(ico(&icons::CALENDAR_CLOCK, 14.0, t.muted_foreground).group_color(t.foreground))
            .child(label(format!("Follow-ups{state}"), type_::XS, t.muted_foreground).group_color(t.foreground)),
    )
}

fn followups_dialog(s: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    use crate::followups::{Location, Policy};
    use crate::ui::widgets::{Variant, button};
    let chat = s.chat_id.clone().unwrap_or_default();
    let busy = s.followup_saving;
    let chat_busy = matches!(s.turn, Turn::Working { .. });
    let mut body = col().w_full().px(16.0).pb(16.0).gap(14.0).child(
        label("Let the agent revisit saved investigations when a time or proposal decision is ready. This applies to your follow-ups for this business.", type_::SM_13, t.muted_foreground).wrap(),
    );
    let refresh = button(t, "followups-refresh", "Refresh status", Variant::Outline).on_press(|s: &mut App| {
        s.followup_error = None;
        s.refresh_followups();
    });
    match &s.followups {
        Load::Ready(f) => {
            let at = f.location(&chat);
            let mut status = col().w_full().gap(6.0).child(label(
                match at {
                    Location::Off => "Paused",
                    _ if f.automatic() => "On for this business",
                    Location::Here => "Enabled in this chat",
                    Location::Elsewhere => "Enabled in another chat",
                },
                type_::SM_MEDIUM,
                t.foreground,
            ));
            if let Policy::Configured { enabled: true, provider, model, conversation_id, .. } = &f.policy {
                status = if f.automatic() {
                    status.child(label("Turned on by OpenRecord. Each review uses whichever model is working at the time.", type_::SM_13, t.muted_foreground).wrap())
                } else {
                    status.child(row().gap(8.0).center_y().child(brands::mark(t, &crate::brands::model_brand(model, provider), 16.0)).child(label(model.clone(), type_::SM_13, t.muted_foreground)))
                };
                if at == Location::Elsewhere {
                    let id = conversation_id.clone();
                    status = status.child(label("Open the follow-up chat", type_::SM_13, t.foreground).key("followups-open-chat").role("link").cursor(Cursor::Pointer).on_press(move |s: &mut App| {
                        s.followups_open = false;
                        s.open_session(&id);
                    }));
                }
            }
            let l = &f.limits;
            status = status
                .child(label(format!("At most {} review every 24 hours, with {} model steps, {} stored-record reads and a {}-minute limit.", l.wake_ups_per24_hours, l.model_steps, l.tool_calls, l.timeout_seconds / 60), type_::SM_13, t.muted_foreground).wrap())
                .child(label(if f.automatic() {
                    "Read-only. No publishing, ad-budget changes, contacting customers or starting other agents."
                } else {
                    "Read-only. No publishing, ad-budget changes, contacting customers or starting other agents. No provider fallback. The server and selected provider must be available."
                }, type_::SM_13, t.muted_foreground).wrap());
            body = body.child(status);
            if let Some(e) = &s.followup_error {
                body = body.child(label(e.clone(), type_::SM_13, t.wrong).wrap().live_region(LiveRegion::Polite));
            }
            let model = s.followup_model();
            let rule = |c: El| c.pt(14.0).border_sides([1.0, 0.0, 0.0, 0.0], t.border);
            if let Some(m) = &s.followup_confirm {
                let ok = !busy && !chat_busy;
                let allow = button(t, "followups-allow", if busy { "Allowing…" } else { "Allow follow-ups" }, Variant::Primary);
                body = body.child(rule(
                    col()
                        .w_full()
                        .gap(10.0)
                        .child(label(format!("Allow automatic reviews using {}?", m.label), type_::SM_MEDIUM, t.foreground).wrap())
                        .child(label(format!("Updates will be saved in this chat. {}You can pause them at any time.", if at == Location::Elsewhere { "This moves follow-ups from the other chat. " } else { "" }), type_::SM_13, t.muted_foreground).wrap())
                        .child(
                            row()
                                .w_full()
                                .gap(8.0)
                                .child(el().grow(1.0))
                                .child(button(t, "followups-cancel", "Cancel", Variant::Outline).on_press(|s: &mut App| s.followup_confirm = None))
                                .child(if ok { allow.on_press(|s: &mut App| s.allow_followups()) } else { allow.opacity(0.5).cursor(Cursor::Default) }),
                        ),
                ));
            } else {
                let mut bar = row().w_full().gap(8.0).center_y().child(refresh).child(el().grow(1.0));
                if matches!(f.policy, Policy::Configured { enabled: true, .. }) {
                    let pause = button(t, "followups-pause", if busy { "Pausing…" } else { "Pause follow-ups" }, Variant::Outline);
                    bar = bar.child(if busy { pause.opacity(0.5) } else { pause.on_press(|s: &mut App| s.pause_followups()) });
                }
                if at != Location::Here || model.as_ref().is_some_and(|m| !f.matches(m)) {
                    let name = match at {
                        Location::Elsewhere => "Move here",
                        Location::Here => "Change model",
                        Location::Off => "Enable follow-ups",
                    };
                    let ok = !busy && !chat_busy && model.is_some();
                    let b = button(t, "followups-enable", name, Variant::Primary);
                    bar = bar.child(if ok { b.on_press(|s: &mut App| s.confirm_followups()) } else { b.opacity(0.5).cursor(Cursor::Default) });
                }
                body = body.child(rule(bar));
                if model.is_none() && at != Location::Here {
                    body = body.child(label("Choose an available model in the composer to enable follow-ups.", type_::XS, t.muted_foreground).wrap());
                }
            }
            let mut reviews = col().w_full().gap(8.0).child(label("Recent reviews", type_::SM_MEDIUM, t.foreground));
            if f.wakes.is_empty() {
                reviews = reviews.child(label("No automatic reviews yet. Saving a waiting condition does not mean a review has run.", type_::SM_13, t.muted_foreground).wrap());
            }
            for w in &f.wakes {
                let id = w.conversation_id.clone();
                reviews = reviews.child(
                    row()
                        .key(format!("wake-{}", w.id))
                        .w_full()
                        .gap(8.0)
                        .items_start()
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(label(crate::followups::status_label(&w.status), type_::SM_13, t.foreground))
                                .child(label(w.started_at.as_deref().map(crate::format::date_time).unwrap_or_default(), type_::XS, t.muted_foreground)),
                        )
                        .child(label("Open chat", type_::XS_MEDIUM, t.foreground).role("link").cursor(Cursor::Pointer).on_press(move |s: &mut App| {
                            s.followups_open = false;
                            s.open_session(&id);
                        })),
                );
            }
            if f.wakes.iter().any(|w| w.status == "FAILED" || w.status == "INTERRUPTED") {
                reviews = reviews.child(label("Uncertain attempts aren't automatically retried. Open the chat to review what was saved before continuing manually.", type_::XS, t.muted_foreground).wrap());
            }
            body = body.child(rule(reviews));
        }
        Load::Failed(e) => {
            body = body.child(label(e.clone(), type_::SM_13, t.muted_foreground).wrap()).child(row().child(refresh));
        }
        _ => body = body.child(label("Loading follow-up settings…", type_::SM_13, t.muted_foreground)),
    }
    Dialog::new("followups", "Automatic follow-ups")
        .description("The agent can check back on its own.")
        .width(460.0)
        .fit()
        .open(true)
        .child(body)
        .on_close(|s: &mut App| {
            s.followups_open = false;
            s.followup_confirm = None;
        })
        .build(k, layer);
}

fn field(t: &Theme, input: El, h: f32) -> El {
    shadows(row().w_full().min_h(h).px(10.0).py(8.0).radius(8.0).items_start().fill(t.control).child(input), &t.control_shadow)
}

fn save_playbook_dialog(s: &App, t: &Theme, k: &Kit, f: &crate::state::SavePlaybook, layer: &mut Vec<El>) {
    let title = text_input(&f.title, type_::SM)
        .key("playbook-title")
        .placeholder("Title, for example Monthly SEO report", t.muted_foreground)
        .label("Playbook title")
        .w_full()
        .color(t.foreground)
        .on_edit(|s: &mut App| &mut s.save_playbook.as_mut().expect("dialog open").title);
    let slug = chat::slug(&f.title.text);
    let name = text_input(&f.name, type_::SM.mono())
        .key("playbook-name")
        .placeholder(if slug.is_empty() { "command".to_string() } else { slug }, t.muted_foreground)
        .label("Command")
        .w_full()
        .color(t.foreground)
        .on_edit(|s: &mut App| &mut s.save_playbook.as_mut().expect("dialog open").name);
    let prompt = text_input(&f.prompt, type_::SM)
        .key("playbook-prompt")
        .label("Playbook prompt")
        .w_full()
        .max_h(160.0)
        .color(t.foreground)
        .on_edit(|s: &mut App| &mut s.save_playbook.as_mut().expect("dialog open").prompt)
        .on_submit(|s: &mut App, _| {
            if let Some(f) = &mut s.save_playbook {
                f.prompt.insert("\n");
            }
        });
    let ready = !f.busy && !f.prompt.text.trim().is_empty() && !f.command().is_empty();
    let save = crate::ui::widgets::button(t, "playbook-save", if f.busy { "Saving…" } else { "Save playbook" }, crate::ui::widgets::Variant::Primary);
    let save = if ready { save.on_press(|s: &mut App| s.submit_playbook()) } else { save.opacity(0.5).cursor(Cursor::Default) };
    let mut body = col()
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(10.0)
        .child(label("Type the command in any business's chat to reuse it. {business} in the prompt becomes that business's name.", type_::SM_13, t.muted_foreground).wrap())
        .child(row().w_full().gap(8.0).center_y().child(field(t, title, 36.0).grow(1.0).min_w(0.0)).child(label("/", type_::SM, t.muted_foreground)).child(field(t, name, 36.0).w(230.0)))
        .child(field(t, prompt, 120.0));
    if let Some(e) = &f.error {
        body = body.child(label(e.clone(), type_::XS, t.wrong).wrap().live_region(LiveRegion::Polite));
    }
    body = body.child(row().w_full().child(el().grow(1.0)).child(save));
    let own: Vec<_> = s.playbooks.iter().filter(|p| !p.built_in).collect();
    if !own.is_empty() {
        let mut list = col().w_full().gap(2.0).pt(10.0).border_sides([1.0, 0.0, 0.0, 0.0], t.border).child(label("Your playbooks", type_::XS_MEDIUM, t.foreground));
        for p in own {
            let n = p.name.clone();
            list = list.child(
                row()
                    .key(format!("own-{}", p.name))
                    .w_full()
                    .h(28.0)
                    .gap(8.0)
                    .center_y()
                    .child(label(format!("/{}", p.name), type_::XS.mono(), t.foreground))
                    .child(label(p.title.clone(), type_::XS, t.muted_foreground).truncate().grow(1.0).min_w(0.0))
                    .child(label("Delete", type_::XS_MEDIUM, t.muted_foreground).key(format!("delete-{}", p.name)).role("button").cursor(Cursor::Pointer).on_press(move |s: &mut App| s.delete_playbook(&n))),
            );
        }
        body = body.child(list);
    }
    Dialog::new("save-playbook", "Save as playbook")
        .description("Reuse this request in any business by its command.")
        .width(520.0)
        .fit()
        .open(true)
        .child(body)
        .on_close(|s: &mut App| s.save_playbook = None)
        .build(k, layer);
}

fn share_dialog(t: &Theme, k: &Kit, sh: &crate::state::ShareChat, layer: &mut Vec<El>) {
    let mut body = col().w_full().px(16.0).pb(16.0).gap(12.0).child(
        label("Anyone with the link can read this conversation, including messages added later: your messages, the agent's replies and their sources. They can't reply, and never see the agent's reasoning, tool details or the contents of attached files.", type_::SM_13, t.muted_foreground).wrap(),
    );
    if let Some(link) = &sh.link {
        let l = link.clone();
        body = body.child(
            col()
                .w_full()
                .gap(4.0)
                .padding(8.0)
                .radius(8.0)
                .border(1.0, t.border)
                .border_dash(4.0, 3.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(label(link.clone(), type_::XS.mono(), t.foreground).truncate().grow(1.0).min_w(0.0).selectable(true))
                        .child(label("Copy", type_::XS_MEDIUM, t.foreground).key("share-copy").role("button").cursor(Cursor::Pointer).on_press_tx(move |s: &mut App, tx| {
                            tx.copy(l.clone());
                            s.notice = Some("Link copied".into());
                        })),
                )
                .child(label("Shown once. Revoke it below at any time.", type_::XS, t.muted_foreground)),
        );
    }
    let create = crate::ui::widgets::button(t, "share-create", if sh.busy { "Creating…" } else { "Create a link" }, crate::ui::widgets::Variant::Primary);
    body = body.child(row().child(if sh.busy { create.opacity(0.5) } else { create.on_press(|s: &mut App| s.create_share()) }));
    if let Some(e) = &sh.error {
        body = body.child(label(e.clone(), type_::XS, t.wrong).wrap());
    }
    match &sh.shares {
        Load::Ready(list) => {
            let active: Vec<_> = list.iter().filter(|x| x.active).collect();
            let mut c = col().w_full().border_sides([1.0, 0.0, 0.0, 0.0], t.border);
            if active.is_empty() {
                c = c.child(label("No active links.", type_::XS, t.muted_foreground).pt(10.0));
            }
            for x in active {
                let id = x.id.clone();
                let expires = x.expires_at.as_deref().map(crate::format::date).unwrap_or_default();
                let opened = x.last_viewed_at.as_deref().map(|v| format!("opened {}", crate::format::date_time(v))).unwrap_or_else(|| "not opened yet".into());
                c = c.child(
                    row()
                        .key(format!("share-{}", x.id))
                        .w_full()
                        .py(8.0)
                        .gap(8.0)
                        .center_y()
                        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                        .child(label(format!("Link ending {}, expires {expires}, {opened}", x.hint), type_::XS, t.foreground).wrap().grow(1.0).min_w(0.0))
                        .child(label("Revoke", type_::XS_MEDIUM, t.muted_foreground).key(format!("revoke-{}", x.id)).role("button").cursor(Cursor::Pointer).on_press(move |s: &mut App| s.revoke_share(&id))),
                );
            }
            body = body.child(c);
        }
        Load::Failed(e) => body = body.child(label(e.clone(), type_::XS, t.wrong).wrap()),
        _ => body = body.child(label("Loading links…", type_::XS, t.muted_foreground)),
    }
    Dialog::new("share-chat", "Share this chat")
        .description("A read-only link that lasts 14 days.")
        .width(520.0)
        .fit()
        .open(true)
        .child(body)
        .on_close(|s: &mut App| s.share = None)
        .build(k, layer);
}


#[cfg(test)]
mod model_label_tests {
    use super::{handover, model_name};
    use crate::api::Message;
    use crate::chat::{ContextUse, Inference, ModelOption};
    use crate::state::{App, Load};

    fn reply(provider: &str, model: &str, context: Option<ContextUse>) -> Message {
        let mut m = Message::user("x");
        m.role = "agent".into();
        m.inference = Some(Inference { provider: provider.into(), model: Some(model.into()) });
        m.context = context;
        m
    }

    fn app() -> App {
        let mut s = App::new();
        let option = |value: &str, name: &str, vendor: &str| ModelOption {
            value: value.into(), name: name.into(), provider: "x".into(), instance: None, brand: "x".into(), vendor: vendor.into(), efforts: vec![],
        };
        s.catalog = Load::Ready(vec![option("hosted", "Gemini 3 Flash", "gemini"), option("i1:claude-sonnet-5-5", "Claude Sonnet 5.5", "")]);
        s
    }

    #[test]
    fn names_models_as_the_picker_does_and_falls_back_to_the_id() {
        let s = app();
        assert_eq!(model_name(&s, "claude", "claude-sonnet-5-5"), "Claude Sonnet 5.5");
        assert_eq!(model_name(&s, "gemini", "gemini-3-flash"), "Gemini 3 Flash");
        assert_eq!(model_name(&s, "codex", "gpt-6.1-terra"), "gpt-6.1-terra");
    }

    #[test]
    fn a_switch_says_from_which_model_to_which_and_what_it_was_given() {
        let s = app();
        let user = Message::user("Next question");
        let whole = vec![reply("claude", "claude-sonnet-5-5", None), user.clone(), reply("gemini", "gemini-3-flash", None)];
        assert_eq!(handover(&s, &whole, 2).as_deref(), Some("Switched from Claude Sonnet 5.5 to Gemini 3 Flash. It was given the whole conversation so far."));
        // The same model again: no note.
        let same = vec![reply("claude", "claude-sonnet-5-5", None), user.clone(), reply("claude", "claude-sonnet-5-5", None)];
        assert_eq!(handover(&s, &same, 2), None);
        // A long chat: what went in full, summarized and left out.
        let squeezed = ContextUse { history_chars: 90, budget_chars: 100, verbatim: 6, compacted: 4, omitted: 2 };
        let long = vec![reply("claude", "claude-sonnet-5-5", None), user, reply("codex", "gpt-6.1-terra", Some(squeezed))];
        assert_eq!(handover(&s, &long, 2).as_deref(),
            Some("Switched from Claude Sonnet 5.5 to gpt-6.1-terra. It was given the conversation: 6 recent messages in full, 4 older summarized, 2 left out to fit."));
    }
}
