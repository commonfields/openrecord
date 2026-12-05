import { prospectDeclarations, dispatchProspecting } from "./prospecting.js"
import { distributionDeclarations, dispatchDistribution } from "./campaign-distribution.js"
// One registry for every tool the agent can call. Each entry declares what the
// tool may do (read, save working memory, or propose work), whether repeating
// it is safe, and how it is labelled in run progress. Dispatch is closed: a
// name that is not here never reaches a repository.
//
// No entry can approve, publish or execute. "propose" tools only save pending
// work a person decides on, and every one of them deduplicates on the server:
// a pending proposal of the same kind, or a server-derived idempotency key.
// That makes a retried or resumed run safe without trusting model input.
import { Effect, Schema } from "effect"
import { blankDeclaration, leaveBlankFor } from "./agent-blanks.js"
import { dispatchInsider, insiderDeclarations } from "./insider-knowledge.js"
import { planDeclaration, updatePlan } from "./agent-plan.js"
import { campaignPublicationDeclarations, dispatchCampaignPublication } from "./campaign-publication.js"
import { campaignResultsDeclarations, dispatchCampaignResults } from "./campaign-results.js"
import { dispatchStrategy, strategyDeclarations } from "./marketing-strategy.js"
import { channelDeclarations, dispatchChannel } from "./campaign-channels.js"
import { AgentProposalRepository } from "@openrecord/db"
import { dispatchGrowthProposal, growthProposalDeclarations } from "./agent-growth-tools.js"
import { acquisitionProposalDeclarations, dispatchAcquisitionProposal } from "./agent-acquisition-proposals.js"
import { dispatchDraftTool, draftDeclarations } from "./agent-drafts.js"
import { AGENT_TOOLS, AgentInvalidInput, AgentUnknownTool, runAgentTool, type AgentToolDeps, type AgentToolResult } from "./agent-tools.js"
import { AgentNotInScope } from "./agent-tool-errors.js"
import { AgentModelError } from "./agent-model.js"
import { diagnoseMarketingProblems, firstImprovementDeclarations, proposeFirstImprovement, type AgentOrigin } from "./agent-first-improvement.js"
import { STARTS_WORK } from "./agent-session-tools.js"
import { dispatchInvestigation, investigationDeclarations } from "./agent-investigation-tools.js"
import { dispatchExecutionTool, executionDeclarations } from "./agent-execution-tools.js"
import { dispatchMemory, memoryDeclarations } from "./business-memory.js"
import { nativeToolsDeclarations, dispatchNativeTools } from "./native-tools.js"
import { RESEARCH_SAVES, dispatchResearch, researchDeclarations } from "./research/tools.js"
import { dispatchWordPress, wordpressDeclarations } from "./wordpress.js"
import { dispatchWebflow, webflowDeclarations } from "./webflow.js"
import { dispatchMcpClient, mcpClientDeclarations } from "./mcp-client.js"
import { decisionFeedbackDeclarations, dispatchDecisionFeedback } from "./decision-feedback.js"
import { connectionDeclarations, ConnectionInput, requestConnection } from "./connection-requests.js"
import { capabilitySignalDeclarations, dispatchCapabilitySignal } from "./capability-signals.js"
import { campaignDraftDeclarations, draftMarketingCampaign } from "./campaign-agent.js"
import { campaignRunDeclarations, dispatchCampaignRun } from "./campaign-engine.js"
import { campaignOutcomeDeclarations, dispatchCampaignOutcome } from "./campaign-outcome.js"
import { campaignRevisionDeclarations, reviseCampaign } from "./campaign-revisions.js"
import { accountActionDeclarations, dispatchAccountAction } from "./account-actions.js"
import { calendarDeclarations, dispatchCalendar } from "./content-calendar.js"
import { artifactDeclarations, dispatchArtifact } from "./artifacts.js"

/** "record" saves unverified internal memory; "delegate" starts a helper turn. */
export type ToolEffect = "read" | "propose" | "delegate" | "record"
export interface ToolContext {
  readonly accountId: string; readonly userId: string; readonly businessId: string
  readonly origin?: AgentOrigin | undefined
}
export interface ToolDeclaration { readonly name: string; readonly description: string; readonly parametersJsonSchema: unknown }
export interface AgentToolSpec {
  readonly declaration: ToolDeclaration
  readonly effect: ToolEffect
  /** "safe": a read, free to repeat. "deduplicated": the server returns the saved result on repeat. */
  readonly replay: "safe" | "deduplicated"
  /** Workflow-only tools are declared only inside their workflow's turn. */
  readonly scope: "general" | "workflow"
  readonly run: (ctx: ToolContext, args: unknown) => Effect.Effect<AgentToolResult, unknown, AgentToolDeps>
}

