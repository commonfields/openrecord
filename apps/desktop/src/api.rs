//! The OpenRecord API, as the web client calls it (`apps/web/app/lib/api.ts`).
//!
//! Blocking calls, run only on the network worker (`net.rs`), never on the UI
//! thread. The session is the API's `or_session` cookie, which the client keeps
//! and saves so a relaunch stays signed in.

use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const SESSION_COOKIE: &str = "or_session";

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// The session is missing or has ended.
    Unauthorized,
    /// The server answered with an error status.
    Status(u16, String),
    /// The server could not be reached.
    Offline(String),
    /// The answer did not have the expected shape.
    Decode(String),
}

impl ApiError {
    /// A sentence for the person, in the web app's wording (`errorMessage`).
    pub fn message(&self) -> String {
        match self {
            ApiError::Unauthorized => "Your session has ended. Sign in again to continue.".into(),
            ApiError::Status(404, _) => "That item no longer exists or belongs to another account.".into(),
            ApiError::Status(422, _) => "Some fields are missing or invalid. Check them and try again.".into(),
            ApiError::Status(429, _) => "The provider is rate limiting requests. Try again in a minute.".into(),
            ApiError::Status(_, reason) if turn_failure(reason).is_some() => turn_failure(reason).unwrap_or_default().into(),
            ApiError::Status(s, _) if *s >= 500 => "The server could not complete the request. Try again shortly.".into(),
            ApiError::Offline(_) => "OpenRecord's server can't be reached. Check that it is running and try again.".into(),
            _ => "Something went wrong. Check your connection and try again.".into(),
        }
    }

    /// Like [`message`](Self::message), but names the server when the API could not be reached.
    pub fn message_for_server(&self, server: &str) -> String {
        match self {
            ApiError::Offline(_) => format!(
                "OpenRecord's server can't be reached at {server}. \
                 On this Mac, start it with scripts/dev-up.sh (or point the account menu at the server that is running), then try again."
            ),
            _ => self.message(),
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Business {
    pub id: String,
    pub name: String,
    /// Its numbers are sample data (a demo workspace), not the business's own.
    #[serde(default)]
    pub sample: bool,
    #[serde(default, rename = "websiteUrl")]
    pub website_url: Option<String>,
    /// The icon its homepage declared, for its logo.
    #[serde(default, rename = "iconUrl")]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatSummary {
    pub id: String,
    pub business_id: Option<String>,
    pub business_name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub parent_session_id: Option<String>,
    #[serde(default)]
    pub working: bool,
    #[serde(default)]
    pub providers: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Message {
    pub role: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, rename = "toolCalls")]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default)]
    pub activity: Vec<crate::chat::Activity>,
    #[serde(default)]
    pub citations: Vec<crate::chat::Citation>,
    #[serde(default)]
    pub decisions: Vec<crate::chat::DecisionRef>,
    #[serde(default)]
    pub tasks: Vec<crate::chat::TaskRef>,
    #[serde(default)]
    pub artifacts: Vec<crate::chat::ArtifactRef>,
    #[serde(default)]
    pub run: Option<crate::chat::RunRef>,
    #[serde(default, rename = "durationMs")]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub inference: Option<crate::chat::Inference>,
    #[serde(default)]
    pub origin: Option<crate::chat::Origin>,
    #[serde(default)]
    pub attachments: Vec<crate::chat::Attachment>,
    /// What the person sent while this turn worked, that the run read.
    #[serde(default)]
    pub notes: Vec<String>,
    /// Questions the run left for the person, with what it assumed.
    #[serde(default)]
    pub blanks: Vec<crate::chat::Blank>,
    /// The plan the run showed, as it stood at the end.
    #[serde(default)]
    pub plan: Option<crate::chat::Plan>,
    /// Set when the turn paused for the owner's decision on these cards.
    #[serde(default)]
    pub waiting: Option<crate::chat::Waiting>,
    #[serde(default)]
    pub context: Option<crate::chat::ContextUse>,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Message {
        Message {
            role: "user".into(),
            text: text.into(),
            tool_calls: Vec::new(),
            activity: Vec::new(),
            citations: Vec::new(),
            decisions: Vec::new(),
            tasks: Vec::new(),
            artifacts: Vec::new(),
            run: None,
            duration_ms: None,
            inference: None,
            origin: None,
            attachments: Vec::new(),
            notes: Vec::new(),
            blanks: Vec::new(),
            plan: None,
            waiting: None,
            context: None,
        }
    }

    /// The work log: the recorded steps, or for older replies the tools it ran.
    pub fn work_log(&self) -> Vec<crate::chat::Activity> {
        if !self.activity.is_empty() {
            return self.activity.clone();
        }
        self.tool_calls.iter().map(|c| crate::chat::Activity::Tool { tool: c.tool.clone(), text: c.summary.clone(), failed: false }).collect()
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ToolCall {
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RollbackItem {
    pub id: String,
    #[serde(default)]
    pub title: String,
}

/// What undoing a chat changed, as the server reports it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Rollback {
    #[serde(default, rename = "removedMessages")]
    pub removed_messages: usize,
    #[serde(default)]
    pub withdrawn: Vec<RollbackItem>,
    /// Cards already decided (approved, published, done), left as they are.
    #[serde(default, rename = "keptCards")]
    pub kept_cards: Vec<RollbackItem>,
    #[serde(default, rename = "restoredArtifacts")]
    pub restored_artifacts: Vec<RollbackItem>,
    #[serde(default, rename = "archivedArtifacts")]
    pub archived_artifacts: Vec<RollbackItem>,
    /// Pieces someone edited since, or that are on a campaign page.
    #[serde(default, rename = "keptArtifacts")]
    pub kept_artifacts: Vec<RollbackItem>,
    #[serde(default, rename = "stoppedTasks")]
    pub stopped_tasks: usize,
}

impl Rollback {
    /// One plain sentence or two for the notice after an undo.
    pub fn summary(&self) -> String {
        let n = |k: usize, one: &str, many: &str| if k == 1 { format!("1 {one}") } else { format!("{k} {many}") };
        let mut done = Vec::new();
        if !self.withdrawn.is_empty() {
            done.push(format!("withdrew {}", n(self.withdrawn.len(), "pending item", "pending items")));
        }
        if !self.restored_artifacts.is_empty() {
            done.push(format!("put {} back as it was", n(self.restored_artifacts.len(), "piece", "pieces")));
        }
        if !self.archived_artifacts.is_empty() {
            done.push(format!("archived {} it wrote", n(self.archived_artifacts.len(), "piece", "pieces")));
        }
        if self.stopped_tasks > 0 {
            done.push(format!("stopped {}", n(self.stopped_tasks, "helper", "helpers")));
        }
        let mut out = if done.is_empty() { "Undone.".to_string() } else {
            let last = done.pop().unwrap_or_default();
            let head = if done.is_empty() { last } else { format!("{} and {last}", done.join(", ")) };
            format!("Undone. OpenRecord {head}.")
        };
        let kept = self.kept_cards.len() + self.kept_artifacts.len();
        if kept > 0 {
            out.push_str(&format!(" {} stayed because {} already decided or edited since.", n(kept, "item", "items"), if kept == 1 { "it was" } else { "they were" }));
        }
        out
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Conversation {
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub messages: Vec<Message>,
    /// Set on a helper session: the session that started it.
    #[serde(default)]
    pub session: Option<crate::chat::SessionInfo>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct Overview {
    #[serde(default, deserialize_with = "num")]
    pub completed: i64,
    #[serde(default)]
    pub last_checked: Option<String>,
    #[serde(default, deserialize_with = "num")]
    pub unreviewed: i64,
    #[serde(default, deserialize_with = "num")]
    pub needs_attention: i64,
}

/// Counts arrive as strings from Postgres `count(*)`; accept either.
fn num<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        Value::String(s) => s.parse().unwrap_or(0),
        _ => 0,
    })
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Issue {
    pub claim_id: String,
    pub claim_text: String,
    #[serde(default)]
    pub answer_text: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub observed_model: Option<String>,
    #[serde(default)]
    pub question_prompt: Option<String>,
    #[serde(default)]
    pub collected_at: Option<String>,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub observation_id: String,
    /// The reviewer's verdict, when the claim has one.
    #[serde(default)]
    pub verdict: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    /// The approved facts the verdict was linked to.
    #[serde(default)]
    pub facts: Vec<IssueFact>,
    /// The sources the answer cited.
    #[serde(default)]
    pub citation_evidence: Vec<CitationEvidence>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct IssueFact {
    pub id: String,
    #[serde(default)]
    pub predicate: String,
    #[serde(default, rename = "valueText")]
    pub value_text: String,
    #[serde(default)]
    pub version: i64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CitationEvidence {
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub attributed: bool,
}

/// An approved fact a verdict can link to.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub id: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub predicate: String,
    #[serde(default)]
    pub value_text: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub version: i64,
}

/// An action recorded against an issue: a hand-kept log that changes no verdict.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Intervention {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub performed_at: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub supersedes_id: Option<String>,
}

/// A proposal the agent saved (`/agent/proposals`): the work pane lists the
/// ones a chat's replies made, and shows accepted drafts with their text.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Proposal {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub payload: Option<ProposalPayload>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProposalPayload {
    #[serde(default)]
    pub generated_at: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub references: Vec<crate::chat::Citation>,
}

impl Proposal {
    /// A draft the person keeps once accepted (`conversationProposals` on the web).
    pub fn is_draft(&self) -> bool {
        matches!(self.kind.as_str(), "DRAFT_SOURCE_ACTION" | "PREPARE_CLIENT_REPORT" | "PROPOSE_QUESTION_SET")
    }

    pub fn draft_name(&self) -> &'static str {
        match self.kind.as_str() {
            "PREPARE_CLIENT_REPORT" => "Private client report",
            "PROPOSE_QUESTION_SET" => "Buyer-question proposal",
            _ => "Source action hypothesis",
        }
    }
}

/// A read-only link to a chat.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub id: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub last_viewed_at: Option<String>,
    #[serde(default)]
    pub active: bool,
}

