// Runs catalog endpoints as research capabilities, and manages each
// business's provider connections. A credential is decrypted only here, for
// one call, and is scrubbed from anything that comes back. Endpoints whose
// provider needs an account are not available until the business connects
// one; optional credentials only raise rate limits.
import { createHash } from "node:crypto"
import { SqlClient } from "@effect/sql"
import { HttpRouter, type HttpServerResponse } from "@effect/platform"
import { Effect, Option, Schema } from "effect"
import { BusinessRepository, type Session } from "@openrecord/db"
import { adsConfig, googleBusinessAccess, metaLibraryAccess } from "../../ads.js"
import { configured as ga4Configured, read as ga4Read } from "../../growth-ga4-routes.js"
import { GrowthGa4Repository, SearchConsoleRepository } from "@openrecord/db"
import { decode, json, operatorSessionFor, readJson, type WithSession } from "../../record-routes.js"
import { ResearchHttp } from "../net.js"
import { isRefused, refuse, type AnyCapability, type Observed, type Refused, type RunContext, type TimelineEvent } from "../types.js"
import { ACCOUNT_ENDPOINTS, CONNECTED_GOOGLE_ENDPOINTS } from "./defs-accounts.js"
import { PUBLIC_ENDPOINTS } from "./defs-public.js"
import { SEO_ENDPOINTS } from "./defs-seo.js"
import { CRM_ENDPOINTS } from "./defs-crm.js"
import { sharedCredentialFor, sharedCredentialInfo } from "../shared-credentials.js"
import { SEARCH_PRODUCT_ENDPOINTS } from "./defs-search-products.js"
import { GTM_ENDPOINTS } from "./defs-gtm.js"
import { SOCIAL_ENDPOINTS } from "./defs-social.js"
import { SIGNAL_ENDPOINTS } from "./defs-signals.js"
import { AUDIENCE_ENDPOINTS } from "./defs-audience.js"
import { BUSINESS_ENDPOINTS } from "./defs-business.js"
import { GENERATED_ENDPOINTS } from "./generated.js"
import { BLUESKY_ENDPOINTS, META_ENDPOINTS, WIKI_MORE } from "./defs-more.js"
import { clientToken, prepare, scrub, send, type CallFailure } from "./http.js"
import { balanceOf, budgetOf, finishCall, platformServes, setBudget, priceOf, recentCalls, route, spendSince, startCall, usd, type CredentialSource } from "./metering.js"
import { CONNECTABLE, provider as providerOf } from "./providers.js"
import type { AnyEndpoint, Provider } from "./types.js"
import { settleProvider } from "../../connection-requests.js"

export const ENDPOINTS: ReadonlyArray<AnyEndpoint> = [...SEARCH_PRODUCT_ENDPOINTS, ...GTM_ENDPOINTS, ...SOCIAL_ENDPOINTS, ...SIGNAL_ENDPOINTS, ...AUDIENCE_ENDPOINTS, ...PUBLIC_ENDPOINTS, ...ACCOUNT_ENDPOINTS, ...CONNECTED_GOOGLE_ENDPOINTS, ...META_ENDPOINTS, ...BLUESKY_ENDPOINTS, ...WIKI_MORE, ...SEO_ENDPOINTS, ...CRM_ENDPOINTS, ...BUSINESS_ENDPOINTS, ...GENERATED_ENDPOINTS]
const context = (businessId: string, providerId: string) => `research:${businessId}:${providerId}`
const transport = Effect.map(Effect.serviceOption(ResearchHttp), Option.getOrUndefined)

/** The business's decrypted credential for a provider, or null. */
export const credentialFor = (businessId: string, providerId: string, accountId?: string) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const r = (yield* sql`SELECT credential_ciphertext FROM research_connections WHERE business_id = ${businessId} AND provider = ${providerId} AND status = 'ACTIVE' AND (${accountId ?? null}::uuid IS NULL OR account_id=${accountId ?? null}::uuid)`)[0]
  const cipher = (yield* adsConfig).cipher
  const c = r?.["credential_ciphertext"]
  return typeof c === "string" && cipher ? cipher.decrypt(c, context(businessId, providerId)) : yield* sharedCredentialFor(businessId, providerId, accountId)
})
const needsCredential = (p: Provider) => p.auth.kind !== "none" && !("optional" in p.auth && p.auth.optional)