const ProposeCheck = Schema.Struct({ questionId: Schema.UUID })
const proposeCheckRun = (ctx: ToolContext, args: unknown) => Effect.gen(function*() {
  yield* Effect.logInfo("agent proposal invoked").pipe(Effect.annotateLogs({ account_id: ctx.accountId, business_id: ctx.businessId, tool: "propose_check_run", invoked_at: new Date().toISOString() }))
  const parsed = yield* Schema.decodeUnknown(ProposeCheck, { onExcessProperty: "error" })(args)
  const proposal = yield* (yield* AgentProposalRepository).propose({ accountId: ctx.accountId, businessId: ctx.businessId, kind: "REQUEST_CHECK", questionId: parsed.questionId,
    message: "Assistant-proposed re-check. Review question, provider, model and cost before approval.", proposer: "assistant-v1", proposedByUserId: ctx.userId })
  return { summary: "Re-check proposed; approval required", citations: [{ kind: "question", id: parsed.questionId, text: "Proposed buyer question" }],
    data: { proposalId: proposal.id, status: proposal.status, questionId: proposal.questionId, executed: false } } satisfies AgentToolResult
})

const declared = (list: ReadonlyArray<ToolDeclaration>, name: string) => list.find(d => d.name === name)!
export const AGENT_TOOL_SPECS: ReadonlyArray<AgentToolSpec> = [
  ...prospectDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: declaration.name === "read_prospects" || declaration.name === "read_outreach_results" ? "read" : declaration.name.startsWith("prepare_") || declaration.name.startsWith("propose_") ? "propose" : "record", replay: declaration.name === "read_prospects" || declaration.name === "read_outreach_results" ? "safe" : "deduplicated", scope: "general", run: (ctx,args) => dispatchProspecting(ctx,declaration.name,args) })),
  ...distributionDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: declaration.name === "prepare_campaign_distribution" ? "propose" : "read", replay: declaration.name === "prepare_campaign_distribution" ? "deduplicated" : "safe", scope: "general", run: (ctx, args) => dispatchDistribution(ctx, declaration.name, args) })),
  // A hosted campaign page: link an exact artifact revision, prepare it for approval, read delivery, issue a prelaunch test link.
  ...campaignPublicationDeclarations.map((declaration): AgentToolSpec => {
    const effect = declaration.name === "read_campaign_delivery" ? "read" : declaration.name === "prepare_campaign_publication" ? "propose" : "record"
    return { declaration, effect, replay: effect === "read" ? "safe" : "deduplicated", scope: "general", run: (ctx, args) => dispatchCampaignPublication(ctx, declaration.name, args) }
  }),
  // A tracked link to the campaign page for an email or post the owner sends; nothing is sent.
  ...channelDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "record", replay: "deduplicated", scope: "general", run: (ctx, args) => dispatchChannel(ctx, declaration.name, args) })),
  // The shared marketing strategy: read the approved version, propose the next for the owner.
  ...strategyDeclarations.map((declaration): AgentToolSpec => {
    const effect = declaration.name === "read_marketing_strategy" ? "read" : "propose"
    return { declaration, effect, replay: effect === "read" ? "safe" : "deduplicated", scope: "general", run: (ctx, args) => dispatchStrategy(ctx, declaration.name, args) }
  }),
  // Campaign results and a proposed review with the next experiment, for the owner to decide.
  ...campaignResultsDeclarations.map((declaration): AgentToolSpec => {
    const effect = declaration.name === "read_campaign_results" ? "read" : "propose"
    return { declaration, effect, replay: effect === "read" ? "safe" : "deduplicated", scope: "general", run: (ctx, args) => dispatchCampaignResults(ctx, declaration.name, args) }
  }),
  // Finished pieces of work the person sees rendered beside the chat. A save is a new row or a new version, never a publication.
  ...artifactDeclarations.map((declaration): AgentToolSpec => {
    const reads = declaration.name === "read_artifact" || declaration.name === "list_artifacts"
    return { declaration, effect: reads ? "read" : "record", replay: reads ? "safe" : "deduplicated", scope: "general",
      run: (ctx, args) => dispatchArtifact(ctx, declaration.name, args) }
  }),
  ...campaignRevisionDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "record", replay: "deduplicated", scope: "general",
    run: (ctx, args) => reviseCampaign(ctx, args) })),
  ...campaignRunDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: declaration.name.startsWith("read_") ? "read" : "record",
    replay: declaration.name.startsWith("read_") ? "safe" : "deduplicated", scope: "general",
    run: (ctx, args) => dispatchCampaignRun(ctx, declaration.name, args) })),
  ...campaignOutcomeDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: declaration.name.startsWith("read_") ? "read" : "record",
    replay: declaration.name.startsWith("read_") ? "safe" : "deduplicated", scope: "general",
    run: (ctx, args) => dispatchCampaignOutcome(ctx, declaration.name, args) })),
  ...campaignDraftDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "record", replay: "deduplicated", scope: "general",
    run: (ctx, args) => draftMarketingCampaign(ctx, args) })),
  ...executionDeclarations.map((declaration): AgentToolSpec => ({ declaration,
    effect: declaration.name === "prepare_page_change" ? "propose" : "read",
    replay: declaration.name === "prepare_page_change" ? "deduplicated" : "safe", scope: "general",
    run: (ctx, args) => dispatchExecutionTool(ctx, declaration.name, args) })),
  ...investigationDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "record", replay: "deduplicated", scope: "general",
    run: (ctx, args) => dispatchInvestigation(ctx, declaration.name, args) })),
  ...memoryDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: declaration.name === "recall_memory" ? "read" : "record", replay: declaration.name === "recall_memory" ? "safe" : "deduplicated", scope: "general",
    run: (ctx, args) => dispatchMemory(ctx, declaration.name, args) })),
  // What the team shared about how the business really works: search it, or keep a transcript or notes from the chat.
  ...insiderDeclarations.map((declaration): AgentToolSpec => {
    const reads = declaration.name === "search_insider_knowledge"
    return { declaration, effect: reads ? "read" : "record", replay: reads ? "safe" : "deduplicated", scope: "general",
      run: (ctx, args) => dispatchInsider(ctx, declaration.name, args) }
  }),
  // Research saves what it observed for the business; a repeat on the same day
  // returns the saved observation instead of reading the sources again.
  ...nativeToolsDeclarations.map((declaration): AgentToolSpec => ({ declaration,
    effect: ["call_registered_tool","run_research_fallback","prepare_custom_api_action","call_custom_api_read"].includes(declaration.name) ? "record" : "read",
    replay: ["call_registered_tool","run_research_fallback","prepare_custom_api_action","call_custom_api_read"].includes(declaration.name) ? "deduplicated" : "safe", scope: "general",
    run: (ctx,args) => dispatchNativeTools(ctx,declaration.name,args) })),
  ...researchDeclarations.map((declaration): AgentToolSpec => {
    const saves = RESEARCH_SAVES.has(declaration.name)
    return { declaration, effect: saves ? "record" : "read", replay: saves ? "deduplicated" : "safe", scope: "general",
      run: (ctx, args) => dispatchResearch(ctx, declaration.name, args) }
  }),
  // The owner's verdicts and reasons; the outcome note is working memory, not a decision.
  // Notes about OpenRecord's own tools: a request for a missing capability, or a poor result. Each call is its own note.
  ...capabilitySignalDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "record", replay: "deduplicated", scope: "general",
    run: (ctx, args) => dispatchCapabilitySignal(ctx, declaration.name, args) })),
  // A card asking the person to connect what a task needs; the key never passes through the chat.
  ...connectionDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "record", replay: "deduplicated", scope: "general",
    run: (ctx, args) => Effect.flatMap(Schema.decodeUnknown(ConnectionInput)(args).pipe(Effect.mapError(() => new AgentInvalidInput({ tool: "request_connection" }))), i => requestConnection(ctx, i)) })),
  ...decisionFeedbackDeclarations.map((declaration): AgentToolSpec => ({ declaration,
    effect: declaration.name === "record_outcome_note" ? "record" : "read", replay: declaration.name === "record_outcome_note" ? "deduplicated" : "safe", scope: "general",
    run: (ctx, args) => dispatchDecisionFeedback(ctx, declaration.name, args) })),
  // Outside tool servers the team connected: only tools the server marks read-only are ever called.
  ...mcpClientDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "read", replay: "safe", scope: "general",
    run: (ctx, args) => dispatchMcpClient(ctx, declaration.name, args) })),
  ...wordpressDeclarations.map((declaration): AgentToolSpec => ({ declaration,
    effect: declaration.name === "prepare_wordpress_change" ? "propose" : "read",
    replay: declaration.name === "prepare_wordpress_change" ? "deduplicated" : "safe", scope: "general",
    run: (ctx, args) => dispatchWordPress(ctx, declaration.name, args) })),
  ...webflowDeclarations.map((declaration): AgentToolSpec => ({ declaration,
    effect: declaration.name === "prepare_webflow_change" ? "propose" : "read",
    replay: declaration.name === "prepare_webflow_change" ? "deduplicated" : "safe", scope: "general",
    run: (ctx, args) => dispatchWebflow(ctx, declaration.name, args) })),
  ...accountActionDeclarations.map((declaration): AgentToolSpec => ({ declaration,
    effect: declaration.name === "prepare_account_action" ? "propose" : "read",
    replay: declaration.name === "prepare_account_action" ? "deduplicated" : "safe", scope: "general",
    run: (ctx, args) => dispatchAccountAction(ctx, declaration.name, args) })),
  ...calendarDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "read", replay: "safe", scope: "general",
    run: (ctx, args) => dispatchCalendar(ctx, declaration.name, args) })),
  ...growthProposalDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "propose", replay: "deduplicated", scope: "general",
    run: (ctx, args) => dispatchGrowthProposal(ctx.accountId, ctx.userId, ctx.businessId, args) })),
  ...draftDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "propose", replay: "deduplicated", scope: "general",
    run: (ctx, args) => dispatchDraftTool(ctx.accountId, ctx.userId, ctx.businessId, declaration.name, args) })),
  ...acquisitionProposalDeclarations.map((declaration): AgentToolSpec => ({ declaration, effect: "propose", replay: "deduplicated", scope: "general",
    run: (ctx, args) => dispatchAcquisitionProposal(ctx.accountId, ctx.userId, ctx.businessId, declaration.name, args) })),
  ...AGENT_TOOLS.map((t): AgentToolSpec => ({ declaration: { name: t.name, description: t.description, parametersJsonSchema: t.parameters },
    effect: "read", replay: "safe", scope: "general", run: (ctx, args) => runAgentTool(ctx.accountId, ctx.businessId, t.name, args) })),
  // A question left for the person while the work carries on. Only an INSIDER question is kept (deduplicated while open), for the team to answer.
  { declaration: blankDeclaration, effect: "read", replay: "safe", scope: "general", run: (ctx, args) => leaveBlankFor(ctx, args) },
  // The plan shown beside the work as a checklist; it writes nothing.
  { declaration: planDeclaration, effect: "read", replay: "safe", scope: "general", run: (_ctx, args) => updatePlan(args) },
  { declaration: { name: "propose_check_run", description: "Prepare a REQUEST_CHECK proposal for a stored question. Never executes. Human approval and provider/model selection required.",
      parametersJsonSchema: { type: "object", properties: { questionId: { type: "string", format: "uuid" } }, required: ["questionId"], additionalProperties: false } },
    effect: "propose", replay: "deduplicated", scope: "general", run: proposeCheckRun },
  { declaration: declared(firstImprovementDeclarations, "diagnose_marketing_problems"), effect: "read", replay: "safe", scope: "workflow",
    run: ctx => diagnoseMarketingProblems(ctx.accountId, ctx.businessId) },
  { declaration: declared(firstImprovementDeclarations, "propose_first_improvement"), effect: "propose", replay: "deduplicated", scope: "workflow",
    run: (ctx, args) => proposeFirstImprovement(ctx.accountId, ctx.userId, ctx.businessId, args, ctx.origin) },
]