/// One AI answer's claim with what reviewing it needs.
#[derive(Debug, Clone, PartialEq)]
pub struct AnswerDetail {
    pub issue: Issue,
    /// The business's active approved facts.
    pub facts: Vec<Fact>,
    pub actions: Vec<Intervention>,
    /// What happened after a fix: the re-checks and the latest before and after.
    pub fix: Option<FixLoop>,
}

/// One side of a before/after comparison: what an assistant answered, and when.
#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LoopSide {
    pub answer_text: String,
    pub collected_at: String,
    pub provider: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LoopComparison {
    pub before: LoopSide,
    pub after: LoopSide,
    /// The server's own words for what was observed; never a claim about why.
    pub display_copy: String,
    pub comparability_explanation: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LoopAttempt {
    pub intervention_id: Option<String>,
    /// QUEUED, RUNNING, FINALIZING, FAILED or COMPLETED.
    pub state: String,
    pub queued_at: Option<String>,
    pub completed_at: Option<String>,
    pub failure_detail_safe: Option<String>,
}

/// The issue loop (`/issues/:id/loop`): re-check attempts and the latest comparison.
#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FixLoop {
    pub reobservation_attempts: Vec<LoopAttempt>,
    pub latest_comparison: Option<LoopComparison>,
}

impl FixLoop {
    /// The newest re-check, by when it was queued.
    pub fn latest_attempt(&self) -> Option<&LoopAttempt> {
        self.reobservation_attempts.iter().max_by(|a, b| a.queued_at.cmp(&b.queued_at))
    }

    /// A re-check is waiting or running, so another would be refused.
    pub fn checking(&self) -> bool {
        self.reobservation_attempts.iter().any(|a| matches!(a.state.as_str(), "QUEUED" | "RUNNING" | "FINALIZING"))
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Channel {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub identity: Option<String>,
    pub state: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub active: Vec<String>,
}

/// One thing on the content calendar: an account action (a LinkedIn post, a
/// review reply, an ad change) at a time, or a campaign date on a day.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CalendarItem {
    pub id: String,
    /// True for an account action; false for a campaign launch, review or deliverable.
    pub action: bool,
    pub kind: String,
    /// The platform for an action (linkedin, google_business, google_ads); a
    /// deliverable's channel (SOCIAL, EMAIL, ...) for a campaign item.
    pub channel: String,
    pub status: String,
    /// Seconds since the epoch, for an action; None for a campaign date.
    pub at: Option<i64>,
    /// The local day (YYYY-MM-DD): an action's own, or a campaign date.
    pub day: String,
    pub title: String,
    pub text: String,
    pub url: Option<String>,
    pub failure: Option<String>,
}

/// One week of the content calendar (`GET /api/businesses/:id/calendar`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Calendar {
    /// The local Monday this week starts on, in seconds.
    pub start: i64,
    pub items: Vec<CalendarItem>,
    /// Proposed actions with no time yet.
    pub unscheduled: Vec<CalendarItem>,
}

impl Calendar {
    /// Proposed actions planned for a time still ahead: what "Approve the week" approves.
    pub fn planned(&self, now: i64) -> Vec<String> {
        self.items.iter().filter(|i| i.action && i.status == "PROPOSED" && i.at.is_some_and(|t| t > now)).map(|i| i.id.clone()).collect()
    }
}

fn calendar_action(v: &Value) -> CalendarItem {
    let at = s(v, &["at"]).and_then(|a| crate::format::parse_iso(&a));
    CalendarItem {
        id: s(v, &["id"]).unwrap_or_default(),
        action: true,
        kind: s(v, &["kind"]).unwrap_or_default(),
        channel: s(v, &["channel"]).unwrap_or_default(),
        status: s(v, &["status"]).unwrap_or_default(),
        at,
        day: at.map(|t| crate::format::local_day_time(t).0).unwrap_or_default(),
        title: s(v, &["title"]).unwrap_or_default(),
        text: s(v, &["text"]).unwrap_or_default(),
        url: s(v, &["url"]),
        failure: s(v, &["failure"]),
    }
}

fn calendar_campaign(v: &Value) -> CalendarItem {
    CalendarItem {
        id: format!("{}:{}:{}", s(v, &["campaignId"]).unwrap_or_default(), s(v, &["kind"]).unwrap_or_default(), s(v, &["title"]).unwrap_or_default()),
        action: false,
        kind: s(v, &["kind"]).unwrap_or_default(),
        channel: s(v, &["channel"]).unwrap_or_default(),
        status: s(v, &["status"]).unwrap_or_default(),
        at: None,
        day: s(v, &["date"]).unwrap_or_default(),
        title: s(v, &["title"]).unwrap_or_default(),
        text: s(v, &["campaignTitle"]).unwrap_or_default(),
        url: None,
        failure: None,
    }
}

pub fn read_calendar(v: &Value, start: i64) -> Calendar {
    let list = |k: &str| v.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut items: Vec<CalendarItem> = list("items").iter().map(calendar_action).chain(list("campaignItems").iter().map(calendar_campaign)).collect();
    // By day, campaign dates first (they have no time), then by time.
    items.sort_by(|a, b| a.day.cmp(&b.day).then(a.at.is_some().cmp(&b.at.is_some())).then(a.at.cmp(&b.at)));
    Calendar { start, items, unscheduled: list("unscheduled").iter().map(calendar_action).collect() }
}

/// A campaign as the list returns it: its saved brief (`CampaignBrief` in
/// `packages/contracts/src/campaigns.ts`), read field by field so a missing
/// one is empty rather than a failed list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Campaign {
    pub id: String,
    pub revision: i64,
    /// Preserve the complete server brief when editing, including optional fields.
    pub brief: Value,
    pub title: String,
    /// DRAFT, ACTIVE, REVIEW or CLOSED.
    pub status: String,
    pub goal: String,
    pub audience: String,
    pub offer: String,
    pub message: String,
    pub hypothesis: String,
    pub metric: String,
    pub baseline: String,
    pub target: String,
    pub owner: String,
    pub launch_date: String,
    pub review_date: String,
    pub tasks: Vec<CampaignTask>,
    pub result: String,
    /// UNDECIDED, KEEP, CHANGE, STOP or INCONCLUSIVE.
    pub decision: String,
    pub learning: String,
    pub next_move: String,
    pub channel: String,
    pub rationale: String,
    pub destination: String,
    /// OWNED, EARNED, PAID, PRODUCT_LED, HYBRID or UNSPECIFIED.
    pub motion: String,
    /// AWARENESS through REFERRAL, or UNSPECIFIED.
    pub funnel_stage: String,
    pub budget: String,
    pub cadence: String,
    pub conversion_event: String,
    pub tracking_plan: String,
    pub updated_at: Option<String>,
    /// Who drafted it: OPERATOR or ASSISTANT.
    pub created_by: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CampaignRun {
    pub campaign_revision: i64,
    pub status: String,
    pub stale: bool,
    pub tasks: Vec<CampaignRunTask>,
}
#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct CampaignRunTask {
    #[serde(default)]
    pub account_action_id: Option<String>,
    /// The deliverable's task, so the owner can report it sent.
    #[serde(default, rename = "taskId")]
    pub task_id: Option<String>,
    /// For an email or post: its own link to the campaign page.
    #[serde(default, rename = "trackedLink")]
    pub tracked_link: Option<String>,
    /// For an email or post: SENT or POSTED, as the owner reported it.
    #[serde(default, rename = "handoffStatus")]
    pub handoff: Option<String>,
    #[serde(default)]
    pub web: bool,
    #[serde(default, rename = "artifactId")]
    pub artifact_id: Option<String>,
    #[serde(default, rename = "publicationId")]
    pub publication_id: Option<String>,
    #[serde(default, rename = "liveUrl")]
    pub live_url: Option<String>,
    #[serde(default)]
    pub inquiries: u64,
    pub title: String,
    pub state: String,
    #[serde(rename = "nextMove")]
    pub next: String,
}