type GoogleConnection = "analytics" | "search_console" | "business_profile"
/** Whether the business has the Google connection, from stored rows only (no token refresh). */
const googleConnected = (accountId: string, businessId: string, connection: GoogleConnection) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  if (connection === "business_profile") return (yield* sql`SELECT 1 FROM ad_connections WHERE account_id = ${accountId} AND provider = 'google_business' AND status = 'ACTIVE' LIMIT 1`).length > 0
  if (connection === "analytics") { const repo = yield* Effect.serviceOption(GrowthGa4Repository); return Option.isSome(repo) && (yield* repo.value.bindings(accountId, businessId)).some(b => b.active) }
  const repo = yield* Effect.serviceOption(SearchConsoleRepository)
  return Option.isSome(repo) && (yield* repo.value.binding(accountId, businessId)) !== null
}).pipe(Effect.orElseSucceed(() => false))
/** A fresh token from the business's existing Google connection, through the same refresh path the rest of OpenRecord uses. Null when not connected. */
const googleToken = (accountId: string, businessId: string, connection: "analytics" | "search_console" | "business_profile") => Effect.gen(function*() {
  if (connection === "business_profile") return yield* googleBusinessAccess(accountId)
  let connectionId: string | null = null
  if (connection === "analytics") {
    const repo = yield* Effect.serviceOption(GrowthGa4Repository)
    if (Option.isNone(repo)) return null
    connectionId = (yield* repo.value.bindings(accountId, businessId)).find(b => b.active)?.connectionId ?? null
  } else {
    const repo = yield* Effect.serviceOption(SearchConsoleRepository)
    if (Option.isNone(repo)) return null
    connectionId = (yield* repo.value.binding(accountId, businessId))?.connectionId ?? null
  }
  if (!connectionId) return null
  const config = yield* ga4Configured
  return yield* ga4Read(config, accountId, connectionId, async token => token)
}).pipe(Effect.orElseSucceed(() => null))

const tokens = new Map<string, { token: string; until: number; credentialHash: string }>()
export const clearCredentialTokens = (businessId: string, providerId: string) => {
  for (const key of tokens.keys()) if (key.startsWith(`${businessId}:${providerId}:`)) tokens.delete(key)
}
const FAILURES: Readonly<Record<CallFailure, string>> = {
  NOT_ALLOWED: "That address is not one of the provider's own.", NOT_PUBLIC: "The provider's address is not public.",
  AUTH: "The provider refused the business's credential. Reconnect it on the Channels page.", FORBIDDEN: "The provider refused this read for the connected account (permission, plan or quota).",
  NOT_FOUND: "Not found at the provider.", RATE_LIMITED: "The provider's rate limit was reached. Try again later.", REDIRECTED: "The provider redirected the request; OpenRecord does not follow redirects here.",
  INVALID_REQUEST: "The provider refused the request parameters.", UNAVAILABLE: "The provider did not answer.", MALFORMED: "The provider's answer could not be read.",
  PAYMENT_REQUIRED: "The business's account with this provider has no balance left for this call.",
  NOT_CONFIGURED: "This provider needs server settings that are not configured (for example a declared contact).",
}

