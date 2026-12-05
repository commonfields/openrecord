//! Requests off the UI thread. Each request runs on its own short-lived
//! thread with a clone of the client and lands as a `Reply` that `poll`
//! applies on the UI thread. The waker brings the window back to `poll`, so
//! an idle window stays idle.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::api::{
    ApiError, ApiResult, Business, Campaign, Channel, ChatSummary, Client, Conversation, Decision, Issue, Overview,
};

#[derive(Clone, Copy)]
pub enum PublicationAction { Test, Inquiries, Withdraw }
pub enum PublicationResult { Test(String), Inquiries(String), Withdrawn, Reported }

pub enum Reply {
    Restored(ApiResult<()>),
    SignedIn(ApiResult<()>),
    SignedOut,
    Businesses(ApiResult<Vec<Business>>),
    /// The AI search page for a business, and a run of its tracked questions starting.
    AiSearch(String, ApiResult<crate::ai_search::AiSearch>),
    Prospects(String,u64,ApiResult<crate::prospects::Workspace>),
    ProspectAction(String,ApiResult<serde_json::Value>),
    Ugc(String, ApiResult<crate::ugc::UgcResearch>),
    UgcCover(String, String, Option<(u32, u32, Vec<u8>)>),
    UgcPost(String, u64, ApiResult<crate::ugc::PostDetail>),
    UgcBrands(String, u64, ApiResult<crate::ugc::BrandPage>),
    UgcCatalog(String, u64, ApiResult<crate::ugc::CatalogPage>),
    UgcCreators(String, u64, ApiResult<crate::ugc::CreatorPage>),
    UgcSaved(String, String, ApiResult<crate::ugc::Saved>),
    AiSearchStarted(String, ApiResult<()>),
    /// A business's logo as RGBA, or None when its site declares none that reads.
    Logo(String, Option<(u32, u32, Vec<u8>)>),
    ArchivedBusinesses(ApiResult<Vec<Business>>),
    /// A line for the notice strip.
    Notice(String),
    Chats(ApiResult<Vec<ChatSummary>>),
    Branched(String, ApiResult<crate::api::Conversation>),
    /// A chat undone from one of the person's messages: the business, that message's text, and the result.
    RolledBack(String, String, ApiResult<(crate::api::Conversation, crate::api::Rollback)>),
    Decisions(ApiResult<Vec<Decision>>),
    Overview(String, ApiResult<Overview>),
    Issues(String, ApiResult<Vec<Issue>>),
    /// A business's approved facts, for "Find…".
    Facts(String, ApiResult<Vec<crate::api::Fact>>),
    Channels(String, ApiResult<Vec<Channel>>),
    Campaigns(String, ApiResult<Vec<Campaign>>),
    /// A business's content calendar for the week starting at the given local Monday.
    Calendar(String, i64, ApiResult<crate::api::Calendar>),
    /// "Approve the week": how many were approved and skipped.
    PlannedApproved(String, ApiResult<(usize, usize)>),
    CampaignTimeline(String, String, crate::api::CampaignTimeline),
    CampaignResults(String, String, crate::api::CampaignResults),
    CampaignRuns(String, String, ApiResult<Vec<crate::api::CampaignRun>>),
    CampaignPublication(String, String, ApiResult<PublicationResult>),
    CampaignSaved { business: String, id: String, result: ApiResult<Campaign> },
    BriefSuggested { business: String, id: String, result: ApiResult<serde_json::Value> },
    Conversation(String, ApiResult<Option<Conversation>>),
    /// A turn was accepted: the conversation it belongs to (new or existing).
    TurnQueued { business: String, conversation: String, request: String },
    /// New entries in the journal of the run answering a request (empty: still running).
    Progress { request: String, events: Vec<crate::chat::RunEvent> },
    /// The models the composer offers.
    Catalog(ApiResult<Vec<crate::chat::ModelOption>>),
    ArchivedChats(ApiResult<Vec<ChatSummary>>),
    Identity(ApiResult<crate::settings::Identity>),
    Memory(String, ApiResult<Vec<crate::settings::Note>>),
    ResearchSpend(String, ApiResult<crate::settings::ResearchSpend>),
    /// A saved limit: the business, and the result.
    ResearchBudgetSaved(String, ApiResult<crate::settings::ResearchBudget>),
    Providers(ApiResult<crate::settings::Catalog>),
    Pairing(ApiResult<crate::settings::Pairing>),
    /// A settings change failed; what to tell the person.
    SettingFailed(String),
    /// A chat was archived (`true`) or restored.
    Archived { archived: bool, result: ApiResult<()> },
    /// A turn finished (or failed) in this conversation; `request` once the API accepted it.
    TurnDone { business: String, conversation: String, request: Option<String>, result: ApiResult<()> },
    /// A turn already under way in this conversation, started elsewhere or
    /// before the app last quit; it is followed until it settles.
    TurnResumed { business: String, conversation: String, request: String, message: String },
    /// Stop was pressed but the API did not take it.
    CancelFailed,
    /// A note sent to a running request: its id, or the error that refused it.
    NoteSent { local: u64, result: ApiResult<String> },
    /// A chat's queue on the server, after a look or a change; `started` when
    /// the change started a turn (an idle chat, resume, or send now).
    Queue { conversation: String, result: ApiResult<crate::chat::ServerQueue>, started: bool },
    /// A decision was approved (`true`) or declined, or the call failed.
    Decided { key: String, approved: bool, result: ApiResult<()> },
    /// The models a re-check can run on.
    Models(ApiResult<Vec<String>>),
    /// One AI answer's claim opened for review (`true`: facts and actions loaded too).
    Answer(String, String, ApiResult<(crate::api::AnswerDetail, bool)>),
    /// A verdict was recorded on a claim (or the call failed).
    Judged { claim: String, verdict: String, result: ApiResult<()> },
    /// An action was recorded for a claim (or the call failed).
    ActionRecorded { claim: String, result: ApiResult<()> },
    Rechecked { claim: String, result: ApiResult<()> },
    /// A business's agent proposals, for the work pane.
    Proposals(String, ApiResult<Vec<crate::api::Proposal>>),
    /// A helper session opened beside the conversation.
    Helper(String, ApiResult<Option<crate::api::Conversation>>),
    /// A panel thread's turn was accepted, ended, or its conversation loaded (`panel_thread`).
    PanelQueued { key: String, conversation: String, request: String },
    PanelDone { key: String, business: String, conversation: String, result: ApiResult<()> },
    PanelConversation(String, ApiResult<Option<crate::api::Conversation>>),
    /// The account's client records, for "Start a new chat".
    Clients(ApiResult<Vec<(String, String)>>),
    /// The "/" menu's playbooks for a business.
    Playbooks(Option<String>, ApiResult<Vec<crate::chat::Playbook>>),
    /// A playbook was saved (`Some(name)`) or deleted, or the call failed.
    PlaybookChanged { saved: Option<String>, result: ApiResult<()> },
    /// A chat's read-only links, and a link just made (shown once).
    Shares { conversation: String, created: Option<ApiResult<String>>, list: ApiResult<Vec<crate::api::Share>> },
    /// An artifact's preview could not be opened; what to tell the person.
    ChannelDetail { generation: u64, result: ApiResult<crate::channel_setup::Detail> },
    ChannelAction { generation: u64, result: ApiResult<crate::channel_setup::Outcome> },
    /// A connection made from a chat card: a saved key, or the sign-in page to open.
    CardConnect { key: String, channel: String, result: ApiResult<crate::channel_setup::Outcome> },
    Artifact { business: String, id: String, version: Option<u32>, result: ApiResult<crate::artifacts::Artifact> },
    Diff { business: String, id: String, result: ApiResult<(u32, u32, Vec<crate::changes::Line>)> },
    /// A business's follow-up policy (read, or as a change left it).
    Followups { business: String, changed: bool, result: ApiResult<crate::followups::Followups> },
    BriefSchedule { business: String, generation: u64, changed: bool, result: ApiResult<Option<crate::brief_schedule::Schedule>> },
    BriefScheduleControl { business: String, generation: u64, origin: Option<String>, result: ApiResult<crate::brief_schedule::Control> },
    /// The Overview's data for a business over a number of days.
    Insights(String, u32, ApiResult<crate::insights::Insights>),
    /// A business's AI-answer numbers, for its trend line in the picker.
    Trend { business: String, days: u32, result: ApiResult<crate::insights::Analytics> },
    /// The newest desktop release past this build, if any.
    UpdateChecked(Result<Option<crate::update::Release>, String>),
    /// An update was installed (the app restarts), or why it was not.
    UpdateInstalled(Result<(), String>),
    /// A business setup started (its id), or why not.
    SetupStarted(ApiResult<String>),
    /// A campaign was saved (the server's copy), or why not.
    /// The Channels page's account statuses for a business.
    ChannelStatus(String, ApiResult<crate::channel_status::Status>),
    /// The account's usage over a number of days.
    Usage(u32, ApiResult<crate::account::Usage>),
    /// Every business with its overview and 30 days of answers.
    Portfolio(ApiResult<Vec<crate::account::Portfolio>>),
    /// The account's clients with their marketing progress.
    ClientRows(ApiResult<Vec<crate::account::ClientRow>>),
}