/// When one deliverable was added, started, waited on approval and finished; unrecorded moments are absent.
#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskTimes {
    pub task_id: String,
    pub added: Option<String>,
    pub started: Option<String>,
    pub waiting_from: Option<String>,
    pub waiting_until: Option<String>,
    pub finished: Option<String>,
}

/// A day of views and inquiries on the campaign's live pages.
#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct TimelineDay {
    pub day: String,
    pub views: f64,
    pub inquiries: f64,
}

/// What a campaign's own tagged links brought in, read by the server from GA4, and the links to share.
#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct CampaignResults {
    #[serde(default)]
    pub traffic: CampaignTraffic,
    #[serde(default)]
    pub tracking: CampaignTracking,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CampaignTraffic {
    /// READ, NOT_CONNECTED, NOT_STARTED or UNAVAILABLE.
    pub status: String,
    #[serde(default)]
    pub campaign_tag: String,
    #[serde(default)]
    pub sessions: u64,
    #[serde(default)]
    pub key_events: u64,
    #[serde(default)]
    pub date_start: String,
    #[serde(default)]
    pub thresholded: bool,
    #[serde(default)]
    pub sources: Vec<TrafficSource>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSource {
    pub source: String,
    pub medium: String,
    pub sessions: u64,
    pub key_events: u64,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CampaignTracking {
    #[serde(default)]
    pub campaign_tag: String,
    pub destination: Option<String>,
    #[serde(default)]
    pub links: Vec<TrackedLink>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct TrackedLink {
    pub title: String,
    pub channel: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct CampaignTimeline {
    pub tasks: Vec<TaskTimes>,
    pub days: Vec<TimelineDay>,
}

/// One deliverable of a campaign.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CampaignTask {
    pub id: String,
    pub title: String,
    pub owner: String,
    pub due: String,
    /// WEBSITE, EMAIL, PAID, SOCIAL or OTHER.
    pub channel: String,
    /// TODO, IN_PROGRESS, BLOCKED or DONE.
    pub status: String,
    /// A blocker, handoff or link.
    pub note: String,
}

impl Campaign {
    /// What still stands between the brief and a launch (`campaignBlockers`).
    pub fn blockers(&self) -> Vec<String> {
        let fields = [
            (&self.goal, "Define a goal"),
            (&self.audience, "Choose an audience"),
            (&self.offer, "Define the offer"),
            (&self.message, "Agree the message"),
            (&self.hypothesis, "Write a hypothesis"),
            (&self.metric, "Define the success metric and data source"),
            (&self.baseline, "Record a baseline or explain why unavailable"),
            (&self.target, "Set a target"),
            (&self.owner, "Assign a campaign owner"),
            (&self.launch_date, "Set a launch date"),
            (&self.review_date, "Schedule a review"),
        ];
        let mut out: Vec<String> = fields.iter().filter(|(v, _)| v.trim().is_empty()).map(|(_, l)| l.to_string()).collect();
        if self.tasks.is_empty() {
            out.push("Add launch deliverables".into());
        }
        out.extend(self.tasks.iter().filter(|t| t.owner.trim().is_empty() || t.due.is_empty()).map(|t| format!("{}: assign an owner and due date", t.title)));
        out.extend(self.tasks.iter().filter(|t| t.status != "DONE").map(|t| format!("{}: {}", t.title, if t.status == "BLOCKED" { "blocked" } else { "not complete" })));
        out
    }

    /// Deliverables done, of all of them.
    pub fn done(&self) -> (usize, usize) {
        (self.tasks.iter().filter(|t| t.status == "DONE").count(), self.tasks.len())
    }

    /// A live campaign whose review date has come.
    #[allow(dead_code)]
    pub fn review_due(&self, today: &str) -> bool {
        matches!(self.status.as_str(), "ACTIVE" | "REVIEW") && (self.review_date.is_empty() || self.review_date.as_str() <= today)
    }
}

pub use crate::decisions::Decision;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct AgentJob {
    pub status: String,
    #[serde(default)]
    pub failure_reason: Option<String>,
}

#[derive(Clone)]
pub struct Client {
    base: String,
    agent: ureq::Agent,
    session: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl Client {
    pub fn new(base: impl Into<String>) -> Client {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .redirects(0)
            .build();
        let session = std::sync::Arc::new(std::sync::Mutex::new(load_session()));
        Client { base: base.into().trim_end_matches('/').to_string(), agent, session }
    }

    pub fn has_session(&self) -> bool {
        self.session().is_some()
    }

    fn session(&self) -> Option<String> {
        self.session.lock().ok().and_then(|s| s.clone())
    }

    fn set_session(&self, value: Option<String>) {
        save_session(value.as_deref());
        if let Ok(mut s) = self.session.lock() {
            *s = value;
        }
    }

    pub(crate) fn call<T: DeserializeOwned>(&self, method: &str, path: &str, body: Option<Value>) -> ApiResult<T> {
        let mut req = self.agent.request(method, &format!("{}{}", self.base, path)).set("Accept", "application/json").set("X-OpenRecord-Desktop", "1");
        if let Some(s) = self.session() {
            req = req.set("Cookie", &format!("{SESSION_COOKIE}={s}"));
        }
        let res = match body {
            Some(b) => req.send_json(b),
            None => req.call(),
        };
        let res = match res {
            Ok(r) => r,
            Err(ureq::Error::Status(401, _)) => {
                self.forget_session();
                return Err(ApiError::Unauthorized);
            }
            Err(ureq::Error::Status(code, r)) => {
                let body = r.into_string().unwrap_or_default();
                return Err(ApiError::Status(code, body));
            }
            Err(ureq::Error::Transport(t)) => return Err(ApiError::Offline(t.to_string())),
        };
        for header in res.all("set-cookie") {
            if let Some(v) = cookie_value(header, SESSION_COOKIE) {
                if v.is_empty() {
                    self.forget_session();
                } else {
                    self.set_session(Some(v.to_string()));
                }
            }
        }
        res.into_json::<T>().map_err(|e| ApiError::Decode(e.to_string()))
    }

    /// Opens a response that is read as it arrives (server-sent events): no
    /// limit on how long it runs, only on how long it may stay silent. The
    /// server sends a keep-alive line every ten seconds.
    pub(crate) fn open_stream(&self, path: &str) -> ApiResult<Box<dyn std::io::Read + Send + Sync + 'static>> {
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(5)).timeout_read(Duration::from_secs(30)).redirects(0).build();
        let mut req = agent.get(&format!("{}{}", self.base, path)).set("Accept", "text/event-stream");
        if let Some(s) = self.session() {
            req = req.set("Cookie", &format!("{SESSION_COOKIE}={s}"));
        }
        match req.call() {
            Ok(r) if r.content_type() == "text/event-stream" => Ok(r.into_reader()),
            // Something answered that is not a stream, such as an older server's page.
            Ok(_) => Err(ApiError::Status(404, "not a stream".into())),
            Err(ureq::Error::Status(401, _)) => {
                self.forget_session();
                Err(ApiError::Unauthorized)
            }
            Err(ureq::Error::Status(code, r)) => Err(ApiError::Status(code, r.into_string().unwrap_or_default())),
            Err(e) => Err(ApiError::Offline(e.to_string())),
        }
    }

    /// Fetch the authenticated canonical preview without giving WebKit app credentials.
    pub(crate) fn get_html(&self, path: &str) -> ApiResult<String> {
        let mut req = self.agent.get(&format!("{}{}", self.base, path)).set("Accept", "text/html");
        if let Some(session) = self.session() {
            req = req.set("Cookie", &format!("{SESSION_COOKIE}={session}"));
        }
        match req.call() {
            Ok(r) if r.content_type() == "text/html" => r.into_string().map_err(|e| ApiError::Decode(e.to_string())),
            Ok(_) => Err(ApiError::Decode("expected an HTML preview".into())),
            Err(ureq::Error::Status(401, _)) => {
                self.forget_session();
                Err(ApiError::Unauthorized)
            }
            Err(ureq::Error::Status(code, _)) => Err(ApiError::Status(code, "preview unavailable".into())),
            Err(e) => Err(ApiError::Offline(e.to_string())),
        }
    }

    pub(crate) fn get<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        self.call("GET", path, None)
    }

    pub(crate) fn post<T: DeserializeOwned>(&self, path: &str, body: Value) -> ApiResult<T> {
        self.call("POST", path, Some(body))
    }

    pub(crate) fn patch<T: DeserializeOwned>(&self, path: &str, body: Value) -> ApiResult<T> {
        self.call("PATCH", path, Some(body))
    }

    pub(crate) fn delete<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        self.call("DELETE", path, None)
    }

    fn forget_session(&self) {
        self.set_session(None);
    }

    pub fn signin(&self, email: &str, password: &str) -> ApiResult<()> {
        self.post::<Value>("/api/auth/signin", json!({ "email": email, "password": password }))?;
        if self.session().is_none() {
            return Err(ApiError::Decode("the server did not start a session".into()));
        }
        Ok(())
    }

    pub fn signout(&self) -> ApiResult<()> {
        let result = self.post::<Value>("/api/auth/signout", json!({}));
        self.forget_session();
        result.map(|_| ())
    }

    pub fn desktop_authorization(&self, path: &str, body: Value) -> ApiResult<String> {
        #[derive(Deserialize)]
        struct Response { #[serde(rename = "desktopPath")] path: String, #[serde(rename = "authorizationOrigin")] origin: String }
        let response: Response = self.post(path, body)?;
        let token = response.path.strip_prefix("/api/desktop/oauth/start/").filter(|token| token.len() == 43 && token.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'));
        if token.is_none() { return Err(ApiError::Decode("invalid authorization handoff".into())); }
        let origin = server_url(&response.origin).map_err(ApiError::Decode)?;
        Ok(format!("{}{}", origin, response.path))
    }

    pub fn me(&self) -> ApiResult<()> {
        self.get::<Value>("/api/auth/me").map(|_| ())
    }

    pub fn businesses(&self) -> ApiResult<Vec<Business>> {
        #[derive(Deserialize)]
        struct R {
            businesses: Vec<Business>,
        }
        Ok(self.get::<R>("/api/businesses")?.businesses)
    }

    /// The account's archived businesses, for restoring.
    pub fn archived_businesses(&self) -> ApiResult<Vec<Business>> {
        #[derive(Deserialize)]
        struct R {
            businesses: Vec<Business>,
        }
        Ok(self.get::<R>("/api/businesses?archived=1")?.businesses)
    }

    /// Archives or restores a business; nothing is deleted.
    pub fn set_business_archived(&self, id: &str, archived: bool) -> ApiResult<()> {
        self.post::<Value>(&format!("/api/businesses/{}/archive", enc(id)), json!({ "archived": archived })).map(|_| ())
    }

    pub fn chats(&self) -> ApiResult<Vec<ChatSummary>> {
        #[derive(Deserialize)]
        struct R {
            conversations: Vec<ChatSummary>,
        }
        let all = self.get::<R>("/api/agent/conversations")?.conversations;
        // Helper sessions open from the chat that started them, so the history
        // lists only the person's own chats, as the web sidebar does.
        Ok(all.into_iter().filter(|c| c.parent_session_id.is_none()).collect())
    }

    pub fn conversation(&self, business: &str, id: Option<&str>) -> ApiResult<Option<Conversation>> {
        #[derive(Deserialize)]
        struct R {
            conversation: Option<Conversation>,
        }
        let path = match id {
            Some(id) => format!("{}/conversation?conversationId={}", agent_base(business), enc(id)),
            None => format!("{}/conversation", agent_base(business)),
        };
        Ok(self.get::<R>(&path)?.conversation)
    }

    /// Starts a new, empty conversation for a business.
    pub fn new_conversation(&self, business: &str, id: &str) -> ApiResult<Conversation> {
        #[derive(Deserialize)]
        struct R {
            conversation: Conversation,
        }
        let path = format!("{}/conversation", agent_base(business));
        Ok(self.post::<R>(&path, json!({ "conversationId": id }))?.conversation)
    }

    /// Starts a new conversation as a copy of another one up to and including
    /// message `through`: a branch the person can take somewhere else.
    pub fn branch_conversation(&self, business: &str, id: &str, from: &str, through: usize) -> ApiResult<Conversation> {
        #[derive(Deserialize)]
        struct R {
            conversation: Conversation,
        }
        let path = format!("{}/conversation", agent_base(business));
        Ok(self.post::<R>(&path, json!({ "conversationId": id, "from": { "conversationId": from, "through": through } }))?.conversation)
    }

    /// Undoes a chat from the person's message `from`: that message and every
    /// later one leave the chat, and the pending work those turns saved is
    /// withdrawn. `request` makes a retried call return the same result.
    pub fn rollback_conversation(&self, business: &str, conversation: &str, from: usize, revision: i64, request: &str) -> ApiResult<(Conversation, Rollback)> {
        #[derive(Deserialize)]
        struct R {
            conversation: Conversation,
            rollback: Rollback,
        }
        let path = format!("{}/conversations/{}/rollback", agent_base(business), enc(conversation));
        let r = self.post::<R>(&path, json!({ "from": from, "revision": revision, "requestId": request }))?;
        Ok((r.conversation, r.rollback))
    }

    /// Queues a turn and returns once the API has accepted it.
    pub fn send(&self, business: &str, conversation: &str, revision: i64, request_id: &str, out: &crate::chat::Outgoing) -> ApiResult<()> {
        let path = format!("{}/requests", agent_base(business));
        let mut body = json!({ "message": out.message, "requestId": request_id, "revision": revision, "conversationId": conversation });
        if let Some(sel) = &out.selection {
            body["selection"] = sel.clone();
        }
        if let Some(style) = &out.style {
            body["style"] = json!(style);
        }
        if let Some(h) = &out.helpers {
            body["helpers"] = h.clone();
        }
        if !out.viewing.is_empty() {
            body["viewing"] = json!({ "artifacts": out.viewing });
        }
        // This app draws generated views, so the agent may answer with ```ui blocks.
        body["surfaces"] = json!(["ui"]);
        if !out.attachments.is_empty() {
            body["attachments"] = json!(out.attachments.iter().map(|a| json!({ "name": a.name, "type": a.kind, "text": a.text })).collect::<Vec<_>>());
        }
        self.post::<Value>(&path, body).map(|_| ())
    }

    pub fn job(&self, request_id: &str) -> ApiResult<AgentJob> {
        self.get(&format!("/api/agent/requests/{}", enc(request_id)))
    }

    pub fn overview(&self, business: &str) -> ApiResult<Overview> {
        #[derive(Deserialize)]
        struct R {
            overview: Overview,
        }
        Ok(self.get::<R>(&format!("/api/businesses/{}/overview", enc(business)))?.overview)
    }

    /// A business's approved facts (the active versions).
    pub fn facts(&self, business: &str) -> ApiResult<Vec<Fact>> {
        #[derive(Deserialize)]
        struct F {
            facts: Vec<Fact>,
        }
        Ok(self.get::<F>(&format!("/api/businesses/{}/facts", enc(business)))?.facts.into_iter().filter(|f| f.status == "ACTIVE").collect())
    }

    pub fn issues(&self, business: &str) -> ApiResult<Vec<Issue>> {
        #[derive(Deserialize)]
        struct R {
            issues: Vec<Issue>,
        }
        Ok(self.get::<R>(&format!("/api/businesses/{}/issues", enc(business)))?.issues)
    }

    /// One claim, the facts a verdict can link, and the actions recorded for it.
    /// The facts and actions are best effort: the claim shows without them.
    pub fn answer(&self, business: &str, claim: &str) -> ApiResult<(AnswerDetail, bool)> {
        let issue: Issue = self.get(&format!("/api/businesses/{}/issues/{}", enc(business), enc(claim)))?;
        #[derive(Deserialize)]
        struct F {
            facts: Vec<Fact>,
        }
        #[derive(Deserialize)]
        struct A {
            interventions: Vec<Intervention>,
        }
        let facts = self.get::<F>(&format!("/api/businesses/{}/facts", enc(business)));
        let actions = self.get::<A>(&format!("/api/businesses/{}/issues/{}/interventions", enc(business), enc(claim)));
        let complete = facts.is_ok() && actions.is_ok();
        let facts = facts.map(|f| f.facts.into_iter().filter(|f| f.status == "ACTIVE").collect()).unwrap_or_default();
        let actions = actions.map(|a| a.interventions).unwrap_or_default();
        #[derive(Deserialize)]
        struct L {
            #[serde(rename = "loop")]
            fix: FixLoop,
        }
        // Best effort, as the facts are: the claim shows without it.
        let fix = self.get::<L>(&format!("/api/businesses/{}/issues/{}/loop", enc(business), enc(claim))).ok().map(|l| l.fix);
        Ok((AnswerDetail { issue, facts, actions, fix }, complete))
    }

    /// The playbooks the "/" menu offers: built-in ones and the account's own.
    /// The proposals the agent saved for a business.
    pub fn proposals(&self, business: &str) -> ApiResult<Vec<Proposal>> {
        #[derive(Deserialize)]
        struct R {
            proposals: Vec<Proposal>,
        }
        Ok(self.get::<R>(&format!("/api/businesses/{}/agent/proposals", enc(business)))?.proposals)
    }

    /// The account's client records: businesses seen from the agency side, by their own names.
    pub fn clients(&self) -> ApiResult<Vec<(String, String)>> {
        let v: Value = self.get("/api/record/clients")?;
        Ok(v.get("clients")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|c| Some((c.get("businessId")?.as_str()?.to_string(), c.get("name")?.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default())
    }

    pub fn playbooks(&self, business: Option<&str>) -> ApiResult<Vec<crate::chat::Playbook>> {
        #[derive(Deserialize)]
        struct R {
            playbooks: Vec<crate::chat::Playbook>,
        }
        let path = match business {
            Some(b) => format!("/api/playbooks?businessId={}", enc(b)),
            None => "/api/playbooks".into(),
        };
        Ok(self.get::<R>(&path)?.playbooks)
    }

    /// Saves (or replaces) one of the account's playbooks; `None` deletes it.
    pub fn change_playbook(&self, name: &str, save: Option<(&str, &str)>) -> ApiResult<()> {
        let path = format!("/api/playbooks/{}", enc(name));
        match save {
            Some((title, prompt)) => self.call::<Value>("PUT", &path, Some(json!({ "title": title, "prompt": prompt }))),
            None => self.call::<Value>("DELETE", &path, None),
        }
        .map(|_| ())
    }

    fn shares_path(business: &str, conversation: &str) -> String {
        format!("/api/businesses/{}/agent/conversations/{}/shares", enc(business), enc(conversation))
    }

    /// The read-only links made for a chat.
    pub fn shares(&self, business: &str, conversation: &str) -> ApiResult<Vec<Share>> {
        #[derive(Deserialize)]
        struct R {
            shares: Vec<Share>,
        }
        Ok(self.get::<R>(&Self::shares_path(business, conversation))?.shares)
    }

    /// Makes a read-only link that lasts fourteen days; returns its path on the web app.
    pub fn create_share(&self, business: &str, conversation: &str) -> ApiResult<String> {
        #[derive(Deserialize)]
        struct R {
            path: String,
        }
        Ok(self.post::<R>(&Self::shares_path(business, conversation), json!({ "days": 14 }))?.path)
    }

    pub fn revoke_share(&self, business: &str, conversation: &str, id: &str) -> ApiResult<()> {
        self.call::<Value>("DELETE", &format!("{}/{}", Self::shares_path(business, conversation), enc(id)), None).map(|_| ())
    }

    /// Records a reviewer's verdict on a claim, linked to the facts it touches.
    pub fn judge(&self, claim: &str, verdict: &str, facts: &[String], notes: Option<&str>) -> ApiResult<()> {
        self.post::<Value>("/api/judgments", json!({ "claimId": claim, "verdict": verdict, "factIds": facts, "notes": notes })).map(|_| ())
    }

    /// Asks the assistants the same question again, tied to the latest recorded fix.
    pub fn recheck(&self, business: &str, claim: &str, intervention: Option<&str>) -> ApiResult<()> {
        let path = format!("/api/businesses/{}/issues/{}/reobservations", enc(business), enc(claim));
        let body = match intervention { Some(id) => json!({ "interventionId": id }), None => json!({}) };
        self.post::<Value>(&path, body).map(|_| ())
    }

    /// Logs an action taken for an issue.
    pub fn record_action(&self, business: &str, claim: &str, kind: &str, target: &str, notes: Option<&str>) -> ApiResult<()> {
        let path = format!("/api/businesses/{}/issues/{}/interventions", enc(business), enc(claim));
        self.post::<Value>(&path, json!({ "type": kind, "target": target, "notes": notes })).map(|_| ())
    }

    pub fn channels(&self, business: &str) -> ApiResult<Vec<Channel>> {
        #[derive(Deserialize)]
        struct Inventory {
            channels: Vec<Channel>,
        }
        #[derive(Deserialize)]
        struct R {
            inventory: Inventory,
        }
        Ok(self.get::<R>(&format!("/api/businesses/{}/channels", enc(business)))?.inventory.channels)
    }

    pub fn campaign_runs(&self, business: &str, campaign: &str) -> ApiResult<Vec<CampaignRun>> {
        #[derive(Deserialize)]
        struct Response { runs: Vec<CampaignRun> }
        let v: Response = self.get(&format!("/api/businesses/{}/campaigns/{}/runs", enc(business), enc(campaign)))?;
        #[derive(Deserialize)]
        struct Progress { revision: i64, deliverables: Vec<PublicationProgress> }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Handoff { status: String }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PublicationProgress { title: String, state: String, stale: bool, next_action: String, artifact_id: String, publication_id: Option<String>, live_url: Option<String>, inquiries: u64,
            task_id: String, #[serde(default)] channel: Option<String>, #[serde(default)] tracked_link: Option<String>, #[serde(default)] handoff: Option<Handoff> }
        let mut progress: Progress = self.get(&format!("/api/businesses/{}/campaign-publications/campaigns/{}", enc(business), enc(campaign)))?;
        let mut runs = v.runs;
        let bound_social: std::collections::HashSet<String> = runs.iter().filter(|r| !r.stale).flat_map(|r| r.tasks.iter()).filter(|t| t.account_action_id.is_some()).filter_map(|t| t.task_id.clone()).collect();
        progress.deliverables.retain(|d| !bound_social.contains(&d.task_id));
        if !progress.deliverables.is_empty() {
            let stale = progress.deliverables.iter().any(|d| d.stale);
            let status = if progress.deliverables.iter().all(|d| d.state == "LIVE") { "LIVE" } else { "IN_PROGRESS" };
            runs.insert(0, CampaignRun { campaign_revision: progress.revision, status: status.into(), stale,
                tasks: progress.deliverables.into_iter().map(|d| CampaignRunTask { title: d.title, state: d.state, next: d.next_action, artifact_id: Some(d.artifact_id), publication_id: d.publication_id, live_url: d.live_url, inquiries: d.inquiries,
                    web: d.channel.as_deref().unwrap_or("WEBSITE") == "WEBSITE", task_id: Some(d.task_id), tracked_link: d.tracked_link, handoff: d.handoff.map(|h| h.status), account_action_id: None }).collect() });
        }
        Ok(runs)
    }

    pub fn campaign_results(&self, business: &str, campaign: &str) -> ApiResult<CampaignResults> {
        self.get(&format!("/api/businesses/{}/campaign-results/{}", enc(business), enc(campaign)))
    }

    pub fn campaign_timeline(&self, business: &str, campaign: &str) -> ApiResult<CampaignTimeline> {
        self.get(&format!("/api/businesses/{}/campaigns/{}/timeline", enc(business), enc(campaign)))
    }

    /// Suggested brief lines from the person's own words; the server saves nothing.
    pub fn suggest_brief(&self, business: &str, text: &str, today: &str, selection: Option<Value>) -> ApiResult<Value> {
        let mut body = json!({ "text": text, "today": today });
        if let Some(sel) = selection {
            body["selection"] = sel;
        }
        let v: Value = self.post(&format!("/api/businesses/{}/campaign-brief/suggest", enc(business)), body)?;
        v.get("brief").cloned().filter(Value::is_object).ok_or_else(|| ApiError::Decode("missing brief".into()))
    }

    pub fn save_campaign(&self, business: &str, id: &str, revision: i64, brief: Value) -> ApiResult<Campaign> {
        let v: Value = self.post(&format!("/api/businesses/{}/campaigns", enc(business)), json!({ "id": id, "revision": revision, "brief": brief }))?;
        let saved = v.get("campaign").filter(|v| v.get("id").and_then(Value::as_str) == Some(id) && v.get("revision").and_then(Value::as_i64).is_some_and(|r| r > revision) && v.get("brief").is_some_and(Value::is_object))
            .ok_or_else(|| ApiError::Decode("missing saved campaign".into()))?;
        Ok(campaign(saved))
    }

    pub fn campaigns(&self, business: &str) -> ApiResult<Vec<Campaign>> {
        let v: Value = self.get(&format!("/api/businesses/{}/campaigns", enc(business)))?;
        let list = v.get("campaigns").and_then(Value::as_array).cloned().unwrap_or_default();
        Ok(list.iter().map(campaign).collect())
    }

    /// The content calendar for the local week starting at `start` (a Monday midnight).
    pub fn calendar(&self, business: &str, start: i64) -> ApiResult<Calendar> {
        let end = crate::format::week_start(start + 3 * 86_400, 1);
        let v: Value = self.get(&format!(
            "/api/businesses/{}/calendar?from={}&to={}",
            enc(business),
            enc(&crate::format::local_iso(start)),
            enc(&crate::format::local_iso(end))
        ))?;
        Ok(read_calendar(&v, start))
    }

    /// Approves the planned items at once; how many were approved and skipped comes back.
    pub fn approve_planned(&self, business: &str, ids: &[String]) -> ApiResult<(usize, usize)> {
        let v: Value = self.post(&format!("/api/businesses/{}/calendar/approve", enc(business)), json!({ "actionIds": ids }))?;
        let n = |k: &str| v.get(k).and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        Ok((n("approved"), n("skipped")))
    }

    pub fn decisions(&self) -> ApiResult<Vec<Decision>> {
        let v: Value = self.get("/api/decisions")?;
        let list = v.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        Ok(list.iter().filter_map(crate::decisions::parse).collect())
    }

    /// Approves or declines one decision, then records the verdict for the
    /// agent, as the web cards do. The record is best effort.
    pub fn decide(&self, d: &Decision, approve: bool, model: Option<&str>, reason: Option<&str>) -> ApiResult<()> {
        let (path, body) = if approve { d.approve_call(model) } else { d.decline_call(reason) };
        self.post::<Value>(&path, body)?;
        // A connection card records its own answer on the server.
        if matches!(d.act, crate::decisions::Act::Connect { .. }) {
            return Ok(());
        }
        let (path, body) = d.feedback(approve, reason);
        let _ = self.post::<Value>(&path, body);
        Ok(())
    }

    /// The measurement models a re-check can run on: 9Router's, when it is enabled.
    pub fn models(&self) -> ApiResult<Vec<String>> {
        let v: Value = self.get("/api/providers")?;
        let list = v.get("providers").and_then(Value::as_array).cloned().unwrap_or_default();
        Ok(list
            .iter()
            .find(|p| p.get("id").and_then(Value::as_str) == Some("9router") && p.get("enabled").and_then(Value::as_bool) == Some(true))
            .and_then(|p| p.get("models"))
            .and_then(Value::as_array)
            .map(|m| m.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default())
    }
}

fn s(v: &Value, path: &[&str]) -> Option<String> {
    let mut cur = v;
    for k in path {
        cur = cur.get(k)?;
    }
    cur.as_str().map(str::to_string)
}

fn first(v: &Value, paths: &[&[&str]]) -> String {
    paths.iter().find_map(|p| s(v, p)).unwrap_or_default()
}

fn campaign(v: &Value) -> Campaign {
    // The list nests the brief; older payloads kept its fields at the top.
    let b = v.get("brief").filter(|b| b.is_object()).unwrap_or(v);
    let t = |k: &str| s(b, &[k]).unwrap_or_default();
    let d = |k: &str| s(b, &["distribution", k]).unwrap_or_default();
    let tasks = b
        .get("tasks")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|x| CampaignTask {
                    id: first(x, &[&["id"]]),
                    note: first(x, &[&["note"]]),
                    title: first(x, &[&["title"]]),
                    owner: first(x, &[&["owner"]]),
                    due: first(x, &[&["due"]]),
                    channel: first(x, &[&["channel"]]),
                    status: first(x, &[&["status"]]),
                })
                .collect()
        })
        .unwrap_or_default();
    Campaign {
        id: first(v, &[&["id"]]),
        revision: v.get("revision").and_then(Value::as_i64).unwrap_or(0),
        brief: b.clone(),
        title: first(b, &[&["title"], &["name"], &["plan", "title"]]),
        status: first(b, &[&["status"], &["stage"]]),
        goal: first(b, &[&["goal"], &["objective"], &["plan", "goal"]]),
        audience: t("audience"),
        offer: t("offer"),
        message: t("message"),
        hypothesis: t("hypothesis"),
        metric: t("metric"),
        baseline: t("baseline"),
        target: t("target"),
        owner: t("owner"),
        launch_date: t("launchDate"),
        review_date: t("reviewDate"),
        tasks,
        result: t("result"),
        decision: t("decision"),
        learning: t("learning"),
        next_move: t("nextMove"),
        channel: d("primaryChannel"),
        rationale: d("rationale"),
        destination: d("destination"),
        motion: d("motion"),
        funnel_stage: d("funnelStage"),
        budget: d("budget"),
        cadence: d("cadence"),
        conversion_event: d("conversionEvent"),
        tracking_plan: d("trackingPlan"),
        updated_at: s(v, &["updated_at"]).or_else(|| s(v, &["updatedAt"])).or_else(|| s(v, &["createdAt"])),
        created_by: first(v, &[&["created_by_actor"]]),
    }
}

/// Where a chat's agent routes live: a business's, or `/api/agent` for a
/// general chat (an empty business id).
pub fn agent_base(business: &str) -> String {
    if business.is_empty() { "/api/agent".into() } else { format!("/api/businesses/{}/agent", enc(business)) }
}

/// Percent-encodes a path or query component.
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn cookie_value<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    let pair = header.split(';').next()?.trim();
    let (k, v) = pair.split_once('=')?;
    (k.trim() == name).then(|| v.trim())
}

fn session_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/OpenRecord/session"))
}

/// A server address as typed, made into the base URL the client calls: HTTPS,
/// or plain HTTP only for a server on this Mac. A bare host gets the scheme
/// that fits it. Credentials, paths, queries and fragments are refused, so the
/// session cookie only ever goes to the host the person named.
pub fn server_url(typed: &str) -> Result<String, String> {
    let t = typed.trim().trim_end_matches('/');
    if t.is_empty() {
        return Err("Enter the server's address, such as app.example.com.".into());
    }
    let local = |host: &str| matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    let (scheme, rest) = match t.split_once("://") {
        Some((s, r)) => (s.to_lowercase(), r),
        None => (if local(t.split(':').next().unwrap_or(t)) { "http".into() } else { "https".to_string() }, t),
    };
    if rest.is_empty() || rest.contains(['/', '?', '#', '@', ' ', '\\']) {
        return Err("Use only the server's address, such as app.example.com.".into());
    }
    let host = match rest.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        Some(_) if !rest.starts_with('[') => return Err("That port is not a number.".into()),
        _ => rest,
    };
    match scheme.as_str() {
        "https" => Ok(format!("https://{rest}")),
        "http" if local(host) => Ok(format!("http://{rest}")),
        "http" => Err("A server that is not on this Mac must use https.".into()),
        _ => Err("The address must start with https://.".into()),
    }
}

