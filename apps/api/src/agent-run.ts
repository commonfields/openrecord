// Durable agent runs (migration 0040). A run is one attempt to answer one user
// message. Its journal records each model step, every tool invocation with a
// server-generated invocation ID, proposal receipts, verification and the
// terminal outcome. Progress is readable while the run executes, and a run
// that stops early (cancel, provider failure, crash) is settled into the
// conversation as an explicit note naming what was saved and what was not.
import { SqlClient } from "@effect/sql"
import { Effect, Option, Stream } from "effect"
import { AgentModelError } from "./agent-model.js"
import { decisionRefs, mergeDecisions, toolLabel, type ToolEffect } from "./agent-registry.js"
import { mergeArtifacts, type ArtifactRef } from "./artifacts.js"

export type RunEventType = "RUN_STARTED" | "CONTEXT_BUILT" | "MODEL_REQUESTED" | "MODEL_THINKING" | "MODEL_ANSWERING" | "MODEL_STEP" | "TOOL_STARTED" | "TOOL_COMPLETED" | "TOOL_FAILED" | "VERIFICATION" | "RUN_FINISHED"
export type RunStatus = "RUNNING" | "COMPLETED" | "FAILED" | "CANCELLED" | "INTERRUPTED"
export type RunOutcome = "ANSWERED" | "ANSWERED_WITH_GAPS"
export interface RunEvent { readonly type: RunEventType; readonly payload: Record<string, unknown> }

/** Where a run writes its journal. Recording failure stops the run: work that
 * cannot be recorded must not continue. */
export interface RunJournal {
  readonly record: (type: RunEventType, payload: Record<string, unknown>) => Effect.Effect<void, AgentModelError>
  readonly checkpoint?: (finding: { invocationId: string; tool: string; summary: string; excerpt: string }) => Effect.Effect<void, AgentModelError>
  /** Takes the notes the person sent to this run's request since the last call
   * (migration 0087), oldest first. Each note is handed out once. */
  readonly notes?: () => Effect.Effect<ReadonlyArray<RunNote>, AgentModelError>
}
/** A message the person sent while the run was working. */
export interface RunNote { readonly id: string; readonly text: string }
export const noJournal: RunJournal = { record: () => Effect.void }
/** A journal in memory. `pending` holds notes for the run to take, as a person would send them. */
export const memoryJournal = () => {
  const events: RunEvent[] = []
  const pending: RunNote[] = []
  const journal: RunJournal = {
    record: (type, payload) => Effect.sync(() => { events.push({ type, payload }) }),
    notes: () => Effect.sync(() => pending.splice(0)),
  }
  return { events, journal, pending }
}

// Events are bounded so a large citation list can never fail the journal.
const bounded = (payload: Record<string, unknown>) => {
  let text = JSON.stringify(payload)
  if (text.length <= 15000) return text
  const { citations: _citations, ...rest } = payload
  text = JSON.stringify({ ...rest, citationsOmitted: true })
  return text.length <= 15000 ? text : JSON.stringify({ truncated: true, tool: payload["tool"] ?? null, invocationId: payload["invocationId"] ?? null })
}

export const sqlJournal = (sql: SqlClient.SqlClient, runId: string): RunJournal => ({
  checkpoint: finding => sql`INSERT INTO agent_run_findings(run_id,invocation_id,tool,summary,excerpt)
    SELECT id,${finding.invocationId},${finding.tool.slice(0, 100)},${finding.summary.slice(0, 500)},${finding.excerpt.slice(0, 2000)} FROM agent_runs
    WHERE id=${runId} AND status='RUNNING' ON CONFLICT DO NOTHING`.pipe(
      Effect.asVoid, Effect.mapError(() => new AgentModelError({ reason: "UNAVAILABLE" }))),
  notes: () => sql`UPDATE agent_request_notes n SET read_at = now() FROM agent_runs r
    WHERE r.id = ${runId} AND r.status = 'RUNNING' AND n.request_id = r.request_id AND n.account_id = r.account_id AND n.user_id = r.user_id AND n.read_at IS NULL
    RETURNING n.id, n.text, n.created_at`.pipe(
      Effect.map(rows => [...rows].sort((a, b) => new Date(String(a["created_at"])).getTime() - new Date(String(b["created_at"])).getTime())
        .map(r => ({ id: String(r["id"]), text: String(r["text"]) }))),
      Effect.mapError(() => new AgentModelError({ reason: "UNAVAILABLE" }))),
  record: (type, payload) => sql`WITH bumped AS (
      UPDATE agent_runs SET next_seq = next_seq + 1,
        model_steps = model_steps + ${type === "MODEL_STEP" ? 1 : 0}, tool_calls = tool_calls + ${type === "TOOL_STARTED" ? 1 : 0}
      WHERE id = ${runId} AND status = 'RUNNING' RETURNING next_seq - 1 AS seq)
    INSERT INTO agent_run_events(run_id, seq, type, payload) SELECT ${runId}, seq, ${type}, ${bounded(payload)}::jsonb FROM bumped RETURNING seq`.pipe(
    Effect.mapError(() => new AgentModelError({ reason: "UNAVAILABLE" })),
    // A run that is no longer RUNNING was settled elsewhere (cancel or recovery).
    Effect.flatMap(rows => rows.length ? Effect.void : Effect.fail(new AgentModelError({ reason: "CANCELLED" })))),
})