/// A change to the agent's provider connections.
pub enum ProviderChange {
    Enable(String, bool),
    Refresh(String),
    Model(String, String, bool),
    Revoke(String),
    StartLocal,
}

pub struct Net {
    client: Option<Client>,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    waker: Option<rune::Waker>,
}

impl Net {
    pub fn brief_schedule_control(&self, business: String, generation: u64, origin: Option<String>, enabled: bool, selection: Option<serde_json::Value>) {
        self.spawn(move |client, send| {
            let result = (|| {
                let conversation = match origin.as_deref() {
                    Some(id) => client.conversation(&business, Some(id))?.ok_or(crate::api::ApiError::Decode("Conversation missing".into()))?,
                    None => client.new_conversation(&business, &crate::api::uuid())?,
                };
                client.change_brief_schedule(&business, enabled, conversation, selection)
            })();
            let following = result.as_ref().ok().map(|control| (control.request.clone(), control.conversation.id.clone()));
            send(Reply::BriefScheduleControl { business: business.clone(), generation, origin, result });
            if let Some((request, conversation)) = following {
                let result = follow(client, &request, &send);
                send(Reply::TurnDone { business, conversation, request: Some(request), result });
            }
        });
    }
    pub fn brief_schedule(&self, business: String, generation: u64, enabled: Option<bool>) {
        self.spawn(move |client, send| {
            let result = client.brief_schedule(&business, enabled);
            send(Reply::BriefSchedule { business, generation, changed: enabled.is_some(), result });
        });
    }
    /// A worker against `base`. `None` makes a worker that never sends,
    /// for headless scenes drawn from fixture data.
    pub fn new(base: Option<String>) -> Net {
        let (tx, rx) = channel();
        Net { client: base.map(Client::new), tx, rx, waker: None }
    }