/// Forgets the saved session, as when the app is pointed at another server.
pub fn forget_saved_session() {
    save_session(None);
}

fn load_session() -> Option<String> {
    if std::env::var_os("OPENRECORD_NO_SESSION").is_some() {
        return None;
    }
    let s = std::fs::read_to_string(session_path()?).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn save_session(value: Option<&str>) {
    if std::env::var_os("OPENRECORD_NO_SESSION").is_some() {
        return;
    }
    let Some(path) = session_path() else { return };
    match value {
        Some(v) => {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if std::fs::write(&path, v).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
                }
            }
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// A random v4 UUID for request and conversation ids, from the OS's entropy.
pub fn uuid() -> String {
    let mut b = [0u8; 16];
    let ok = std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_ok();
    if !ok {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        b = (t ^ (std::process::id() as u128) << 64).to_le_bytes();
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_campaign_save_sends_scope_and_expected_revision_and_handles_conflicts() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        for conflict in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut bytes = Vec::new();
                let header_end = loop {
                    let mut b = [0; 1024]; let n = socket.read(&mut b).unwrap();
                    assert!(n > 0); bytes.extend_from_slice(&b[..n]);
                    if let Some(i) = bytes.windows(4).position(|b| b == b"\r\n\r\n") { break i+4; }
                };
                let headers = String::from_utf8(bytes[..header_end].to_vec()).unwrap();
                assert!(headers.starts_with("POST /api/businesses/business-1/campaigns HTTP/1.1"));
                let len: usize = headers.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap();
                while bytes.len() < header_end+len { let mut b=[0;1024]; let n=socket.read(&mut b).unwrap(); assert!(n>0); bytes.extend_from_slice(&b[..n]); }
                let body: Value=serde_json::from_slice(&bytes[header_end..header_end+len]).unwrap();
                assert_eq!(body["id"],"campaign-1"); assert_eq!(body["revision"],3); assert_eq!(body["brief"]["title"],"Audit campaign");
                let payload = if conflict { json!({"_tag":"CampaignRevisionConflict"}) } else { json!({"campaign":{"id":"campaign-1","revision":4,"brief":body["brief"]}}) }.to_string();
                write!(socket,"HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",if conflict {"409 Conflict"} else {"200 OK"},payload.len(),payload).unwrap();
            });
            let client=Client { base:format!("http://{address}"),agent:ureq::AgentBuilder::new().timeout(Duration::from_secs(5)).build(),session:std::sync::Arc::new(std::sync::Mutex::new(None)) };
            let result=client.save_campaign("business-1","campaign-1",3,json!({"title":"Audit campaign"}));
            server.join().unwrap();
            if conflict { assert!(matches!(result,Err(ApiError::Status(409,_)))); }
            else { let saved=result.unwrap(); assert_eq!(saved.revision,4); assert_eq!(saved.title,"Audit campaign"); }
        }
    }

    #[test]
    #[ignore = "requires the local API and demo seed; run with OPENRECORD_NO_SESSION=1"]
    fn live_api_campaign_briefs_and_runs_decode() {
        assert!(std::env::var_os("OPENRECORD_NO_SESSION").is_some(), "isolate the test session");
        let c = Client::new(std::env::var("OPENRECORD_API_URL").unwrap_or_else(|_| "http://localhost:3001".into()));
        c.signin("demo@northstar.test", "password123").expect("demo sign-in");
        let businesses = c.businesses().expect("businesses");
        assert!(!businesses.is_empty());
        let mut count = 0;
        for b in businesses.iter().take(5) {
            for campaign in c.campaigns(&b.id).expect("campaign briefs") {
                assert!(campaign.brief.is_object());
                assert_eq!(campaign.brief["title"].as_str(), Some(campaign.title.as_str()));
                c.campaign_runs(&b.id, &campaign.id).expect("campaign runs");
                count += 1;
            }
        }
        c.signout().expect("sign-out");
        eprintln!("Live campaign reads completed: {count} briefs and their run lists");
    }

    #[test]
    fn reads_adapter_run_status_and_next_move() {
        let run: CampaignRun = serde_json::from_value(json!({"campaignRevision":3,"status":"WAITING_FOR_APPROVAL","stale":false,"tasks":[{"title":"Landing page","state":"WAITING_FOR_APPROVAL","nextMove":"Review the exact change"}]})).unwrap();
        assert_eq!(run.tasks[0].next,"Review the exact change");
        assert_eq!(run.status,"WAITING_FOR_APPROVAL");
    }

    #[test]
    fn reads_a_campaign_brief_as_the_list_nests_it() {
        let c = campaign(&serde_json::json!({
            "id": "c1", "revision": 3, "updated_at": "2026-11-10T08:00:00Z", "created_by_actor": "ASSISTANT",
            "brief": { "title": "Pricing guide", "status": "ACTIVE", "goal": "More trials", "audience": "", "owner": "Maya",
                "launchDate": "2026-11-01", "reviewDate": "2026-11-20", "decision": "UNDECIDED",
                "tasks": [{ "id": "t1", "title": "Publish", "owner": "Maya", "due": "2026-11-02", "channel": "WEBSITE", "status": "DONE" },
                          { "id": "t2", "title": "Email", "owner": "", "due": "", "channel": "EMAIL", "status": "BLOCKED" }],
                "distribution": { "primaryChannel": "Website", "funnelStage": "CONVERSION", "motion": "OWNED", "budget": "$500" } }
        }));
        assert_eq!((c.title.as_str(), c.status.as_str(), c.revision, c.updated_at.as_deref()), ("Pricing guide", "ACTIVE", 3, Some("2026-11-10T08:00:00Z")));
        assert_eq!((c.funnel_stage.as_str(), c.budget.as_str(), c.done()), ("CONVERSION", "$500", (1, 2)));
        let b = c.blockers();
        assert!(b.contains(&"Choose an audience".to_string()));
        assert!(b.contains(&"Email: assign an owner and due date".to_string()));
        assert!(b.contains(&"Email: blocked".to_string()));
        assert!(c.review_due("2026-11-20") && !c.review_due("2026-11-19"));
    }

    #[test]
    fn reads_the_session_cookie() {
        assert_eq!(cookie_value("or_session=abc; Path=/; HttpOnly", "or_session"), Some("abc"));
        assert_eq!(cookie_value("other=1; Path=/", "or_session"), None);
    }

    #[test]
    fn counts_accept_strings_and_numbers() {
        let o: Overview = serde_json::from_value(json!({ "completed": "6", "unreviewed": 0, "needs_attention": "4" })).unwrap();
        assert_eq!((o.completed, o.unreviewed, o.needs_attention), (6, 0, 4));
    }

    #[test]
    fn uuids_are_v4() {
        let id = uuid();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
    }

}