export const findToolSpec = (name: string) => AGENT_TOOL_SPECS.find(s => s.declaration.name === name)
export const toolEffect = (name: string): ToolEffect => findToolSpec(name)?.effect ?? (STARTS_WORK.has(name) ? "delegate" : "read")
/** Calls that do not depend on each other within one step: reads, helper tasks, and research, whose saved observations are separate rows. */
export const runsTogether = (name: string) => toolEffect(name) !== "propose" && (toolEffect(name) !== "record" || RESEARCH_SAVES.has(name))

export const dispatchToolSpec = (ctx: ToolContext, name: string, args: unknown) => Effect.gen(function*() {
  const spec = findToolSpec(name)
  if (!spec) return yield* Effect.fail(new AgentUnknownTool({ tool: name }))
  return yield* spec.run(ctx, args)
})

/** Short present-tense label for run progress, from the tool name alone. */
const VERBS: Readonly<Record<string, string>> = { read: "Reading", discover: "Listing", propose: "Proposing", draft: "Drafting", prepare: "Preparing", compare: "Comparing", diagnose: "Diagnosing",
  delegate: "Delegating", message: "Messaging", cancel: "Cancelling", list: "Listing", search: "Searching", audit: "Auditing", open: "Opening", record: "Recording" }
export const toolLabel = (name: string, args?: unknown) => {
  const named = webLabel(name, args)
  if (named) return named
  const [verb = "", ...rest] = name.split("_")
  return `${VERBS[verb] ?? "Running"} ${rest.join(" ")}`.trim()
}