    /// Points the worker at another server. The saved session belonged to the
    /// old one and is dropped first, so its cookie is never sent to the new one.
    pub fn rebase(&mut self, base: String) {
        if self.client.is_some() {
            crate::api::forget_saved_session();
            self.client = Some(Client::new(base));
        }
    }

    /// Whether this worker sends at all (headless scenes have no client).
    pub fn live(&self) -> bool {
        self.client.is_some()
    }

    pub fn has_session(&self) -> bool {
        self.client.as_ref().is_some_and(Client::has_session)
    }

    pub fn set_waker(&mut self, waker: rune::Waker) {
        self.waker = Some(waker);
    }

    pub fn take(&self) -> Vec<Reply> {
        self.rx.try_iter().collect()
    }

    fn spawn(&self, work: impl FnOnce(&Client, &dyn Fn(Reply)) + Send + 'static) {
        let Some(client) = self.client.clone() else { return };
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let send = |r: Reply| {
                let _ = tx.send(r);
                if let Some(w) = &waker {
                    w();
                }
            };
            work(&client, &send);
        });
    }

    pub fn restore(&self) {
        self.spawn(|c, send| send(Reply::Restored(c.me())));
    }

    pub fn signin(&self, email: String, password: String) {
        self.spawn(move |c, send| send(Reply::SignedIn(c.signin(&email, &password))));
    }

    pub fn signout(&self) {
        self.spawn(|c, send| {
            let _ = c.signout();
            send(Reply::SignedOut);
        });
    }

    /// Everything the shell shows for the account: businesses, chats and the
    /// decisions waiting on the person.
    /// Archives or restores a business, then reloads both lists.
    pub fn archive_business(&self, id: String, archived: bool) {
        self.spawn(move |c, send| {
            send(Reply::Notice(match c.set_business_archived(&id, archived) {
                Ok(()) if archived => "Archived. Nothing was deleted; restore it from Archived in this menu.".into(),
                Ok(()) => "Restored.".into(),
                Err(e) => format!("Couldn't change that business: {}", e.message()),
            }));
            send(Reply::Businesses(c.businesses()));
            send(Reply::ArchivedBusinesses(c.archived_businesses()));
        });
    }

    pub fn archived_businesses(&self) {
        self.spawn(|c, send| send(Reply::ArchivedBusinesses(c.archived_businesses())));
    }

    pub fn workspace(&self) {
        self.spawn(|c, send| {
            send(Reply::Businesses(c.businesses()));
            send(Reply::Chats(c.chats()));
            send(Reply::Decisions(c.decisions()));
        });
    }

    /// Undoes a chat from message `from`, then refreshes the inbox and history,
    /// since cards it withdrew leave the inbox too.
    pub fn rollback(&self, business: String, conversation: String, from: usize, revision: i64, request: String, text: String) {
        self.spawn(move |c, send| {
            let r = c.rollback_conversation(&business, &conversation, from, revision, &request);
            send(Reply::RolledBack(business, text, r));
            send(Reply::Decisions(c.decisions()));
            send(Reply::Chats(c.chats()));
        });
    }

    /// Branches a chat at one of its messages into a new chat.
    pub fn branch(&self, business: String, from: String, through: usize) {
        self.spawn(move |c, send| {
            let r = c.branch_conversation(&business, &crate::api::uuid(), &from, through);
            send(Reply::Branched(business, r));
            send(Reply::Chats(c.chats()));
        });
    }

    pub fn chats(&self) {
        self.spawn(|c, send| send(Reply::Chats(c.chats())));
    }

    /// The owner's own report that an email or post went out; OpenRecord did not send it.
    pub fn campaign_handoff(&self, business: String, campaign: String, task: String, status: &'static str) {
        self.spawn(move |client, send| {
            let result = client.post::<serde_json::Value>(&format!("/api/businesses/{}/campaign-handoffs", crate::api::enc(&business)), serde_json::json!({ "campaignId": campaign, "taskId": task, "status": status }))
                .map(|_| PublicationResult::Reported);
            send(Reply::CampaignPublication(business, String::new(), result));
        });
    }
    pub fn campaign_publication(&self, business: String, publication: String, action: PublicationAction) {
        self.spawn(move |client, send| {
            let path = format!("/api/businesses/{}/campaign-publications/{}", crate::api::enc(&business), crate::api::enc(&publication));
            let result = match action {
                PublicationAction::Test => client.post::<serde_json::Value>(&format!("{path}/test"), serde_json::json!({})).and_then(|v| {
                    v["testUrl"].as_str().map(str::to_string).map(PublicationResult::Test).ok_or_else(|| ApiError::Decode("missing prelaunch test URL".into()))
                }),
                PublicationAction::Inquiries => client.get::<serde_json::Value>(&format!("{path}/inquiries")).map(|v| {
                    let contacts = v["inquiries"].as_array().map(|rows| rows.iter().map(|r| {
                        let contact: serde_json::Value = serde_json::from_str(r["contact"].as_str().unwrap_or("{}")).unwrap_or(serde_json::Value::Null);
                        format!("{}\n{}", contact["email"].as_str().unwrap_or("Contact unavailable"), contact["message"].as_str().unwrap_or(""))
                    }).collect::<Vec<_>>().join("\n\n")).unwrap_or_default();
                    PublicationResult::Inquiries(if contacts.is_empty() { "No retained inquiries. Test inquiries are excluded; contact details expire after 30 days.".into() } else { contacts })
                }),
                PublicationAction::Withdraw => client.post::<serde_json::Value>(&format!("{path}/withdraw"), serde_json::json!({})).map(|_| PublicationResult::Withdrawn),
            };
            send(Reply::CampaignPublication(business, publication, result));
        });
    }

    pub fn decisions(&self) {
        self.spawn(|c, send| send(Reply::Decisions(c.decisions())));
    }

    pub fn decide(&self, d: Decision, approve: bool, model: Option<String>, reason: Option<String>) {
        self.spawn(move |c, send| {
            let result = c.decide(&d, approve, model.as_deref(), reason.as_deref());
            send(Reply::Decided { key: d.key.clone(), approved: approve, result });
        });
    }

    pub fn insights(&self, business: String, days: u32) {
        self.spawn(move |c, send| {
            let r = c.insights(&business, days);
            send(Reply::Insights(business, days, r));
        });
    }

    pub fn trend(&self, business: String, days: u32) {
        self.spawn(move |c, send| {
            let result = c.ai_analytics(&business, days);
            send(Reply::Trend { business, days, result });
        });
    }

    /// Looks for a newer desktop release (not in headless scenes, which have no client).
    pub fn check_update(&self) {
        self.spawn(|_c, send| send(Reply::UpdateChecked(crate::update::check())));
    }

    /// Downloads and installs `r` in place of the running app.
    pub fn install_update(&self, r: crate::update::Release) {
        self.spawn(move |_c, send| send(Reply::UpdateInstalled(crate::update::install(&r))));
    }

    pub fn models(&self) {
        self.spawn(|c, send| send(Reply::Models(c.models())));
    }

    pub fn overview(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.overview(&business);
            send(Reply::Overview(business, r));
        });
    }

    pub fn issues(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.issues(&business);
            send(Reply::Issues(business, r));
        });
    }

    pub fn facts(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.facts(&business);
            send(Reply::Facts(business, r));
        });
    }

    pub fn answer(&self, business: String, claim: String) {
        self.spawn(move |c, send| {
            let r = c.answer(&business, &claim);
            send(Reply::Answer(business, claim, r));
        });
    }

    /// Records a verdict, then reloads the claim list and the counts.
    pub fn judge(&self, business: String, claim: String, verdict: String, facts: Vec<String>, notes: Option<String>) {
        self.spawn(move |c, send| {
            let result = c.judge(&claim, &verdict, &facts, notes.as_deref());
            let ok = result.is_ok();
            send(Reply::Judged { claim: claim.clone(), verdict, result });
            if ok {
                send(Reply::Issues(business.clone(), c.issues(&business)));
                send(Reply::Overview(business.clone(), c.overview(&business)));
            }
        });
    }

    pub fn recheck(&self, business: String, claim: String, intervention: Option<String>) {
        self.spawn(move |c, send| {
            let result = c.recheck(&business, &claim, intervention.as_deref());
            let ok = result.is_ok();
            send(Reply::Rechecked { claim: claim.clone(), result });
            if ok {
                send(Reply::Answer(business.clone(), claim.clone(), c.answer(&business, &claim)));
            }
        });
    }

    pub fn record_action(&self, business: String, claim: String, kind: String, target: String, notes: Option<String>) {
        self.spawn(move |c, send| {
            let result = c.record_action(&business, &claim, &kind, &target, notes.as_deref());
            send(Reply::ActionRecorded { claim, result });
        });
    }

    pub fn proposals(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.proposals(&business);
            send(Reply::Proposals(business, r));
        });
    }

    pub fn helper(&self, business: String, id: String) {
        self.spawn(move |c, send| {
            let r = c.conversation(&business, Some(&id));
            send(Reply::Helper(id, r));
        });
    }

    /// While a new business's website is read: once it is, the list comes
    /// again, with the name the site gives itself and its icon.
    pub fn await_site_read(&self, business: String) {
        self.spawn(move |c, send| {
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_secs(3));
                let status = c.get::<serde_json::Value>(&format!("/api/businesses/{}/setup", crate::api::enc(&business)));
                let read = match &status {
                    Ok(v) => !matches!(v.pointer("/setup/discovery/status").and_then(serde_json::Value::as_str), Some("QUEUED" | "FETCHING")),
                    Err(_) => true,
                };
                if read {
                    send(Reply::Businesses(c.businesses()));
                    return;
                }
            }
        });
    }

    /// Reads a business's logo from its own website.
    pub fn logo(&self, business: String, urls: Vec<String>) {
        self.spawn(move |_c, send| send(Reply::Logo(business, crate::logos::fetch(&urls))));
    }

    pub fn start_setup(&self, website: String, goal: String, engagement: Option<&'static str>) {
        self.spawn(move |c, send| send(Reply::SetupStarted(c.start_setup(&website, &goal, engagement))));
    }

    pub fn ugc_cover(&self, business: String, url: String) {
        self.spawn(move |_c, send| {
            let pixels = crate::ugc::fetch_cover(&url);
            send(Reply::UgcCover(business, url, pixels))
        });
    }

    pub fn prospects(&self,business:String,generation:u64,list:Option<String>,offset:usize) { self.spawn(move|c,send|{let r=c.prospects(&business,list.as_deref(),offset);send(Reply::Prospects(business,generation,r));}); }
    pub fn prospect_action(&self,business:String,action:String,body:serde_json::Value) { self.spawn(move|c,send|{let r=c.prospect_action(&business,&action,body);send(Reply::ProspectAction(business,r));}); }

    pub fn ugc_post(&self, business: String, generation: u64, slug: String) {
        self.spawn(move |c, send| { let result = c.ugc_post(&business, &slug); send(Reply::UgcPost(business, generation, result)); });
    }
    pub fn ugc_save(&self, business: String, slug: String) {
        self.spawn(move |c, send| { let result = c.ugc_save(&business, &slug); send(Reply::UgcSaved(business, slug, result)); });
    }
    pub fn ugc_brands(&self, business: String, generation: u64, query: String) {
        self.spawn(move |c, send| { let result = c.ugc_brands(&business, &query); send(Reply::UgcBrands(business, generation, result)); });
    }
    pub fn ugc_creators(&self, business: String, generation: u64, query: String, offset: usize) {
        self.spawn(move |c, send| { let result = c.ugc_creators(&business, &query, offset); send(Reply::UgcCreators(business, generation, result)); });
    }

    /// One page of the library. While the library is still answering a new
    /// filter for the first time, it asks again every three seconds, for up to
    /// two minutes, and only then reports the page.
    pub fn ugc_catalog(&self, business: String, generation: u64, query: crate::ugc::CatalogQuery, refresh: bool) {
        self.spawn(move |c, send| {
            let mut result = c.ugc_catalog(&business, &query, refresh);
            for _ in 0..40 {
                if !matches!(&result, Ok(page) if page.pending) { break; }
                std::thread::sleep(std::time::Duration::from_secs(3));
                result = c.ugc_catalog(&business, &query, false);
            }
            send(Reply::UgcCatalog(business, generation, result));
        });
    }

    pub fn ugc(&self, business: String) {
        self.spawn(move |c, send| {
            let result = c.ugc(&business);
            send(Reply::Ugc(business, result));
        });
    }

    pub fn ai_search(&self, business: String, days: u32) {
        self.spawn(move |c, send| {
            let r = c.ai_search(&business, days);
            send(Reply::AiSearch(business, r));
        });
    }

    pub fn ai_search_run(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.ai_search_run(&business);
            send(Reply::AiSearchStarted(business, r));
        });
    }

    pub fn channel_status(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.channel_status(&business);
            send(Reply::ChannelStatus(business, r));
        });
    }

    pub fn usage(&self, days: u32) {
        self.spawn(move |c, send| send(Reply::Usage(days, c.usage(days))));
    }

    pub fn portfolio(&self, businesses: Vec<(String, String)>) {
        self.spawn(move |c, send| send(Reply::Portfolio(c.portfolio(&businesses))));
    }

    pub fn client_rows(&self) {
        self.spawn(|c, send| send(Reply::ClientRows(c.client_rows())));
    }

    pub fn clients(&self) {
        self.spawn(|c, send| send(Reply::Clients(c.clients())));
    }

    pub fn playbooks(&self, business: Option<String>) {
        self.spawn(move |c, send| {
            let r = c.playbooks(business.as_deref());
            send(Reply::Playbooks(business, r));
        });
    }

    /// Saves (`Some(title, prompt)`) or deletes a playbook, then reloads the list.
    pub fn change_playbook(&self, business: Option<String>, name: String, save: Option<(String, String)>) {
        self.spawn(move |c, send| {
            let result = c.change_playbook(&name, save.as_ref().map(|(t, p)| (t.as_str(), p.as_str())));
            send(Reply::PlaybookChanged { saved: save.is_some().then(|| name.clone()), result });
            send(Reply::Playbooks(business.clone(), c.playbooks(business.as_deref())));
        });
    }

    /// Reads a chat's links; `create` makes one first, `revoke` ends one first.
    pub fn shares(&self, business: String, conversation: String, create: bool, revoke: Option<String>) {
        self.spawn(move |c, send| {
            let created = create.then(|| c.create_share(&business, &conversation));
            if let Some(id) = &revoke {
                if let Err(e) = c.revoke_share(&business, &conversation, id) {
                    send(Reply::Shares { conversation: conversation.clone(), created: Some(Err(e)), list: c.shares(&business, &conversation) });
                    return;
                }
            }
            let list = c.shares(&business, &conversation);
            send(Reply::Shares { conversation, created, list });
        });
    }

    pub fn channel_detail(&self, generation: u64, business: String, kind: crate::channel_setup::Kind) {
        self.spawn(move |c, send| send(Reply::ChannelDetail { generation, result: c.channel_detail(&business, kind) }));
    }
    pub fn channel_action(&self, generation: u64, business: String, kind: crate::channel_setup::Kind, action: crate::channel_setup::Action) {
        self.spawn(move |c, send| send(Reply::ChannelAction { generation, result: c.channel_action(&business, kind, action) }));
    }
    pub fn card_connect(&self, key: String, channel: String, business: String, kind: crate::channel_setup::Kind, action: crate::channel_setup::Action) {
        self.spawn(move |c, send| send(Reply::CardConnect { key, channel, result: c.channel_action(&business, kind, action) }));
    }
    pub fn artifact(&self, business: String, id: String, version: Option<u32>) {
        self.spawn(move |c, send| {
            let result = c.artifact(&business, &id, version);
            send(Reply::Artifact { business, id, version, result });
        });
    }

    pub fn artifact_diff(&self, business: String, id: String) {
        self.spawn(move |c, send| {
            let result = c.artifact_diff(&business, &id);
            send(Reply::Diff { business, id, result });
        });
    }

    pub fn followups(&self, business: String) {
        self.spawn(move |c, send| {
            let result = c.followups(&business);
            send(Reply::Followups { business, changed: false, result });
        });
    }

    /// Turns follow-ups on in a chat (`Some(conversation, grant, model)`) or pauses them.
    pub fn configure_followups(&self, business: String, enable: Option<(String, Option<String>, crate::followups::Model)>) {
        self.spawn(move |c, send| {
            let result = c.configure_followups(&business, enable.as_ref().map(|(conv, grant, m)| (conv.as_str(), grant.as_deref(), m)));
            send(Reply::Followups { business, changed: true, result });
        });
    }

    pub fn channels(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.channels(&business);
            send(Reply::Channels(business, r));
        });
    }

    pub fn save_campaign(&self, business: String, id: String, revision: i64, brief: serde_json::Value) {
        self.spawn(move |c, send| {
            let result = c.save_campaign(&business, &id, revision, brief);
            send(Reply::CampaignSaved { business, id, result });
        });
    }

    pub fn suggest_brief(&self, business: String, id: String, text: String, today: String, selection: Option<serde_json::Value>) {
        self.spawn(move |c, send| {
            let result = c.suggest_brief(&business, &text, &today, selection);
            send(Reply::BriefSuggested { business, id, result });
        });
    }

    pub fn campaign_runs(&self, business: String, campaign: String) {
        self.spawn(move |c, send| {
            let result = c.campaign_runs(&business, &campaign);
            // Best effort: an older server has no timeline, and the page draws the plan alone.
            let timeline = c.campaign_timeline(&business, &campaign).ok();
            if let Some(t) = timeline {
                send(Reply::CampaignTimeline(business.clone(), campaign.clone(), t));
            }
            // Best effort too: traffic from the campaign's links, when the server can read it.
            if let Ok(r) = c.campaign_results(&business, &campaign) {
                send(Reply::CampaignResults(business.clone(), campaign.clone(), r));
            }
            send(Reply::CampaignRuns(business, campaign, result));
        });
    }

    pub fn calendar(&self, business: String, start: i64) {
        self.spawn(move |c, send| {
            let r = c.calendar(&business, start);
            send(Reply::Calendar(business, start, r));
        });
    }

    pub fn approve_planned(&self, business: String, ids: Vec<String>) {
        self.spawn(move |c, send| {
            let r = c.approve_planned(&business, &ids);
            send(Reply::PlannedApproved(business, r));
        });
    }

    pub fn campaigns(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.campaigns(&business);
            send(Reply::Campaigns(business, r));
        });
    }

    /// Sends a turn into a panel's thread (`panel_thread`): the same sending and
    /// following as the main chat's, its replies marked for the panel.
    pub fn send_panel(&self, key: String, business: String, conversation: Option<(String, i64)>, out: crate::chat::Outgoing) {
        self.spawn(move |c, send| {
            let (conversation, revision) = match conversation {
                Some(pair) => pair,
                None => match c.new_conversation(&business, &crate::api::uuid()) {
                    Ok(conv) => (conv.id, conv.revision),
                    Err(e) => {
                        send(Reply::PanelDone { key, business, conversation: String::new(), result: Err(e) });
                        return;
                    }
                },
            };
            let request = crate::api::uuid();
            if let Err(e) = c.send(&business, &conversation, revision, &request, &out) {
                send(Reply::PanelDone { key, business, conversation, result: Err(e) });
                return;
            }
            send(Reply::PanelQueued { key: key.clone(), conversation: conversation.clone(), request: request.clone() });
            let result = follow(c, &request, &send);
            send(Reply::PanelDone { key, business, conversation, result });
        });
    }

    pub fn panel_conversation(&self, key: String, business: String, id: String) {
        self.spawn(move |c, send| send(Reply::PanelConversation(key, c.conversation(&business, Some(&id)))));
    }

    pub fn conversation(&self, business: String, id: String) {
        self.spawn(move |c, send| {
            let r = c.conversation(&business, Some(&id));
            send(Reply::Conversation(business, r));
        });
    }

    /// Opens a conversation as the web does on load: a turn still in flight
    /// (or one that failed since the chat last changed) is attached to and
    /// followed, never sent again; then the conversation loads.
    pub fn sync(&self, business: String, id: String) {
        self.spawn(move |c, send| {
            if let Ok(Some(p)) = c.pending_request(&id) {
                let request = p.request_id;
                send(Reply::TurnResumed { business: business.clone(), conversation: id.clone(), request: request.clone(), message: p.message.unwrap_or_default() });
                let result = follow(c, &request, &send);
                send(Reply::TurnDone { business, conversation: id, request: Some(request), result });
                return;
            }
            let r = c.conversation(&business, Some(&id));
            send(Reply::Conversation(business, r));
        });
    }

    /// Asks the API to stop a turn: the request itself once it is known
    /// (`cancelRequest`), otherwise whatever runs in the conversation.
    pub fn cancel(&self, business: String, conversation: String, request: Option<String>) {
        self.spawn(move |c, send| {
            let r = match &request {
                Some(id) => c.cancel_request(id),
                None => c.cancel(&business, &conversation),
            };
            if r.is_err() {
                send(Reply::CancelFailed);
            }
        });
    }

    // ---- The chat's queue on the server -------------------------------------

    pub fn queue(&self, conversation: String) {
        self.spawn(move |c, send| {
            let result = c.queue(&conversation);
            send(Reply::Queue { conversation, result, started: false });
        });
    }

    pub fn queue_add(&self, conversation: String, text: String, selection: Option<serde_json::Value>, style: Option<String>, helpers: Option<serde_json::Value>, first: bool) {
        self.spawn(move |c, send| {
            let r = c.queue_add(&conversation, &text, selection, style, helpers, first);
            send(queue_change(conversation, r));
        });
    }

    pub fn queue_edit(&self, conversation: String, item: String, text: String) {
        self.spawn(move |c, send| {
            let result = c.queue_edit(&item, &text);
            send(Reply::Queue { conversation, result, started: false });
        });
    }

    pub fn queue_move(&self, conversation: String, item: String, before: Option<String>) {
        self.spawn(move |c, send| {
            let result = c.queue_move(&item, before.as_deref());
            send(Reply::Queue { conversation, result, started: false });
        });
    }

    pub fn queue_remove(&self, conversation: String, item: String) {
        self.spawn(move |c, send| {
            let result = c.queue_remove(&item);
            send(Reply::Queue { conversation, result, started: false });
        });
    }

    pub fn queue_resume(&self, conversation: String) {
        self.spawn(move |c, send| {
            let r = c.queue_resume(&conversation);
            send(queue_change(conversation, r));
        });
    }

    pub fn queue_send_now(&self, conversation: String, item: String) {
        self.spawn(move |c, send| {
            let r = c.queue_send_now(&item);
            send(queue_change(conversation, r));
        });
    }

    pub fn note(&self, request: String, local: u64, text: String) {
        self.spawn(move |c, send| send(Reply::NoteSent { local, result: c.note(&request, &text) }));
    }

    pub fn identity(&self) {
        self.spawn(|c, send| send(Reply::Identity(c.identity())));
    }

    pub fn memory(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.memory(&business);
            send(Reply::Memory(business, r));
        });
    }

    pub fn research_spend(&self, business: String) {
        self.spawn(move |c, send| {
            let r = c.research_spend(&business);
            send(Reply::ResearchSpend(business, r));
        });
    }

    pub fn set_research_budget(&self, business: String, limit_micro: Option<i64>) {
        self.spawn(move |c, send| {
            let r = c.set_research_budget(&business, limit_micro);
            send(Reply::ResearchBudgetSaved(business, r));
        });
    }

    /// Adds (`Some(kind, text)`) or forgets (`None`, by id) a memory note, then reloads the notes.
    pub fn change_memory(&self, business: String, add: Option<(String, String)>, forget: Option<String>) {
        self.spawn(move |c, send| {
            let r = match (&add, &forget) {
                (Some((kind, text)), _) => c.remember(&business, kind, text),
                (_, Some(id)) => c.forget(&business, id),
                _ => Ok(()),
            };
            if r.is_err() {
                send(Reply::SettingFailed(if add.is_some() { "Couldn't save the note. Forget an old one if the memory is full." } else { "Couldn't forget the note. Try again." }.into()));
            }
            let list = c.memory(&business);
            send(Reply::Memory(business, list));
        });
    }

    pub fn providers(&self) {
        self.spawn(|c, send| send(Reply::Providers(c.providers())));
    }

    /// Changes a provider connection, then reloads the providers and the composer's models.
    pub fn change_provider(&self, change: ProviderChange) {
        self.spawn(move |c, send| {
            let (r, failed) = match &change {
                ProviderChange::Enable(i, on) => (c.set_provider_enabled(i, *on), "Couldn't save that. The provider state may have changed. Try again."),
                ProviderChange::Refresh(i) => (c.refresh_provider(i), "Couldn't request a refresh. Try again in a moment."),
                ProviderChange::Model(i, m, on) => (c.choose_provider_model(i, m, *on), "Couldn't change that model. Try again."),
                ProviderChange::Revoke(b) => (c.revoke_bridge(b), "Couldn't disconnect it. It may already be gone. Try again."),
                ProviderChange::StartLocal => match c.start_local_bridge() {
                    Ok(s) if s == "UNAVAILABLE" => (Ok(()), "The bridge program isn't available on this computer."),
                    Ok(s) if s == "DISABLED" => (Ok(()), "This server isn't running in local mode (OPENRECORD_LOCAL_BRIDGE)."),
                    Ok(_) => (Ok(()), ""),
                    Err(e) => (Err(e), "The bridge didn't start. Try again."),
                },
            };
            if r.is_err() || (matches!(change, ProviderChange::StartLocal) && !failed.is_empty()) {
                send(Reply::SettingFailed(failed.into()));
            }
            send(Reply::Providers(c.providers()));
            send(Reply::Catalog(c.catalog()));
        });
    }

    pub fn pair(&self, name: String) {
        self.spawn(move |c, send| send(Reply::Pairing(c.pair(&name))));
    }

    pub fn archived_chats(&self) {
        self.spawn(|c, send| send(Reply::ArchivedChats(c.archived_chats())));
    }

    pub fn archive(&self, conversation: String, archived: bool) {
        self.spawn(move |c, send| {
            let result = c.archive(&conversation, archived);
            send(Reply::Archived { archived, result });
            send(Reply::Chats(c.chats()));
            send(Reply::ArchivedChats(c.archived_chats()));
        });
    }

    pub fn catalog(&self) {
        self.spawn(|c, send| send(Reply::Catalog(c.catalog())));
    }

    /// Sends one message: makes the conversation first when there is none,
    /// queues the turn, then follows it until it settles, as the web
    /// client's `waitForAgentRequest` does.
    pub fn send(&self, business: String, conversation: Option<(String, i64)>, out: crate::chat::Outgoing) {
        self.spawn(move |c, send| {
            let (conversation, revision) = match conversation {
                Some(pair) => pair,
                None => match c.new_conversation(&business, &crate::api::uuid()) {
                    Ok(conv) => (conv.id, conv.revision),
                    Err(e) => {
                        send(Reply::TurnDone { business, conversation: String::new(), request: None, result: Err(e) });
                        return;
                    }
                },
            };
            let request = crate::api::uuid();
            if let Err(e) = c.send(&business, &conversation, revision, &request, &out) {
                send(Reply::TurnDone { business, conversation, request: None, result: Err(e) });
                return;
            }
            send(Reply::TurnQueued { business: business.clone(), conversation: conversation.clone(), request: request.clone() });
            let result = follow(c, &request, &send);
            send(Reply::TurnDone { business, conversation, request: Some(request), result });
        });
    }
}

