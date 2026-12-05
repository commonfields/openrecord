// Asking the person to connect something in the chat, the way the agent asks
// for an approval. request_connection saves one card per thing to connect (a
// data provider's key, a Google, Meta or Stripe account) with why it is needed;
// the agent then waits on the cards with wait_for_decision. The person connects
// from the card through the same Channels setup as anywhere else, so a key goes
// straight to that provider's encrypted connection and never into the chat or
// the model. Connecting or declining settles the card and the paused turn goes on.
//
//   POST /api/businesses/:id/connection-requests/:request/connected
//   POST /api/businesses/:id/connection-requests/:request/decline
import { SqlClient } from "@effect/sql"
import { HttpRouter } from "@effect/platform"
import { BusinessRepository, type Session } from "@openrecord/db"
import { Effect, JSONSchema, Schema } from "effect"
import { AgentNotInScope } from "./agent-tool-errors.js"
import type { ToolContext, ToolDeclaration } from "./agent-registry.js"
import type { AgentToolResult } from "./agent-tools.js"
import { enqueueDecisionResume } from "./decision-resume.js"
import { json, operatorSessionFor, readJson, type WithSession } from "./record-routes.js"
import { credentialFor } from "./research/endpoints/run.js"
import { CONNECTABLE } from "./research/endpoints/providers.js"

/** Account connections made with a sign-in rather than a key; the key is the Channels setup's own. */
const ACCOUNTS: ReadonlyArray<{ readonly channel: string; readonly name: string }> = [
  { channel: "google", name: "Google Analytics and Search Console" }, { channel: "google_business", name: "Google Business Profile" },
  { channel: "google_ads", name: "Google Ads" }, { channel: "meta", name: "Meta (Facebook and Instagram)" }, { channel: "linkedin", name: "LinkedIn" },
  { channel: "revenue", name: "Stripe" }, { channel: "wordpress", name: "WordPress" }, { channel: "webflow", name: "Webflow" },
]
/** Research providers keep their own IDs, except GitHub, whose Channels setup is named for its research use. */
const channelOf = (provider: string) => provider === "github" ? "github_data" : provider
export interface Connectable { readonly channel: string; readonly name: string; readonly key?: { readonly provider: string; readonly how: string; readonly url: string; readonly example: string } }
export const connectable = (channel: string): Connectable | null => {
  const account = ACCOUNTS.find(a => a.channel === channel)
  if (account) return account
  const p = CONNECTABLE.find(x => channelOf(x.id) === channel)
  return p ? { channel, name: p.name.replace(/\s*\(.*\)$/, ""), key: { provider: p.id, how: p.connect!.how, url: p.connect!.url, example: p.connect!.example } } : null
}
export const CONNECTABLE_CHANNELS = [...ACCOUNTS.map(a => a.channel), ...CONNECTABLE.map(p => channelOf(p.id))]

export const ConnectionInput = Schema.Struct({ connections: Schema.Array(Schema.Struct({
  channel: Schema.String.pipe(Schema.pattern(/^[a-z][a-z0-9_]{1,40}$/)),
  purpose: Schema.String.pipe(Schema.minLength(5), Schema.maxLength(200)),
})).pipe(Schema.minItems(1), Schema.maxItems(4)) })

const scoped = (ctx: { accountId: string; businessId: string }) => Effect.gen(function*() {
  if (!(yield* (yield* BusinessRepository).getScoped(ctx.accountId, ctx.businessId))) return yield* Effect.fail(new AgentNotInScope())
})

export const requestConnection = (ctx: ToolContext, i: typeof ConnectionInput.Type) => Effect.gen(function*() {
  yield* scoped(ctx)
  const unknown = i.connections.filter(c => !connectable(c.channel)).map(c => c.channel)
  if (unknown.length) return { summary: `Not something OpenRecord can connect: ${unknown.join(", ")}`, citations: [], data: { status: "INVALID_INPUT", connectable: CONNECTABLE_CHANNELS } } satisfies AgentToolResult
  const sql = yield* SqlClient.SqlClient
  const already: string[] = [], cards: { type: "CONNECTION_REQUEST"; id: string }[] = []
  for (const c of i.connections) {
    const target = connectable(c.channel)!
    // A key the business already has needs no card; account sign-ins are checked by the tool that needs them.
    if (target.key && (yield* credentialFor(ctx.businessId, target.key.provider, ctx.accountId).pipe(Effect.orElseSucceed(() => null)))) { already.push(target.name); continue }
    const open = (yield* sql`SELECT id FROM agent_connection_requests WHERE business_id = ${ctx.businessId} AND channel = ${c.channel} AND status = 'PENDING' AND created_at > now() - interval '1 day' ORDER BY created_at DESC LIMIT 1`)[0]
    const id = open ? String(open["id"]) : String((yield* sql`INSERT INTO agent_connection_requests(account_id, business_id, channel, purpose, created_by_user_id)
      VALUES (${ctx.accountId}, ${ctx.businessId}, ${c.channel}, ${c.purpose.trim()}, ${ctx.userId}) RETURNING id`)[0]!["id"])
    if (open) yield* sql`UPDATE agent_connection_requests SET purpose = ${c.purpose.trim()} WHERE id = ${id}`
    cards.push({ type: "CONNECTION_REQUEST", id })
  }
  return { summary: cards.length ? `Asked the person to connect ${cards.length === 1 ? "one thing" : `${cards.length} things`} in the chat${already.length ? `; already connected: ${already.join(", ")}` : ""}` : `Already connected: ${already.join(", ")}`,
    citations: [], decisions: cards, data: { requested: cards.map(c => c.id), alreadyConnected: already,
      next: cards.length ? "Call wait_for_decision with these IDs now and stop. Never ask for a key, password or token in the chat; the card collects it privately." : "Go on with the work." } } satisfies AgentToolResult
})