/// Against a running dev API with the demo seed:
/// `OPENRECORD_NO_SESSION=1 cargo test -- --ignored live_api`.
#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore]
    fn live_api_reads_everything_the_app_shows() {
        let base = std::env::var("OPENRECORD_API_URL").unwrap_or_else(|_| "http://localhost:3001".into());
        let c = Client::new(base);
        c.signin("demo@northstar.test", "password123").expect("signin");
        c.me().expect("me");
        let businesses = c.businesses().expect("businesses");
        assert!(!businesses.is_empty());
        let b = &businesses[0].id;
        let overview = c.overview(b).expect("overview");
        let issues = c.issues(b).expect("issues");
        let channels = c.channels(b).expect("channels");
        let campaigns = c.campaigns(b).expect("campaigns");
        for i in issues.iter().take(5) {
            let (d, complete) = c.answer(b, &i.claim_id).expect("answer detail");
            assert!(complete, "facts and actions for {}", i.claim_id);
            eprintln!("answer {}: state {}, verdict {:?}, {} linked facts, {} sources, {} active facts, {} actions", i.claim_id, d.issue.state, d.issue.verdict, d.issue.facts.len(), d.issue.citation_evidence.len(), d.facts.len(), d.actions.len());
        }
        let books = c.playbooks(Some(b)).expect("playbooks");
        assert!(books.iter().any(|p| p.built_in), "built-in playbooks");
        eprintln!("playbooks: {:?}", books.iter().map(|p| p.name.as_str()).collect::<Vec<_>>());
        let f = c.followups(b).expect("follow-ups");
        eprintln!("follow-ups: {:?}, {} reviews", f.policy, f.wakes.len());
        let decisions = c.decisions().expect("decisions");
        let chats = c.chats().expect("chats");
        for days in crate::insights::PERIODS {
            let i = c.insights(b, days).expect("insights");
            assert!(i.analytics.is_ok(), "analytics for {days} days: {:?}", i.analytics);
            if days == 30 {
                eprintln!("insights: analytics {:?}, goal {:?}, {} initiatives, health {:?}, search {:?}", i.analytics.as_ref().map(|a| (a.checks, a.daily.len())), i.goal.as_ref().map(Option::is_some), i.initiatives.len(), i.health, i.search);
            }
        }
        eprintln!(
            "{} businesses, overview {overview:?}, {} issues, {} channels, {} campaigns, {} decisions, {} chats",
            businesses.len(), issues.len(), channels.len(), campaigns.len(), decisions.len(), chats.len()
        );
        if let Some(chat) = chats.iter().find(|ch| ch.business_id.is_some()) {
            let conv = c.conversation(chat.business_id.as_deref().unwrap(), Some(&chat.id)).expect("conversation").expect("exists");
            eprintln!("chat {:?}: {} messages, revision {}", conv.title, conv.messages.len(), conv.revision);
        }
        // Every chat's messages decode with their steps, sources and decisions.
        let mut parts = (0, 0, 0, 0);
        for chat in chats.iter().filter(|ch| ch.business_id.is_some()).take(10) {
            let conv = c.conversation(chat.business_id.as_deref().unwrap(), Some(&chat.id)).expect("conversation");
            for m in conv.iter().flat_map(|cv| cv.messages.iter()) {
                parts = (parts.0 + m.activity.len(), parts.1 + m.citations.len(), parts.2 + m.decisions.len(), parts.3 + usize::from(m.inference.is_some()));
            }
        }
        eprintln!("messages: {} steps, {} sources, {} decisions, {} with a model", parts.0, parts.1, parts.2, parts.3);
        if let Some(chat) = chats.iter().find(|ch| ch.business_id.is_some()) {
            let shares = c.shares(chat.business_id.as_deref().unwrap(), &chat.id).expect("shares");
            eprintln!("shares for {}: {}", chat.id, shares.len());
        }
        eprintln!("archived chats: {}", c.archived_chats().expect("archived chats").len());
        let me = c.identity().expect("identity");
        assert!(!me.account_id.is_empty());
        let notes = c.memory(b).expect("memory");
        let cat = c.providers().expect("providers");
        eprintln!(
            "settings: {} memory notes, {} computers, providers {:?}",
            notes.len(),
            cat.bridges.len(),
            cat.instances.iter().map(|i| (i.name.as_str(), i.status(), i.model_count())).collect::<Vec<_>>()
        );
        let models = c.catalog().expect("catalog");
        eprintln!("models: {:?}", models.iter().map(|m| (&m.value, &m.name, &m.brand)).collect::<Vec<_>>());
        // An unknown request has an empty journal, not an error.
        let events = c.progress(&uuid(), 0);
        eprintln!("progress for an unknown request: {:?}", events.as_ref().map(Vec::len));
        c.signout().expect("signout");
        assert_eq!(c.me(), Err(ApiError::Unauthorized));
    }

    #[test]
    #[ignore]
    fn live_api_reattaches_and_stops_requests() {
        let base = std::env::var("OPENRECORD_API_URL").unwrap_or_else(|_| "http://localhost:3001".into());
        let c = Client::new(base);
        c.signin("demo@northstar.test", "password123").expect("signin");
        // A reopened chat asks for a turn still in flight; most have none.
        for chat in c.chats().expect("chats").iter().take(20) {
            if let Some(p) = c.pending_request(&chat.id).expect("pending request") {
                eprintln!("chat {} has request {} in flight or failed", chat.id, p.request_id);
            }
        }
        // Stopping a request that is not this person's is refused, never applied elsewhere.
        let r = c.cancel_request(&uuid());
        assert!(matches!(r, Err(ApiError::Status(404, _))), "cancel of an unknown request: {r:?}");
        c.signout().expect("signout");
    }
}