fn queue_change(conversation: String, r: ApiResult<crate::chat::QueueChange>) -> Reply {
    match r {
        Ok(change) => Reply::Queue { conversation, started: change.started.is_some(), result: Ok(change.queue) },
        Err(e) => Reply::Queue { conversation, started: false, result: Err(e) },
    }
}

/// How one attempt at the event stream ended.
enum Stream {
    /// The request finished, well or badly.
    Done(ApiResult<()>),
    /// This server has no stream (an older one): ask again and again instead.
    Unsupported,
    /// The connection dropped; whether anything arrived on it first.
    Broken(bool),
}

/// Follows a turn until it settles. One held connection carries every step and
/// the answer as it is written; when the server has no stream, or it keeps
/// dropping, the turn is followed by asking, as before.
fn follow(c: &Client, request: &str, send: &dyn Fn(Reply)) -> ApiResult<()> {
    let started = Instant::now();
    let (mut seq, mut misses) = (0, 0);
    loop {
        match follow_stream(c, request, &mut seq, send) {
            Stream::Done(result) => return result,
            Stream::Unsupported => return follow_poll(c, request, seq, started, send),
            Stream::Broken(arrived) => {
                misses = if arrived { 0 } else { misses + 1 };
                if misses >= 3 {
                    return follow_poll(c, request, seq, started, send);
                }
                std::thread::sleep(Duration::from_millis(400));
            }
        }
    }
}