/** The site a web tool was pointed at, as its host ("tonychen.xyz"). */
const hostOf = (url: unknown) => {
  if (typeof url !== "string" || !url.trim()) return undefined
  try { return new URL(/^[a-z][a-z0-9+.-]*:/i.test(url.trim()) ? url.trim() : `https://${url.trim()}`).hostname.replace(/^www\./, "") || undefined }
  catch { return undefined }
}

/** What a web tool is doing, from its arguments: "Browsing tonychen.xyz", "Searching the web for …". */
const webLabel = (name: string, args: unknown): string | undefined => {
  const a = typeof args === "object" && args !== null ? args as Record<string, unknown> : {}
  const host = hostOf(a["url"])
  switch (name) {
    case "read_web_page": return host ? `Browsing ${host}` : "Browsing a page"
    case "assess_web_page": return host ? `Assessing ${host}` : "Assessing a page"
    case "read_web_pages": {
      const hosts = [...new Set((Array.isArray(a["urls"]) ? a["urls"] : []).map(hostOf).filter((h): h is string => !!h))]
      const n = Array.isArray(a["urls"]) ? a["urls"].length : 0
      if (hosts.length === 1) return n > 1 ? `Browsing ${n} pages on ${hosts[0]}` : `Browsing ${hosts[0]}`
      return n > 1 ? `Browsing ${n} pages` : "Browsing pages"
    }
    case "search_web": {
      const q = typeof a["query"] === "string" ? a["query"].trim().replace(/\s+/g, " ") : ""
      return q ? `Searching the web for “${q.length > 60 ? `${q.slice(0, 59)}…` : q}”` : "Searching the web"
    }
    case "map_website": return host ? `Mapping ${host}` : "Mapping the website"
    case "crawl_website": return host ? `Crawling ${host}` : "Crawling the website"
    case "audit_website": return host ? `Auditing ${host}` : "Auditing the website"
    case "measure_web_performance": return host ? `Measuring how fast ${host} loads` : "Measuring page speed"
    default: return undefined
  }
}