#[cfg(test)]
mod server_tests {
    use super::server_url;

    #[test]
    fn a_server_address_is_https_unless_it_is_this_mac() {
        assert_eq!(server_url("app.example.com"), Ok("https://app.example.com".into()));
        assert_eq!(server_url(" https://app.example.com/ "), Ok("https://app.example.com".into()));
        assert_eq!(server_url("localhost:3001"), Ok("http://localhost:3001".into()));
        assert_eq!(server_url("http://127.0.0.1:3001"), Ok("http://127.0.0.1:3001".into()));
        assert!(server_url("http://app.example.com").is_err());
        assert!(server_url("ftp://app.example.com").is_err());
        assert!(server_url("https://user:pass@app.example.com").is_err());
        assert!(server_url("https://app.example.com/path").is_err());
        assert!(server_url("app.example.com:port").is_err());
        assert!(server_url("").is_err());
    }
}

/// Why an agent turn stopped, in words the person can act on. The API stores
/// the reason on the request (`failureReason`); None for anything else.
pub fn turn_failure(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "PAYMENT_REQUIRED" => "The hosted model's provider account has run out of credit or billing. Add billing for it, or pick your own model under the chat box.",
        "UNCONFIGURED" => "No agent model was ready for this message. Pick one under the chat box, or connect a provider in Settings → Agent.",
        "UNAVAILABLE" => "The model didn't answer. Try again, or pick another model under the chat box.",
        "RATE_LIMITED" => "The model is limiting requests right now. Try again in a minute.",
        "TIMEOUT" => "The model took too long to answer. Try again, or ask for one part at a time.",
        "CONTEXT_LIMIT" => "This chat has grown too long for the model. Start a new chat, or branch from an earlier reply.",
        "TOOL_LIMIT" => "The agent ran out of steps before it could answer. Ask for one part at a time.",
        "SPEND_LIMIT" => "This account reached its spending limit on the hosted model. It resets at midnight UTC, or on the 1st for the monthly limit. Until then, pick your own model under the chat box.",
        "MALFORMED" => "The model's answer couldn't be read. Try again, or pick another model.",
        "INTERRUPTED" => "The agent stopped before it finished, because the server restarted. Send it again.",
        "QUEUE_EXPIRED" => "The request waited too long to start. Send it again.",
        _ => return None,
    })
}