fn follow_stream(c: &Client, request: &str, seq: &mut i64, send: &dyn Fn(Reply)) -> Stream {
    use std::io::Read;
    let mut reader = match c.progress_stream(request, *seq) {
        Ok(r) => r,
        Err(e @ ApiError::Unauthorized) => return Stream::Done(Err(e)),
        Err(ApiError::Status(code, _)) if code < 500 => return Stream::Unsupported,
        Err(_) => return Stream::Broken(false),
    };
    let (mut buffer, mut chunk, mut arrived) = (String::new(), [0u8; 8192], false);
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let n = match reader.read(&mut chunk) {
            Ok(0) | Err(_) => return Stream::Broken(arrived),
            Ok(n) => n,
        };
        // A read can end inside a character: keep the tail until the rest arrives.
        pending.extend_from_slice(&chunk[..n]);
        let valid = match std::str::from_utf8(&pending) {
            Ok(_) => pending.len(),
            Err(e) => e.valid_up_to(),
        };
        buffer.push_str(std::str::from_utf8(&pending[..valid]).unwrap_or(""));
        pending.drain(..valid);
        let mut events = Vec::new();
        for (name, data) in crate::chat::sse_events(&mut buffer) {
            arrived = true;
            match name.as_str() {
                "run" => {
                    if let Ok(e) = serde_json::from_str::<crate::chat::RunEvent>(&data) {
                        *seq = (*seq).max(e.seq);
                        events.push(e);
                    }
                }
                "done" => {
                    if !events.is_empty() {
                        send(Reply::Progress { request: request.to_string(), events: std::mem::take(&mut events) });
                    }
                    let v: serde_json::Value = serde_json::from_str(&data).unwrap_or_default();
                    return match v["status"].as_str().unwrap_or("") {
                        "COMPLETED" => Stream::Done(Ok(())),
                        "NOT_FOUND" => Stream::Unsupported,
                        "TIMEOUT" | "" => Stream::Broken(true),
                        other => Stream::Done(Err(ApiError::Status(503, v["failureReason"].as_str().unwrap_or(other).to_string()))),
                    };
                }
                _ => {}
            }
        }
        if !events.is_empty() {
            send(Reply::Progress { request: request.to_string(), events });
        }
    }
}