export const runEndpoint = (e: AnyEndpoint, p: Provider) => (ctx: RunContext, input: unknown) => Effect.gen(function*() {
  if (p.auth.kind === "meta_connection") {
    const access = yield* metaLibraryAccess(ctx.accountId).pipe(Effect.orElseSucceed(() => null))
    if (!access) return refuse("NOT_CONNECTED", "Meta is not connected for this business. Connect it on the Channels page; until then this is unknown, not zero.")
    return yield* metered(e, p, ctx, "BUSINESS", 0, finish(e, p, ctx, input, { secret: null, bearer: access.token }))
  }
  if (p.auth.kind === "google_connection") {
    const token = yield* googleToken(ctx.accountId, ctx.businessId, p.auth.connection)
    if (!token) return refuse("NOT_CONNECTED", `${p.name}: not connected for this business. Connect Google on the Channels page; until then this is unknown, not zero.`)
    return yield* metered(e, p, ctx, "BUSINESS", 0, finish(e, p, ctx, input, { secret: null, bearer: token }))
  }
  const own = p.auth.kind === "none" ? null : yield* credentialFor(ctx.businessId, p.id, ctx.accountId)
  const r = route(e, p, own, needsCredential(p))
  if (r.kind === "refuse") return r.reason === "UNPRICED"
    ? refuse("NOT_CONNECTED", `${p.name} is not connected for this business, and OpenRecord does not serve this endpoint on its own account (it has no published price). The team can add its own credential on the Channels page; until then this is unknown, not zero.`)
    : refuse("NOT_CONNECTED", `${p.name} is not connected for this business. The team can add its own credential on the Channels page; until then this is unknown, not zero.`)
  return yield* metered(e, p, ctx, r.source, r.costMicro, Effect.gen(function*() {
  const secret = r.secret
  const http = yield* transport
  let bearer: string | null = null
  if (p.auth.kind === "client_credentials" && secret) {
    const key = `${ctx.businessId}:${p.id}:${r.source}`, cached = tokens.get(key)
    // Other API/worker processes can rotate this key; process-local invalidation is insufficient.
    const credentialHash = createHash("sha256").update(secret).digest("hex")
    bearer = cached && cached.credentialHash === credentialHash && cached.until > Date.now() ? cached.token : yield* Effect.promise(() => clientToken(p, (p.auth as { tokenUrl: string }).tokenUrl, secret, http, (p.auth as { scope?: string }).scope))
    if (!bearer) return refuse("AUTH", FAILURES.AUTH)
    tokens.set(key, { token: bearer, until: Date.now() + 50 * 60_000, credentialHash })
  }
  return yield* finish(e, p, ctx, input, { secret, bearer })
  }))
}) as Effect.Effect<Observed | Refused, unknown, SqlClient.SqlClient>

const SERVED_BY: Readonly<Record<CredentialSource, string>> = { BUSINESS: "the business's own connection", PUBLIC: "a public route that needs no account", PLATFORM: "OpenRecord's own provider account, paid from research credit" }
/**
 * Records one endpoint call in the audit log and, when OpenRecord's own
 * account serves it, takes its price from the credit first: refused with the
 * balance and the price when the credit does not cover it, refunded when the
 * call fails or is interrupted.
 */
const metered = (e: AnyEndpoint, p: Provider, ctx: RunContext, source: CredentialSource, costMicro: number, call: Effect.Effect<Observed | Refused, unknown, SqlClient.SqlClient>) => Effect.gen(function*() {
  const started = yield* startCall({ accountId: ctx.accountId, businessId: ctx.businessId, endpoint: e.id, provider: p.id, source, costMicro })
  if (started.kind === "insufficient")
    return refuse("INSUFFICIENT_BALANCE", `Not run: this call costs ${usd(started.costMicro)} on OpenRecord's ${p.name} account and the research credit is ${usd(started.balanceMicro)}. An account owner can add credit, or the team can connect its own ${p.name} account on the Channels page (never metered). Until then this is unknown, not zero.`,
      { balanceMicro: started.balanceMicro, estimatedCostMicro: started.costMicro, topup: "Research credit on the account's Billing page, or the business's own connection on the Channels page" })
  if (started.kind === "over_budget")
    return refuse("BUDGET_REACHED", `Not run: this call costs ${usd(started.costMicro)} and this business has spent ${usd(started.spentMicro)} of its ${usd(started.limitMicro)} monthly research limit on OpenRecord's accounts. The limit resets ${started.resetsAt.slice(0, 10)}. The team can raise it in Settings, or connect its own ${p.name} account on the Channels page (never metered). Until then this is unknown, not zero.`,
      { limitMicro: started.limitMicro, spentMicro: started.spentMicro, estimatedCostMicro: started.costMicro, resetsAt: started.resetsAt })
  const exit = yield* Effect.exit(call)
  const failure = exit._tag === "Failure" ? (exit.cause._tag === "Interrupt" ? "INTERRUPTED" : "UNAVAILABLE") : isRefused(exit.value) ? exit.value.refused : null
  yield* finishCall(started.callId, failure === null ? { ok: true } : { ok: false, failure })
  if (exit._tag === "Failure") return yield* exit
  const out = exit.value
  if (isRefused(out)) return out
  return { ...out, coverage: { ...out.coverage, servedBy: SERVED_BY[source], ...(source === "PLATFORM" ? { cost: usd(costMicro) } : {}), callId: started.callId } } satisfies Observed
}) as Effect.Effect<Observed | Refused, unknown, SqlClient.SqlClient>