#[cfg(test)]
mod calendar_tests {
    use super::read_calendar;
    use serde_json::json;

    #[test]
    fn reads_a_week_by_day_campaign_dates_first_and_approves_only_planned_items() {
        let now = crate::format::now();
        let day = |t: i64| crate::format::local_day_time(t).0;
        let iso = |t: i64| format!("{}Z", crate::format::iso_date(t) + "T" + &format!("{:02}:{:02}:00", t.rem_euclid(86_400) / 3600, t.rem_euclid(3600) / 60));
        let soon = now + 3600;
        let later = now + 7200;
        let v = json!({
            "items": [
                { "id": "b", "kind": "PUBLISH_POST", "channel": "linkedin", "status": "PROPOSED", "at": iso(later), "title": "Later", "text": "" },
                { "id": "a", "kind": "PUBLISH_POST", "channel": "linkedin", "status": "PROPOSED", "at": iso(soon), "title": "Soon", "text": "" },
                { "id": "c", "kind": "PUBLISH_POST", "channel": "linkedin", "status": "SCHEDULED", "at": iso(later), "title": "Already", "text": "" },
                { "id": "d", "kind": "PUBLISH_POST", "channel": "linkedin", "status": "PROPOSED", "at": iso(now - 600), "title": "Past", "text": "" }
            ],
            "campaignItems": [{ "campaignId": "k", "campaignTitle": "Spring", "kind": "DELIVERABLE", "title": "Write it", "channel": "SOCIAL", "status": "TODO", "date": day(soon) }],
            "unscheduled": [{ "id": "u", "kind": "PUBLISH_POST", "channel": "linkedin", "status": "PROPOSED", "at": iso(now), "title": "No time", "text": "" }]
        });
        let cal = read_calendar(&v, crate::format::week_start(now, 0));
        let same_day: Vec<&str> = cal.items.iter().filter(|i| i.day == day(soon) && i.day == day(later)).map(|i| i.title.as_str()).collect();
        if day(soon) == day(later) {
            assert_eq!(same_day.first().copied(), Some("Write it"), "a campaign date comes before timed items on its day");
        }
        let mut planned = cal.planned(now);
        planned.sort();
        assert_eq!(planned, vec!["a", "b"], "only proposed items with a time still ahead");
        assert_eq!(cal.unscheduled.len(), 1);
    }
}