fn follow_poll(c: &Client, request: &str, mut seq: i64, started: Instant, send: &dyn Fn(Reply)) -> ApiResult<()> {
    let mut offline_since: Option<Instant> = None;
    loop {        // The run's journal first, so the live trace moves while the turn runs;
        // an empty batch still wakes the window for its clock.
        if let Ok(events) = c.progress(request, seq) {
            seq = events.iter().map(|e| e.seq).max().unwrap_or(seq);
            send(Reply::Progress { request: request.to_string(), events });
        }
        match c.job(request) {
            Ok(job) => {
                offline_since = None;
                match job.status.as_str() {
                    "COMPLETED" => return Ok(()),
                    "QUEUED" | "RUNNING" => {}
                    other => {
                        let reason = job.failure_reason.unwrap_or_else(|| other.to_string());
                        return Err(ApiError::Status(503, reason));
                    }
                }
            }
            Err(e @ ApiError::Unauthorized) => return Err(e),
            Err(ApiError::Status(code, body)) if code < 500 => return Err(ApiError::Status(code, body)),
            Err(e) => {
                let since = *offline_since.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_secs(30) {
                    return Err(e);
                }
            }
        }
        if started.elapsed() > Duration::from_secs(20 * 60) {
            return Err(ApiError::Status(504, "the turn took longer than twenty minutes".into()));
        }
        std::thread::sleep(Duration::from_millis(900));
    }
}