const finish = (e: AnyEndpoint, p: Provider, ctx: RunContext, input: unknown, creds: { secret: string | null; bearer: string | null }) => Effect.gen(function*() {
  const http = yield* transport
  const { secret, bearer } = creds
  const prepared = prepare(p, e.request(input, ctx.now), { secret, bearer }, process.env)
  if ("refused" in prepared) return refuse("NOT_CONFIGURED", FAILURES.NOT_CONFIGURED)
  const r = yield* Effect.promise(() => send(p, prepared, http))
  if (!r.ok) {
    if (r.failure === "NOT_FOUND") return { status: "NO_DATA", findings: {}, coverage: { provider: p.name, note: "The provider has no record for this. Unknown, not zero." } } satisfies Observed
    return refuse(r.failure === "AUTH" || r.failure === "FORBIDDEN" ? (r.failure === "AUTH" ? "RECONNECT_REQUIRED" : "FORBIDDEN") : r.failure,
      `${FAILURES[r.failure]}${r.retryAfterS !== null ? ` (retry after ${r.retryAfterS} seconds)` : ""}`)
  }
  const parsed = e.parse(r.json, input)
  if ("failed" in parsed) return refuse(parsed.failed, parsed.failed === "BALANCE_EXHAUSTED" ? "The business's provider account has no balance left." : parsed.failed === "AUTH" ? FAILURES.AUTH : "The provider reported that this request failed. Say it is unknown.")
  const { timeline, ...findings } = scrub(parsed.findings, [secret ?? "", bearer ?? "", ...(secret?.includes(":") ? secret.split(":") : [])]) as Record<string, unknown> & { timeline?: TimelineEvent[] }
  return { status: parsed.status, findings, ...(Array.isArray(timeline) ? { timeline } : {}),
    coverage: { provider: p.name, ...(parsed.coverage ?? {}), terms: p.note, docs: e.docs } } satisfies Observed
}) as Effect.Effect<Observed | Refused, unknown, SqlClient.SqlClient>