// Typed tool failures. The model gets a stable code, whether retrying can help
// and what to do next; repository and decoder detail never leaves the server.
export type ToolFailureCode = "UNKNOWN_TOOL" | "INVALID_INPUT" | "NOT_FOUND" | "REFUSED" | "TOOL_FAILED" | "RESULT_TOO_LARGE" | "BUDGET_EXHAUSTED"
export interface ToolFailure { readonly code: ToolFailureCode; readonly retryable: boolean; readonly guidance: string; readonly summary: string }
const FAILURES: Readonly<Record<ToolFailureCode, Omit<ToolFailure, "code">>> = {
  UNKNOWN_TOOL: { retryable: false, summary: "Tool not available for this request", guidance: "This tool is not available in this request. Use only the declared tools." },
  INVALID_INPUT: { retryable: true, summary: "Request refused: invalid tool input", guidance: "The arguments did not match the tool schema. Correct them once, using only declared properties and IDs returned by earlier tools." },
  NOT_FOUND: { retryable: false, summary: "Referenced evidence not found in this business", guidance: "The referenced item does not exist in this business. Do not guess IDs; use IDs returned by tools." },
  REFUSED: { retryable: false, summary: "Request refused by the server", guidance: "The server refused this request in its current state. Explain what is missing instead of retrying." },
  TOOL_FAILED: { retryable: true, summary: "Evidence temporarily unavailable", guidance: "The evidence store did not answer. You may retry once; otherwise say the evidence is unavailable." },
  RESULT_TOO_LARGE: { retryable: true, summary: "Evidence exceeds context limit; request a smaller selection", guidance: "The result is too large. Request a smaller selection with a lower limit or a specific ID." },
  BUDGET_EXHAUSTED: { retryable: false, summary: "Not run: tool budget for this request used up", guidance: "The tool budget for this request is used up. Answer from the evidence already read and say what was not checked." },
}
export const toolFailure = (code: ToolFailureCode): ToolFailure => ({ code, ...FAILURES[code] })
export const classifyToolFailure = (e: unknown): ToolFailure => {
  const tag = (e as { _tag?: string } | null)?._tag
  if (e instanceof AgentUnknownTool) return toolFailure("UNKNOWN_TOOL")
  if (e instanceof AgentInvalidInput || tag === "ParseError") return toolFailure("INVALID_INPUT")
  if (e instanceof AgentNotInScope) return toolFailure("NOT_FOUND")
  if (tag === "CampaignRevisionRefused") return { ...toolFailure("REFUSED"), guidance: "Read the current campaign. Edits require its current revision, DRAFT stage, unfinished tasks and no linked delivery proposals. Do not overwrite stale content or retry unchanged inputs. Explain the blocker or offer a separately named alternative." }
  if (tag === "ChannelRefused") return { ...toolFailure("REFUSED"), guidance: `Link refused: ${(e as { reason?: string }).reason ?? "unknown"}. A tracked link is for an email or post deliverable of the same campaign as a prepared or live page. Read read_campaign_delivery; do not retry unchanged inputs.` }
  if (tag === "StrategyRefused") return { ...toolFailure("REFUSED"), guidance: `Strategy refused: ${(e as { reason?: string }).reason ?? "unknown"}. StaleStrategy means another version was approved: read read_marketing_strategy and write against it. StrategyAlreadyWaiting means the owner has not decided the last proposal. Do not retry unchanged inputs.` }
  if (tag === "CampaignReviewRefused") return { ...toolFailure("REFUSED"), guidance: `Review refused: ${(e as { reason?: string }).reason ?? "unknown"}. EvidenceInsufficient means only INCONCLUSIVE fits the recorded evidence; ReviewAlreadyWaiting means the owner has not decided the last one. Read read_campaign_results; do not retry unchanged inputs.` }
  if (tag === "PublicationRefused") return { ...toolFailure("REFUSED"), guidance: `Publication refused: ${(e as { reason?: string }).reason ?? "unknown"}. Read current campaign delivery and artifact revisions. Do not retry unchanged inputs or bypass prelaunch testing or operator approval.` }
  if (tag === "CampaignMeasurementRefused") return { ...toolFailure("REFUSED"), guidance: `Refused: ${(e as { reason?: string }).reason ?? "unknown"}${(e as { bindingId?: string }).bindingId ? ` (existing binding ${(e as { bindingId?: string }).bindingId})` : ""}. Read read_campaign_outcome and the opportunity's plan. A bound deliverable is never rebound silently; only an operator can dissolve a binding. Do not retry unchanged inputs.` }
  if (tag === "DistributionRefused") return { ...toolFailure("REFUSED"), guidance: `Distribution refused: ${(e as { reason?: string }).reason ?? "unknown"}. Read the current campaign run, artifact binding and observed landing page. Do not bypass approval, replace a binding or retry unchanged inputs.` }
  if (tag === "CampaignRunRefused") return { ...toolFailure("REFUSED"), guidance: `Refused: ${(e as { reason?: string }).reason ?? "unknown"}. The campaign run is stale, cancelled, too large or has a conflicting delivery link, or the change is not a pending change prepared for this run. Read its current run and brief. Do not replay external work, replace links or retry unchanged inputs.` }
  if (tag === "AgentInvestigationConflict") return { ...toolFailure("REFUSED"), guidance: "The investigation state changed. Read read_investigation for its current state_note_id before deciding whether a new state change is still appropriate. Do not blindly retry." }
  if (tag === "GrowthExecutionRefused") {
    const reason = (e as { readonly reason?: string }).reason
    const guidance: Readonly<Record<string, string>> = {
      ExecutionNotConfigured: "Connected execution is not configured. Ask the operator to configure the repository connection; do not claim a change was prepared.",
      RepositoryNotPermitted: "The connected repository is not allowed by the server. Ask an administrator to review the connection.",
      InitiativeNotApproved: "The initiative must be approved by a person before preparing a connected change.",
      PathNotPermitted: "The page is outside the connected repository's allowed paths. Ask the operator to review the connection.",
      NotApplicable: "The supported noindex change cannot be safely applied to this file. Do not guess another change.",
      ExecutionAlreadyOpen: "A connected change is already open. Read its current state before proposing another.",
      PageAlreadyExists: "A file already exists at that path. CREATE_PAGE never overwrites: choose a new path, or edit the existing page with another kind.",
    }
    return { ...toolFailure("REFUSED"), guidance: guidance[reason ?? ""] ?? toolFailure("REFUSED").guidance }
  }
  if (tag === "WordPressRefused") {
    const reason = (e as { readonly reason?: string }).reason ?? ""
    const guidance: Readonly<Record<string, string>> = {
      WordPressNotConnected: "No WordPress site is connected. Ask the person to connect it on the Channels page; offer the change as a draft meanwhile.",
      WordPressCredentialRefused: "WordPress no longer accepts the connected application password. Ask the person to reconnect it on the Channels page.",
      WordPressNotConfigured: "WordPress connections are not switched on for this server.",
      SeoPluginMissing: "The site has no Yoast or Rank Math, so the SEO title and description cannot be set. Offer to change the page title instead.",
      NothingToChange: "That is already what the page says. Read it again before preparing a different change.",
      SiteNOT_FOUND: "That page or post was not found. List the pages or posts and use an ID from the result.",
    }
    return { ...toolFailure("REFUSED"), guidance: guidance[reason] ?? "The WordPress site refused or could not answer. Say so plainly; do not retry blindly." }
  }
  if (tag === "WebflowRefused") {
    const reason = (e as { readonly reason?: string }).reason ?? ""
    const guidance: Readonly<Record<string, string>> = {
      WebflowNotConnected: "No Webflow site is connected. Ask the person to connect it on the Channels page; offer the change as a draft meanwhile.",
      WebflowCredentialRefused: "Webflow no longer accepts the connected site token. Ask the person to reconnect it on the Channels page.",
      WebflowNotConfigured: "Webflow connections are not switched on for this server.",
      NothingToChange: "That is already what the page or item says. Read it again before preparing a different change.",
      WebflowNOT_FOUND: "That page, collection or item was not found. Read the site and use an ID from the result.",
      ItemNotLive: "That item is a draft or not published, so it cannot be updated live. Say so; the person publishes it in Webflow first.",
      ItemHasUnpublishedEdits: "That item has edits in Webflow that are not live yet; publishing would push them out too. Ask the person to publish or discard them in Webflow first.",
      FieldNotWritable: "Only text fields can be written. Read the collection and use the slugs of writable fields.",
      SlugChange: "An item's address (slug) is never changed: links to it would break. Change other fields only.",
      MissingFields: "Required values are missing. Read the collection's fields and give name and every required text field.",
      CollectionNeedsOtherFields: "This collection requires a non-text field (an image, a reference or an option), so the item must be created in Webflow.",
    }
    return { ...toolFailure("REFUSED"), guidance: guidance[reason] ?? "The Webflow site refused or could not answer. Say so plainly; do not retry blindly." }
  }
  if (tag === "AccountActionRefused" || tag === "AdsRefused") {
    const reason = (e as { readonly reason?: string }).reason ?? ""
    const guidance: Readonly<Record<string, string>> = {
      LocalProfileNotConnected: "No Google Business Profile is connected to this business. Ask the person to connect it on the Channels page; offer the reply as text meanwhile.",
      AdsNotConnected: "No Google Ads account is connected to this business. Ask the person to connect it on the Channels page; offer the change as a plan meanwhile.",
      AccountAmbiguous: "The business has several connected accounts or locations. Read them first and pass account.",
      AdsReauthorizationRequired: "The connection needs a new sign-in. Ask the person to reconnect it on the Channels page.",
      NothingToChange: "That is already the current value. Read it again before preparing a different change.",
      SharedBudget: "That campaign uses a shared budget that other campaigns draw on. Say so; the person changes it in Google Ads.",
      BudgetIncreaseTooLarge: "A budget can at most double in one step. Prepare a smaller increase and say when to review the next one.",
      FinalUrlNotOwnSite: "An ad must send people to the business's own website. Use a page on it.",
      GoogleRejected: "Google refused this exact change when checking it (policy, limits or permissions). Revise it (shorter text, no claims Google restricts) or say plainly why it cannot be made.",
      CampaignNotFound: "That campaign was not found. Read the campaigns and use an ID from the result.",
      AdGroupNotFound: "That ad group is not in the campaign. Read the campaign with campaignId to list its ad groups.",
    }
    return { ...toolFailure("REFUSED"), guidance: guidance[reason]
      ?? (/^Ad[A-Z_]+$/.test(reason) ? `The ad breaks Google's limits (${reason.slice(2).toLowerCase().replace(/_/g, " ")}). Fix it and prepare it again.`
      : "The account refused or could not answer. Say so plainly; do not retry blindly.") }
  }
  if (tag === "ArtifactRefused") {
    const reason = (e as { readonly reason?: string }).reason ?? "", edit = (e as { readonly edit?: number }).edit
    const guidance: Readonly<Record<string, string>> = {
      EditNotFound: `Edit ${edit ?? ""} was refused: its find text is not in the artifact's current content. Read the artifact and copy the text exactly, including spaces and line breaks. No edit was saved.`,
      EditAmbiguous: `Edit ${edit ?? ""} was refused: its find text occurs more than once. Include more of the surrounding text so it matches one place. No edit was saved.`,
      NothingToChange: "Nothing would change: give edits or content (not both) that differ from the current version.",
      TooLarge: "The artifact would be longer than one artifact can hold. Shorten it or split it into two artifacts.",
      Stale: "The artifact changed since it was read. Read it again before editing.",
      PageNeedsHtml: "A landing page must be format HTML with the page itself as content: a complete, styled HTML document. Nothing was saved. Write the page as HTML and save it again.",
    }
    return { ...toolFailure("REFUSED"), retryable: reason === "EditNotFound" || reason === "EditAmbiguous" || reason === "PageNeedsHtml", guidance: guidance[reason] ?? toolFailure("REFUSED").guidance }
  }
  if (tag === "InsiderRefused") return { ...toolFailure("REFUSED"), guidance: (e as { reason?: string }).reason === "TooManySources"
    ? "The business already keeps as many insider sources as it can. Ask the person to remove an outdated one in the app first." : "The text is empty. Nothing was saved." }
  if (tag === "MemoryFull") return { ...toolFailure("REFUSED"), guidance: "Business memory is full. Forget an outdated or less useful note with forget_memory first, then save this one." }
  if (tag === "AgentProposalRefused" || tag === "GrowthRefused" || tag === "AcquisitionRefused") return toolFailure("REFUSED")
  return toolFailure("TOOL_FAILED")
}
/** Run-level failures (cancellation, lost lease) stop the run; they are not tool results. */
export const isRunFailure = (e: unknown): e is AgentModelError => e instanceof AgentModelError