#[cfg(test)]
mod turn_failure_tests {
    use super::{ApiError, turn_failure};

    #[test]
    fn a_stopped_turn_says_why_and_what_to_do() {
        assert!(ApiError::Status(503, "PAYMENT_REQUIRED".into()).message().contains("billing"));
        assert!(ApiError::Status(503, "CONTEXT_LIMIT".into()).message().contains("new chat"));
        for r in ["UNCONFIGURED", "UNAVAILABLE", "RATE_LIMITED", "TIMEOUT", "TOOL_LIMIT", "SPEND_LIMIT", "MALFORMED", "INTERRUPTED", "QUEUE_EXPIRED"] {
            assert!(turn_failure(r).is_some(), "{r} has no message");
        }
        // Anything else keeps the general message.
        assert_eq!(ApiError::Status(500, "boom".into()).message(), "The server could not complete the request. Try again shortly.");
        assert!(
            ApiError::Offline("refused".into())
                .message_for_server("http://localhost:3001")
                .contains("localhost:3001")
        );
    }
}

#[cfg(test)]
mod rollback_tests {
    use super::Rollback;

    #[test]
    fn an_undo_says_what_changed_and_what_stayed() {
        let parse = |v: serde_json::Value| serde_json::from_value::<Rollback>(v).expect("rollback");
        assert_eq!(parse(serde_json::json!({ "removedMessages": 2 })).summary(), "Undone.");
        let r = parse(serde_json::json!({
            "removedMessages": 4,
            "withdrawn": [{ "type": "WORDPRESS_CHANGE", "id": "a" }, { "type": "MARKETING_STRATEGY", "id": "b" }],
            "keptCards": [{ "type": "WORDPRESS_CHANGE", "id": "c", "status": "PUBLISHED" }],
            "restoredArtifacts": [{ "id": "d", "title": "Pricing page", "version": 4, "restoredFrom": 1 }],
            "archivedArtifacts": [], "keptArtifacts": [], "stoppedTasks": 1
        }));
        assert_eq!(r.removed_messages, 4);
        assert_eq!(r.summary(), "Undone. OpenRecord withdrew 2 pending items, put 1 piece back as it was and stopped 1 helper. 1 item stayed because it was already decided or edited since.");
        assert!(!r.summary().contains('·'));
    }
}