/** Every catalog endpoint as a research capability, run through run_research like the native ones. */
export const ENDPOINT_CAPABILITIES: ReadonlyArray<AnyCapability> = ENDPOINTS.flatMap(e => {
  const p = providerOf(e.provider)
  if (!p) return []
  const platform = needsCredential(p) && platformServes(e, p)
  const access = p.auth.kind === "none" ? "Public, no account." : needsCredential(p)
    ? platform ? `Uses the business's own ${p.name} connection when it has one (never metered); otherwise OpenRecord's own account at ${usd(priceOf(e)!)} per call from research credit.`
      : `Needs the business's own ${p.name} connection${p.paid ? " (billed to that account)" : ""}.`
    : `Works without an account; the business's own ${p.name} credential raises limits.`
  return [{
    id: e.id, platform: e.platform, title: e.title, description: `${e.description} ${access}`, label: e.label, cache: e.cache ?? "day",
    source: p.auth.kind === "none" ? "PUBLIC_API" : "CONNECTED_ACCOUNT", input: e.input, subject: e.subject, run: runEndpoint(e, p),
    ...(p.auth.kind === "meta_connection" ? { availabilityKey: p.id, availability: (ctx: { accountId: string }) => Effect.map(Effect.flatMap(SqlClient.SqlClient, sql => sql`SELECT 1 FROM ad_connections WHERE account_id = ${ctx.accountId} AND provider = 'meta' AND status = 'ACTIVE' LIMIT 1`).pipe(Effect.orElseSucceed(() => [])), r => r.length ? null : "Needs Meta connected on the Channels page") }
      : p.auth.kind === "google_connection" ? { availabilityKey: p.id, availability: (ctx: { accountId: string; businessId: string }) => Effect.map(googleConnected(ctx.accountId, ctx.businessId, (p.auth as { connection: GoogleConnection }).connection), on => on ? null : `Needs ${p.name.replace(" (connected on Channels)", "")} connected on the Channels page`) }
      // Whether OpenRecord's own account can serve it follows the server's settings at call time, so it is checked per endpoint.
      : needsCredential(p) ? { ...(p.platformKeyEnv ? {} : { availabilityKey: p.id }), availability: (ctx: { businessId: string; accountId: string }) => platformServes(e, p) ? Effect.succeed(null)
        : Effect.map(credentialFor(ctx.businessId, p.id, ctx.accountId).pipe(Effect.orElseSucceed(() => null)), c => c ? null : `Needs the business's own ${p.name} connection on the Channels page`) } : {}),
    ...(p.headers && p.headers(process.env) === null ? { availability: () => Effect.succeed(`Needs the server setting RESEARCH_CONTACT (a declared contact ${p.name} requires)`) } : {}),
  } satisfies AnyCapability]
})

// ---------------------------------------------------------------- connections (Channels page)

const Budget = Schema.Struct({ monthlyLimitMicro: Schema.NullOr(Schema.Int.pipe(Schema.between(0, 100_000_000_000))) })
const Connect = Schema.Struct({ credential: Schema.String.pipe(Schema.minLength(6), Schema.maxLength(400), Schema.pattern(/^[\x21-\x7e]+$/)) })
const listConnections = (businessId: string) => Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const rows = yield* sql`SELECT provider, credential_hint, status, connected_at FROM research_connections WHERE business_id = ${businessId}`
  const shared = yield* sharedCredentialInfo(businessId)
  const available = (yield* adsConfig).cipher !== null
  return { available, providers: CONNECTABLE.map(p => {
    const direct = rows.find(x => x["provider"] === p.id)
    const grant = shared.find(x => x["provider"] === p.id)
    const r = direct?.["status"] === "ACTIVE" ? direct : grant
    const on = direct?.["status"] === "ACTIVE" || grant !== undefined
    return { id: p.id, name: p.name, how: p.connect!.how, url: p.connect!.url, example: p.connect!.example, paid: p.paid === true, optional: !needsCredential(p),
      endpoints: ENDPOINTS.filter(e => e.provider === p.id).map(e => e.title), connected: on, hint: on ? String(r!["credential_hint"]) : null, connectionScope: direct?.["status"] === "ACTIVE" ? "business" : grant ? "shared" : null, connectedAt: on ? new Date((r!["connected_at"] ?? r!["updated_at"]) as string).toISOString() : null }
  }) }
})