/** Settles a request and lets the chat that asked go on. False when it was not open. */
export const settleRequest = (scope: { accountId: string; businessId: string }, id: string, connected: boolean, reason: string | null) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const row = (yield* sql`UPDATE agent_connection_requests SET status = ${connected ? "CONNECTED" : "DECLINED"}, answered_at = now()
    WHERE id = ${id} AND business_id = ${scope.businessId} AND account_id = ${scope.accountId} AND status = 'PENDING' RETURNING channel, created_by_user_id`)[0]
  if (!row) return false
  const title = `Connect ${connectable(String(row["channel"]))?.name ?? String(row["channel"])}`
  yield* sql`INSERT INTO decision_feedback(account_id, business_id, kind, item_id, verdict, title, reason, decided_by_user_id)
    VALUES (${scope.accountId}, ${scope.businessId}, 'CONNECTION_REQUEST', ${id}, ${connected ? "APPROVED" : "REJECTED"}, ${title}, ${reason}, ${String(row["created_by_user_id"])})
    ON CONFLICT (business_id, kind, item_id) DO NOTHING`
  yield* enqueueDecisionResume({ accountId: scope.accountId, businessId: scope.businessId, kind: "CONNECTION_REQUEST", itemId: id, approved: connected, title, reason }).pipe(
    Effect.catchAllCause(cause => Effect.logWarning("could not queue the chat's next turn after a connection").pipe(Effect.annotateLogs({ business: scope.businessId, cause: String(cause).slice(0, 300) }))))
  return true
})

/** Settles every open request for a key provider once its key is saved. */
export const settleProvider = (scope: { accountId: string; businessId: string }, provider: string) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const open = yield* sql`SELECT id FROM agent_connection_requests WHERE business_id = ${scope.businessId} AND account_id = ${scope.accountId} AND channel = ${channelOf(provider)} AND status = 'PENDING'`
  for (const r of open) yield* settleRequest(scope, String(r["id"]), true, null)
})

/** Open requests, as cards for the decision list. */
export const openRequests = (accountId: string, businessId: string) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const rows = yield* sql`SELECT id, channel, purpose, created_at FROM agent_connection_requests WHERE account_id = ${accountId} AND business_id = ${businessId} AND status = 'PENDING' ORDER BY created_at DESC LIMIT 20`
  return rows.flatMap(r => { const target = connectable(String(r["channel"])); if (!target) return []
    return [{ id: String(r["id"]), channel: String(r["channel"]), name: target.name, purpose: String(r["purpose"]), createdAt: new Date(String(r["created_at"])).toISOString(),
      key: target.key ? { how: target.key.how, url: target.key.url, example: target.key.example } : null }] })
})

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
export const connectionRequestApi = (withSession: WithSession) => {
  const operator = operatorSessionFor(withSession)
  const settle = (connected: boolean) => operator((s: Session) => Effect.gen(function*() {
    const { params } = yield* HttpRouter.RouteContext
    const businessId = params["id"] ?? "", id = params["request"] ?? ""
    if (!UUID.test(businessId) || !UUID.test(id)) return yield* json(422, { _tag: "InvalidRequest" })
    if (!(yield* (yield* BusinessRepository).getScoped(s.accountId, businessId))) return yield* json(404, { _tag: "BusinessNotFound" })
    const body = connected ? {} : yield* readJson.pipe(Effect.orElseSucceed(() => ({})))
    const reason = typeof (body as { reason?: unknown }).reason === "string" ? (body as { reason: string }).reason.trim().slice(0, 500) || null : null
    const sql = yield* SqlClient.SqlClient
    const row = (yield* sql`SELECT channel FROM agent_connection_requests WHERE id = ${id} AND business_id = ${businessId} AND account_id = ${s.accountId}`)[0]
    if (!row) return yield* json(404, { _tag: "RequestNotFound" })
    // A key provider is connected only once its key is saved; a sign-in is taken at the person's word and the agent reads to confirm.
    const target = connectable(String(row["channel"]))
    if (connected && target?.key && !(yield* credentialFor(businessId, target.key.provider, s.accountId).pipe(Effect.orElseSucceed(() => null))))
      return yield* json(409, { _tag: "NotConnectedYet" })
    return yield* json(200, { settled: yield* settleRequest({ accountId: s.accountId, businessId }, id, connected, reason) })
  }).pipe(Effect.catchAll(() => json(500, { _tag: "ConnectionRequestUnavailable" }))))
  return HttpRouter.empty.pipe(
    HttpRouter.post("/api/businesses/:id/connection-requests/:request/connected", settle(true)),
    HttpRouter.post("/api/businesses/:id/connection-requests/:request/decline", settle(false)),
  )
}

export const connectionDeclarations: ReadonlyArray<ToolDeclaration> = [
  { name: "request_connection", description: "Card asking the person to connect a missing source. Takes a data provider's key (by provider ID, such as stripe, apollo, harvest, scrapecreators, tikhub, seo_data) or an account sign-in (google, google_business, google_ads, meta, linkedin, revenue for Stripe, wordpress, webflow), each with one line on what it is for. Then call wait_for_decision on the returned IDs. Never ask for a key, password or token in the chat.", parametersJsonSchema: JSONSchema.make(ConnectionInput) },
]