export interface RunScope { readonly accountId: string; readonly userId: string; readonly businessId: string | null }
export const startRun = (scope: RunScope, input: {
  readonly conversationId: string; readonly leaseId: string; readonly requestId: string; readonly objective: string
  readonly workflow: { readonly id: string; readonly version: number } | null; readonly budget: { readonly modelSteps: number; readonly toolCalls: number }
}) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const rows = yield* sql`INSERT INTO agent_runs(conversation_id, account_id, business_id, user_id, request_id, lease_id, objective, workflow)
    VALUES (${input.conversationId}, ${scope.accountId}, ${scope.businessId}, ${scope.userId}, ${input.requestId}, ${input.leaseId}, ${input.objective},
      ${input.workflow === null ? null : JSON.stringify(input.workflow)}::jsonb) RETURNING id`
  const runId = String(rows[0]!["id"])
  const journal = sqlJournal(sql, runId)
  yield* journal.record("RUN_STARTED", { workflow: input.workflow, budget: input.budget })
  return { runId, journal }
})

/** Moves a RUNNING run to its terminal state once; later calls are no-ops. */
export const finishRun = (runId: string, status: Exclude<RunStatus, "RUNNING">, detail: { readonly outcome?: RunOutcome | undefined; readonly reason?: string | undefined; readonly gaps?: ReadonlyArray<string> | undefined } = {}) =>
  Effect.gen(function*() {
    const sql = yield* SqlClient.SqlClient
    yield* sqlJournal(sql, runId).record("RUN_FINISHED", { status, outcome: detail.outcome ?? null, reason: detail.reason ?? null, gaps: detail.gaps ?? [] }).pipe(Effect.ignore)
    yield* sql`UPDATE agent_runs SET status = ${status}, outcome = ${status === "COMPLETED" ? detail.outcome ?? "ANSWERED" : null},
      failure_reason = ${detail.reason ?? null}, finished_at = now(), settled_at = CASE WHEN ${status} = 'COMPLETED' THEN now() END
      WHERE id = ${runId} AND status = 'RUNNING'`
  })

const STOPPED: Readonly<Record<string, string>> = {
  CANCELLED: "Stopped before finishing.",
  INTERRUPTED: "This request was interrupted before it finished.",
  TIMEOUT: "This request timed out before it finished.",
  MALFORMED: "The model returned a response OpenRecord could not use.",
  RATE_LIMITED: "The model provider was rate limited before this request finished.",
  CONTEXT_LIMIT: "This request ran out of context space before it finished.",
  TOOL_LIMIT: "This request used its whole step budget before it finished.",
  SPEND_LIMIT: "This account reached its spending limit on the hosted model. It resets at midnight UTC, or on the 1st for the monthly limit.",
}
type JournalRow = { readonly type: RunEventType; readonly payload: Record<string, unknown> }
const str = (v: unknown) => typeof v === "string" ? v : ""

/** The conversation note for a run that stopped before its reply. Built only
 * from the journal, so it states exactly what was recorded. */