export const researchConnectionsApi = (withSession: WithSession) => {
  const operator = operatorSessionFor(withSession)
  const client = <E, R>(run: (session: Session, businessId: string, providerId: string) => Effect.Effect<HttpServerResponse.HttpServerResponse, E, R>) =>
    operator((session: Session) => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const businessId = params["id"] ?? "", providerId = params["provider"] ?? ""
      if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(businessId)) return yield* json(422, { _tag: "InvalidRequest" })
      if (!(yield* (yield* BusinessRepository).getScoped(session.accountId, businessId))) return yield* json(404, { _tag: "BusinessNotFound" })
      return yield* run(session, businessId, providerId)
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "ConnectionsUnavailable" })))
  return HttpRouter.empty.pipe(
    HttpRouter.get("/api/businesses/:id/research-connections", client((_s, businessId) => Effect.flatMap(listConnections(businessId), b => json(200, b, { "cache-control": "no-store" })))),
    HttpRouter.get("/api/businesses/:id/research-credit", client((session, businessId) => Effect.gen(function*() {
      const balance = yield* balanceOf(session.accountId)
      return yield* json(200, { balanceMicro: balance, balance: usd(balance), last30Days: yield* spendSince(session.accountId, 30), budget: yield* budgetOf(businessId),
        calls: yield* recentCalls(session.accountId, businessId, 50),
        offered: ENDPOINTS.flatMap(e => { const p = providerOf(e.provider); return p && platformServes(e, p) ? [{ endpoint: e.id, title: e.title, provider: p.name, priceMicro: priceOf(e)!, price: usd(priceOf(e)!) }] : [] }) },
        { "cache-control": "no-store" })
    }))),
    // The business's monthly limit on research paid from OpenRecord's accounts; null removes it.
    HttpRouter.put("/api/businesses/:id/research-budget", client((session, businessId) => Effect.gen(function*() {
      const body = decode(Budget, yield* readJson)
      if (!body) return yield* json(422, { _tag: "InvalidRequest" })
      return yield* json(200, { budget: yield* setBudget(session.accountId, businessId, body.monthlyLimitMicro, session.userId) }, { "cache-control": "no-store" })
    }))),
    HttpRouter.put("/api/businesses/:id/research-connections/:provider", client((session, businessId, providerId) => Effect.gen(function*() {
      const p = CONNECTABLE.find(x => x.id === providerId)
      if (!p) return yield* json(404, { _tag: "ProviderNotFound" })
      const body = decode(Connect, yield* readJson)
      if (!body) return yield* json(422, { _tag: "InvalidRequest" })
      const credential = body.credential.trim()
      if (!p.connect!.format.test(credential)) return yield* json(422, { _tag: "CredentialFormat", example: p.connect!.example })
      const cipher = (yield* adsConfig).cipher
      if (!cipher) return yield* json(503, { _tag: "NotConfigured" })
      const sql = yield* SqlClient.SqlClient
      const hint = credential.replace(/[^A-Za-z0-9_-]/g, "").slice(-4)
      yield* sql`INSERT INTO research_connections(business_id, account_id, provider, credential_ciphertext, credential_hint, status, connected_by_user_id)
        VALUES (${businessId}, ${session.accountId}, ${p.id}, ${cipher.encrypt(credential, context(businessId, p.id))}, ${hint}, 'ACTIVE', ${session.userId})
        ON CONFLICT (business_id, provider) DO UPDATE SET credential_ciphertext = EXCLUDED.credential_ciphertext, credential_hint = EXCLUDED.credential_hint, status = 'ACTIVE',
          connected_by_user_id = EXCLUDED.connected_by_user_id, connected_at = now(), revoked_at = NULL WHERE research_connections.account_id = EXCLUDED.account_id`
      clearCredentialTokens(businessId, p.id)
      // A chat that asked for this key goes on.
      yield* settleProvider({ accountId: session.accountId, businessId }, p.id).pipe(Effect.catchAllCause(() => Effect.void))
      return yield* json(200, yield* listConnections(businessId))
    }))),
    HttpRouter.del("/api/businesses/:id/research-connections/:provider", client((session, businessId, providerId) => Effect.gen(function*() {
      const sql = yield* SqlClient.SqlClient
      yield* sql.withTransaction(Effect.gen(function*() {
        yield* sql`UPDATE research_connections SET status = 'REVOKED', credential_ciphertext = NULL, revoked_at = now() WHERE business_id = ${businessId} AND account_id = ${session.accountId} AND provider = ${providerId} AND status = 'ACTIVE'`
        yield* sql`DELETE FROM research_credential_grants WHERE business_id=${businessId} AND account_id=${session.accountId} AND provider=${providerId}`
      }))
      clearCredentialTokens(businessId, providerId)
      return yield* json(200, yield* listConnections(businessId))
    }))),
  )
}