/** Something a person decides on, created by a proposal tool. The chat renders
 * each one as an approval card on the reply that created it. */
export interface DecisionRef { readonly type: "CAMPAIGN_PUBLICATION" | "CAMPAIGN_REVIEW" | "MARKETING_STRATEGY" | "AGENT_PROPOSAL" | "GROWTH_OPPORTUNITY" | "WORDPRESS_CHANGE" | "WEBFLOW_CHANGE" | "GITHUB_CHANGE" | "ACCOUNT_ACTION" | "CONNECTION_REQUEST"; readonly id: string }
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
export const decisionRefs = (receipt: Readonly<Record<string, unknown>>): DecisionRef[] => [
  ...(typeof receipt["publicationId"] === "string" && UUID.test(receipt["publicationId"]) ? [{ type: "CAMPAIGN_PUBLICATION" as const, id: receipt["publicationId"] }] : []),
  ...(typeof receipt["marketingStrategyId"] === "string" && UUID.test(receipt["marketingStrategyId"]) ? [{ type: "MARKETING_STRATEGY" as const, id: receipt["marketingStrategyId"] }] : []),
  ...(typeof receipt["campaignReviewId"] === "string" && UUID.test(receipt["campaignReviewId"]) ? [{ type: "CAMPAIGN_REVIEW" as const, id: receipt["campaignReviewId"] }] : []),
  ...(typeof receipt["proposalId"] === "string" && UUID.test(receipt["proposalId"]) ? [{ type: "AGENT_PROPOSAL" as const, id: receipt["proposalId"] }] : []),
  ...(typeof receipt["opportunityId"] === "string" && UUID.test(receipt["opportunityId"]) ? [{ type: "GROWTH_OPPORTUNITY" as const, id: receipt["opportunityId"] }] : []),
  ...(typeof receipt["wordpressChangeId"] === "string" && UUID.test(receipt["wordpressChangeId"]) ? [{ type: "WORDPRESS_CHANGE" as const, id: receipt["wordpressChangeId"] }] : []),
  ...(typeof receipt["webflowChangeId"] === "string" && UUID.test(receipt["webflowChangeId"]) ? [{ type: "WEBFLOW_CHANGE" as const, id: receipt["webflowChangeId"] }] : []),
  ...(typeof receipt["githubChangeId"] === "string" && UUID.test(receipt["githubChangeId"]) ? [{ type: "GITHUB_CHANGE" as const, id: receipt["githubChangeId"] }] : []),
  ...(typeof receipt["accountActionId"] === "string" && UUID.test(receipt["accountActionId"]) ? [{ type: "ACCOUNT_ACTION" as const, id: receipt["accountActionId"] }] : []),
]
/** A task another session ran for this one. The chat renders it as a card linking to that session. */
export type TaskStatus = "RUNNING" | "COMPLETED" | "FAILED" | "CANCELLED" | "INTERRUPTED"
export interface TaskRef { readonly id: string; readonly sessionId: string; readonly title: string; readonly role: string; readonly status: TaskStatus; readonly model?: string }
/** At most ten, first occurrence kept; a later status for the same task replaces the earlier one. */
export const mergeTasks = (refs: Iterable<TaskRef>): TaskRef[] => {
  const seen = new Map<string, TaskRef>()
  for (const r of refs) if (seen.has(r.id) || seen.size < 10) seen.set(r.id, r)
  return [...seen.values()]
}
/** At most ten, first occurrence kept. */
export const mergeDecisions = (refs: Iterable<DecisionRef>): DecisionRef[] => {
  const seen = new Map<string, DecisionRef>()
  for (const r of refs) if (!seen.has(`${r.type}:${r.id}`) && seen.size < 10) seen.set(`${r.type}:${r.id}`, r)
  return [...seen.values()]
}

/** The durable receipt of a proposal tool: identifiers and states only, never evidence text. */
export const proposalReceipt = (result: AgentToolResult): Record<string, string | boolean | number | null> => {
  const data = result.data
  if (data === null || typeof data !== "object") return {}
  return Object.fromEntries(Object.entries(data as Record<string, unknown>).filter(([k, v]) =>
    (/(?:Id|^status|^kind|^saved|^executed|^published|^reusedPendingDraft|^approval)$/.test(k)) &&
    (v === null || typeof v === "boolean" || typeof v === "number" || (typeof v === "string" && v.length <= 120))) as Array<[string, string | boolean | number | null]>)
}