export const interruptionNote = (status: RunStatus, reason: string | null, events: ReadonlyArray<JournalRow>) => {
  const finished = new Set(events.filter(e => e.type === "TOOL_COMPLETED" || e.type === "TOOL_FAILED").map(e => str(e.payload["invocationId"])))
  const completed = events.filter(e => e.type === "TOOL_COMPLETED")
  const saved = [...new Set(completed.filter(e => e.payload["effect"] === "propose").map(e => str(e.payload["summary"])))]
  const memory = [...new Set(completed.filter(e => e.payload["effect"] === "record").map(e => str(e.payload["summary"])))]
  const read = [...new Set(completed.filter(e => e.payload["effect"] === "read" || e.payload["effect"] === "delegate").map(e => str(e.payload["summary"])))]
  const inflight = events.filter(e => e.type === "TOOL_STARTED" && !finished.has(str(e.payload["invocationId"])))
  const lines = [status === "FAILED" ? STOPPED[reason ?? ""] ?? "The model provider failed before this request finished." : STOPPED[status] ?? STOPPED["INTERRUPTED"]!]
  if (saved.length) lines.push(`Saved for your review before stopping: ${saved.join("; ")}.`)
  if (memory.length) lines.push(`Saved as unverified working memory before stopping: ${memory.join("; ")}.`)
  for (const e of inflight) lines.push(e.payload["effect"] === "propose"
    ? `A save was in progress (${toolLabel(str(e.payload["tool"])).toLowerCase()}) and may not have completed. Check open proposals before asking again.`
    : e.payload["effect"] === "record"
      ? "A working-memory save was in progress and may have completed. Read the investigation before continuing; identical notes are reused."
      : `${toolLabel(str(e.payload["tool"]))} did not finish.`)
  if (read.length) lines.push(`Evidence read: ${read.slice(0, 5).join("; ")}.`)
  lines.push(saved.length || inflight.some(e => e.payload["effect"] === "propose")
    ? "No final answer was written. Ask again to continue; saved proposals are reused, not duplicated."
    : "No final answer was written. Ask again to continue.")
  const citations = new Map<string, { kind: string; id: string; text: string }>()
  for (const e of completed) for (const c of (e.payload["citations"] as ReadonlyArray<{ kind: string; id: string; text: string }> | undefined) ?? []) citations.set(`${c.kind}:${c.id}`, c)
  return {
    text: lines.join("\n"),
    citations: [...citations.values()],
    toolCalls: events.filter(e => e.type === "TOOL_COMPLETED" || e.type === "TOOL_FAILED").map(e => ({ tool: str(e.payload["tool"]), summary: str(e.payload["summary"]) })),
    worked: events.some(e => e.type === "TOOL_STARTED"),
    // What the run wrote before it stopped is still there to open.
    artifacts: mergeArtifacts(completed.flatMap(e => (e.payload["artifacts"] as ReadonlyArray<ArtifactRef> | undefined) ?? [])),
    decisions: mergeDecisions(completed.flatMap(e => {
      const receipt = e.payload["receipt"]
      if (e.payload["effect"] === "delegate") return (e.payload["decisions"] as ReadonlyArray<{ type: "CAMPAIGN_PUBLICATION" | "CAMPAIGN_REVIEW" | "MARKETING_STRATEGY" | "AGENT_PROPOSAL" | "CONNECTION_REQUEST" | "GROWTH_OPPORTUNITY" | "WORDPRESS_CHANGE" | "WEBFLOW_CHANGE" | "GITHUB_CHANGE" | "ACCOUNT_ACTION"; id: string }> | undefined) ?? []
      return e.payload["effect"] === "propose" && receipt !== null && typeof receipt === "object" ? decisionRefs(receipt as Record<string, unknown>) : []
    })),
  }
}

/** Settles stopped runs of one conversation. Call inside a transaction that
 * holds the conversation row FOR UPDATE. A RUNNING run whose lease no longer
 * holds was interrupted. A stopped run that did tool work adds its request and
 * an interruption note to the conversation; one that did nothing leaves the
 * conversation unchanged so the message can simply be sent again. */
export const settleRuns = (conversationId: string) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`UPDATE agent_runs r SET status = 'INTERRUPTED', failure_reason = 'INTERRUPTED', finished_at = now()
    FROM agent_conversations c WHERE c.id = r.conversation_id AND r.conversation_id = ${conversationId} AND r.status = 'RUNNING'
      AND (c.lease_id IS DISTINCT FROM r.lease_id OR c.lease_until IS NULL OR c.lease_until <= now())`
  const runs = yield* sql`SELECT id, objective, status, failure_reason FROM agent_runs
    WHERE conversation_id = ${conversationId} AND settled_at IS NULL AND status <> 'RUNNING' ORDER BY started_at`
  if (!runs.length) return 0
  const appended: unknown[] = []
  for (const run of runs) {
    const id = String(run["id"]), status = String(run["status"]) as RunStatus
    if (status !== "COMPLETED") {
      const events = (yield* sql`SELECT type, payload FROM agent_run_events WHERE run_id = ${id} ORDER BY seq`) as unknown as ReadonlyArray<JournalRow>
      const note = interruptionNote(status, run["failure_reason"] === null ? null : String(run["failure_reason"]), events)
      if (note.worked) appended.push({ role: "user", text: String(run["objective"]) },
        { role: "agent", text: note.text, citations: note.citations, toolCalls: note.toolCalls, ...(note.decisions.length ? { decisions: note.decisions } : {}), ...(note.artifacts.length ? { artifacts: note.artifacts } : {}), run: { id, status } })
    }
    yield* sql`UPDATE agent_runs SET settled_at = now() WHERE id = ${id}`
  }
  if (appended.length) yield* sql`UPDATE agent_conversations SET
      messages = (SELECT COALESCE(jsonb_agg(m ORDER BY i), '[]'::jsonb) FROM (
        SELECT m, i FROM jsonb_array_elements(messages || ${JSON.stringify(appended)}::jsonb) WITH ORDINALITY AS e(m, i)
        ORDER BY i DESC LIMIT 200) kept),
      revision = revision + 1, updated_at = now(), expires_at = now() + interval '30 days'
    WHERE id = ${conversationId}`
  return appended.length / 2
})

export type RunView = {
  readonly id: string; readonly status: RunStatus; readonly outcome: RunOutcome | null; readonly failureReason: string | null
  readonly modelSteps: number; readonly toolCalls: number; readonly startedAt: string; readonly finishedAt: string | null
}
const view = (r: Record<string, unknown>): RunView => ({
  id: String(r["id"]), status: String(r["status"]) as RunStatus, outcome: (r["outcome"] as RunOutcome | null) ?? null,
  failureReason: (r["failure_reason"] as string | null) ?? null, modelSteps: Number(r["model_steps"]), toolCalls: Number(r["tool_calls"]),
  startedAt: new Date(r["started_at"] as string).toISOString(), finishedAt: r["finished_at"] ? new Date(r["finished_at"] as string).toISOString() : null,
})

/** The newest run for a client request ID, with journal events after `after`.
 * Scoped to the signed-in user; unknown and foreign requests read as null. */
export const readRunProgress = (scope: { readonly accountId: string; readonly userId: string }, requestId: string, after: number) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const rows = yield* sql`SELECT r.id, r.status, r.outcome, r.failure_reason, r.model_steps, r.tool_calls, r.started_at, r.finished_at
    FROM agent_runs r JOIN account_users au ON au.account_id = r.account_id AND au.user_id = r.user_id
    WHERE r.account_id = ${scope.accountId} AND r.user_id = ${scope.userId} AND r.request_id = ${requestId}
    ORDER BY r.started_at DESC LIMIT 1`
  if (!rows[0]) return { run: null, events: [] }
  const run = view(rows[0])
  const events = yield* sql`SELECT seq, type, payload, created_at FROM agent_run_events WHERE run_id = ${run.id} AND seq > ${after} ORDER BY seq LIMIT 200`
  return { run, events: events.map(e => ({ seq: Number(e["seq"]), type: String(e["type"]) as RunEventType, at: new Date(e["created_at"] as string).toISOString(), payload: e["payload"] as Record<string, unknown> })) }
})

export type ToolEventPayload = { readonly invocationId: string; readonly tool: string; readonly effect: ToolEffect }

const FRAME_MS = 250, KEEPALIVE_MS = 10000, STREAM_LIMIT_MS = 20 * 60000
const frame = (event: string, data: unknown) => `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`

/**
 * A request's run as server-sent events, so a client holds one connection
 * instead of asking again and again: `run` for each journal event after
 * `after`, in order, then one `done` with how the request ended. The request's
 * status is read before the journal on every pass, so every event of a
 * finished run is sent before its `done`. A request that is not the signed-in
 * user's ends at once with NOT_FOUND. A comment line keeps a quiet connection
 * open; a client that reconnects passes the last sequence it saw.
 */
export const streamRunProgress = (scope: { readonly accountId: string; readonly userId: string }, requestId: string, after: number, now: () => number = Date.now) => {
  const started = now()
  return Stream.unfoldEffect({ after, quietSince: started, first: true, done: false }, state => state.done ? Effect.succeed(Option.none()) : Effect.gen(function*() {
    if (!state.first) yield* Effect.sleep(FRAME_MS)
    const sql = yield* SqlClient.SqlClient
    const jobs = yield* sql`SELECT status, failure_reason FROM agent_request_jobs WHERE request_id = ${requestId} AND account_id = ${scope.accountId} AND user_id = ${scope.userId}`
    const job = jobs[0]
    if (!job) return Option.some([frame("done", { status: "NOT_FOUND", failureReason: null }), { ...state, first: false, done: true }] as const)
    const { events } = yield* readRunProgress(scope, requestId, state.after)
    const status = String(job["status"])
    const finished = status !== "QUEUED" && status !== "RUNNING"
    let text = events.map(e => frame("run", e)).join("")
    const last = events.length ? events[events.length - 1]!.seq : state.after
    // A full page may have more behind it: the next pass sends the rest before ending.
    const done = (finished && events.length < 200) || now() - started > STREAM_LIMIT_MS
    if (done) text += frame("done", { status: finished ? status : "TIMEOUT", failureReason: (job["failure_reason"] as string | null) ?? null })
    const quiet = !text && now() - state.quietSince >= KEEPALIVE_MS
    if (quiet) text = ": keep\n\n"
    return Option.some([text, { after: last, quietSince: text ? now() : state.quietSince, first: false, done }] as const)
  })).pipe(Stream.filter(text => text.length > 0), Stream.encodeText)
}
