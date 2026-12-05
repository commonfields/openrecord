import { prospectingApi } from "./prospecting.js"
import { outreachPublicApi } from "./prospecting-worker.js"
import { PgClient } from "@effect/sql-pg"
import { isDemoBusiness } from "./demo-data.js"
import { failureResponse } from "./http-failure.js"
import { SessionOverride } from "./session-override.js"
import { withBusinessAccess } from "./business-access.js"
import { campaignPublicationApi } from "./campaign-publication.js"
import { campaignResultsApi } from "./campaign-results.js"
import { strategyApi } from "./marketing-strategy.js"
import { channelsApi } from "./campaign-channels.js"
import { growthApi } from "./growth-routes.js"
import { campaignsApi } from "./campaigns.js"
import { campaignOutcomeApi } from "./campaign-outcome.js"
import { agentRequestApi } from "./agent-request-routes.js"
import { objectivesApi } from "./objectives.js"
import { followupPolicyApi } from "./agent-followup-policy.js"
import { setupApi } from "./setup-routes.js"
import { harnessApi } from "./harness-routes.js"
import { decisionApi } from "./decision-routes.js"
import { connectionRequestApi } from "./connection-requests.js"
import { liveChangesApi } from "./live-changes.js"
import { searchConsoleApi } from "./search-console-routes.js"
import { adsApi } from "./ads.js"
import { briefApi } from "./growth-brief.js"
import { setupDraft } from "./setup-draft.js"
import { revenueApi } from "./revenue.js"
import { acquisitionSuggestionApi } from "./acquisition-suggestion.js"
import { growthMeasurementApi } from "./growth-measurement-routes.js"
import { growthReportApi } from "./growth-report-routes.js"
import { growthExecutionApi } from "./growth-execution-routes.js"
import { growthGa4Api } from "./growth-ga4-routes.js"
import { agentOriginAllowed, withOriginGuard } from "./agent-origin.js"
import { MAX_ACTIVE, Remember, forgetNote, listMemories, rememberNote } from "./business-memory.js"
import { MAX_LOG_BYTES, importTrafficLog } from "./research/traffic.js"
import { readStartupGit, runtimeDiagnostic } from "./runtime.js"
// Effect API server: HttpRouter + HttpServer over Node.
// One typed contract (packages/contracts) shared with apps/web.
// Typed failures map deterministically to HTTP statuses (see domain/errors).
import {
  HttpRouter,
  HttpServerRequest,
  HttpServerResponse,
} from "@effect/platform"
import { Effect, Option, Schema } from "effect"
import { SqlClient } from "@effect/sql"
import { AppBaseUrl } from "@openrecord/config"
import {
  AgentMessageRequest,
  CreateBusinessRequest,
  CreateClaimRequest,
  CreateFactRequest,
  CreateInterventionRequest,
  CreateJudgmentRequest,
  CreateQuestionRequest,
  CreateReobservationRequest,
  CreateSourceBindingRequest,
  CreateSourceTargetRequest,
  decodeRouteId,
  RunCheckRequest,
  SignInRequest,
  SignUpRequest,
  SupersedeFactRequest,
} from "@openrecord/contracts"
import {
  GrowthRepositoriesLive,
  GrowthMeasurementRepositoryLive,
  SetupRepositoryLive,
  AgentProposalRepositoryLive,
  AuthRepository,
  BusinessRepository,
  AssayRepositoryLive,
  AssayReviewRepositoryLive,
  BusinessRepositoryLive,
  CheckRunRepository,
  CheckRunRepositoryLive,
  ClaimRepository,
  ClaimRepositoryLive,
  DiscoveryActiveRunConflict,
  DiscoveryFrontierRepository,
  DiscoveryFrontierRepositoryLive,
  DiscoveryRunRepository,
  DiscoveryRunRepositoryLive,
  DiscoveryScopeRepository,
  DiscoveryScopeRepositoryLive,
  EmailTaken,
  FactRepository,
  FactRepositoryLive,
  JudgmentRepository,
  JudgmentRepositoryLive,
  ObservationRepository,
  ObservationRepositoryLive,
  ProductReadRepository,
  ProductReadRepositoryLive,
  QuestionRepository,
  QuestionRepositoryLive,
  ReobservationIntentRepositoryLive,
  ReobservationRepositoryLive,
  SiteFindingEventRepositoryLive,
  SiteFindingRepositoryLive,
  SiteFixProposalRepositoryLive,
  SiteGscRepositoryLive,
  SiteMutationRepositoryLive,
  SiteOperatorEventRepositoryLive,
  SitePageObservationRepositoryLive,
  SiteRunRepositoryLive,
  SiteTargetRepositoryLive,
  SiteVerificationRepositoryLive,
  collectSourceBinding,
  type DiscoveryRunRow,
  type Session,
} from "@openrecord/db"
import { MATCHER_VERSION, POLICY_VERSION } from "@openrecord/discovery"
import { AuthorityError } from "@openrecord/db"
import { Timestamp } from "@openrecord/protocol"
import {
  assertLinearLineage,
  assembleCitationEvidence,
  citationEvidenceForObservation,
  FactLineageForked,
  issueStateOf,
  loadIssueDetail,
  loadRepresentationDetail,
  loadRepresentations,
} from "./reads.js"
import { loadInterventions, recordIntervention } from "./interventions.js"
import { archiveConversation, deleteConversation, listConversations, loadConversation } from "./agent-conversations.js"
import { sendSessionTurn } from "./agent-sessions.js"
import { createBinding, createTarget } from "./tracking.js"
import { loadIssueLoop } from "./issue-loop.js"
import { loadIssuePacket } from "./packet-read.js"
import { listRecheckAttempts, requestRecheck } from "./reobservations.js"
import {
  clearedCookieHeader,
  hashPasswordEffect,
  parseCookies,
  SESSION_COOKIE,
  sessionCookieHeader,
  verifyPasswordEffect,
} from "./auth.js"
import { authThrottle, clientAddress, LIMITS, retryAfterSeconds } from "./auth-throttle.js"

// Long enough for any passphrase or manager-generated password.
const MAX_PASSWORD_LENGTH = 1024
import {
  isDuplicateActiveRun,
  loadDiscoveryCandidates,
  loadDiscoveryRuns,
  loadDiscoveryScopes,
  validateDiscoveryScopeRoot,
} from "./discovery-reads.js"
import { assayApi, assaySyntheticEnabled } from "./assay-routes.js"
import { agentProposalApi } from "./agent-proposals.js"
import { siteApi } from "./site-routes.js"
import { recordApi, recordFixtureAllowed } from "./record-routes.js"
import { acquisitionApi } from "./acquisition-routes.js"
import { trackingScheduleApi } from "./acquisition-schedule.js"
import { answerScheduleApi } from "./research/answer-schedule.js"
import { aiSearchApi } from "./research/ai-search.js"
import { ugcApi, ugcCatalogApi } from "./research/ugc-routes.js"
import { researchConnectionsApi } from "./research/endpoints/run.js"
import { mcpApi, mcpGrantsApi } from "./mcp-server.js"
import { aiTrafficFeedApi } from "./research/traffic-feed.js"
import { mcpConnectionsApi } from "./mcp-client.js"
import { playbooksApi } from "./playbooks.js"
import { chatSharesApi } from "./chat-shares.js"
import { usageApi } from "./usage.js"
import { decisionFeedbackApi } from "./decision-feedback.js"
import { agentRollbackApi } from "./agent-rollback.js"
import { capabilitySignalsApi } from "./capability-signals.js"
import { pluginsApi } from "./plugins.js"
import { wordpressApi } from "./wordpress.js"
import { webflowApi } from "./webflow.js"
import { connectionsApi } from "./connections.js"
import { nativeToolsApi } from "./native-tools.js"
import { accountActionsApi } from "./account-actions.js"
import { contentCalendarApi } from "./content-calendar.js"
import { insiderKnowledgeApi } from "./insider-knowledge.js"
import { desktopOAuthApi } from "./desktop-oauth.js"
import { artifactsApi } from "./artifacts.js"
import { loadProviderCatalog } from "./provider-catalog.js"

const json = (status: number, body: unknown, headers?: Record<string, string>) =>
  HttpServerResponse.json(body, { status, headers })

const readJson = Effect.flatMap(
  HttpServerRequest.HttpServerRequest,
  (req) => req.json as Effect.Effect<unknown>,
)

// Decode an untrusted request body through Effect Schema. On success the
// validated typed input flows to the service; on failure the caller must
// return a deterministic 4xx (never 500, never partial persistence).
const decodeRequest = <A, I>(schema: Schema.Schema<A, I>, raw: unknown): A | null => {
  const parsed = Schema.decodeUnknownEither(schema)(raw)
  return parsed._tag === "Right" ? parsed.right : null
}

const malformed = { _tag: "InvalidFactValue", reason: "malformed request" } as const

// Repository-managed businesses reject hosted fact writes with a typed
// defect; surface it as 409 (expected authority conflict), never 500.
const authorityConflict = (e: unknown) =>
  e instanceof AuthorityError
    ? json(409, { _tag: "FactAuthorityManagedByRepository", reason: e instanceof Error ? e.message : "repository-managed" })
    : Effect.die(e)

// Route identifiers are externally supplied: validate before any repository
// operation so malformed ids become 4xx, never opaque SQL errors.
const isRouteId = (id: string): boolean => decodeRouteId(id)._tag === "Right"

const sessionOf = (req: {
  headers: { [k: string]: string | undefined } | Headers
}): string | null => {
  const raw =
    typeof (req.headers as Record<string, string | undefined>)["cookie"] === "string"
      ? ((req.headers as Record<string, string | undefined>)["cookie"] as string)
      : (req.headers instanceof Headers ? req.headers.get("cookie") : null)
  return parseCookies(raw).hasOwnProperty(SESSION_COOKIE)
    ? (parseCookies(raw)[SESSION_COOKIE] as string)
    : null
}

// Claims joined to their observation and the head of their judgment chain.
const CLAIMS_CTE = `
  WITH claim_rows AS (
    SELECT c.id AS claim_id, o.provider, o.collected_at, cr.question_id, j.id AS judgment_id,
           COALESCE(j.verdict, 'UNREVIEWED') AS verdict
    FROM candidate_claims c
    JOIN observations o ON o.id = c.observation_id
    LEFT JOIN check_runs cr ON cr.id = o.check_run_id
    LEFT JOIN human_judgments j ON j.claim_id = c.id
      AND NOT EXISTS (SELECT 1 FROM human_judgments child WHERE child.supersedes_id = j.id)
    WHERE c.business_id = $1
  )`

const verdictCounts = (where: string) => `
  count(*) FILTER (WHERE ${where} AND verdict = 'SUPPORTED')::int AS supported,
  count(*) FILTER (WHERE ${where} AND verdict = 'CONTRADICTED')::int AS wrong,
  count(*) FILTER (WHERE ${where} AND verdict = 'PARTIAL')::int AS partial,
  count(*) FILTER (WHERE ${where} AND verdict = 'INSUFFICIENT_EVIDENCE')::int AS unknown,
  count(*) FILTER (WHERE ${where} AND verdict = 'UNREVIEWED')::int AS unreviewed`

export const loadAnalytics = (businessId: string, days: number) =>
  Effect.gen(function*() {
    const sql = yield* SqlClient.SqlClient
    const now = new Date()
    const start = new Date(now.getTime() - days * 86_400_000)
    const prevStart = new Date(start.getTime() - days * 86_400_000)
    const args: Array<string> = [businessId, start.toISOString(), prevStart.toISOString()]

    const runTotalRows = (yield* sql.unsafe(
      `SELECT
         count(*) FILTER (WHERE queued_at >= $2)::int AS checks,
         count(*) FILTER (WHERE queued_at >= $2 AND status = 'SUCCEEDED')::int AS succeeded,
         count(*) FILTER (WHERE queued_at >= $2 AND status = 'FAILED')::int AS failed,
         count(*) FILTER (WHERE queued_at >= $3 AND queued_at < $2)::int AS prev_checks,
         count(*) FILTER (WHERE queued_at >= $3 AND queued_at < $2 AND status = 'SUCCEEDED')::int AS prev_succeeded
       FROM check_runs WHERE business_id = $1`,
      args,
    )) as Array<Record<string, number>>
    const claimTotalRows = (yield* sql.unsafe(
      `${CLAIMS_CTE}
       SELECT ${verdictCounts("collected_at >= $2")},
              ${verdictCounts("collected_at >= $3 AND collected_at < $2").replace(/ AS (\w+)/g, " AS prev_$1")}
       FROM claim_rows`,
      args,
    )) as Array<Record<string, number>>
    const dailyRows = (yield* sql.unsafe(
      `${CLAIMS_CTE},
       day_series AS (SELECT generate_series(($2::timestamptz AT TIME ZONE 'UTC')::date, (now() AT TIME ZONE 'UTC')::date, interval '1 day')::date AS day),
       runs AS (
         SELECT (queued_at AT TIME ZONE 'UTC')::date AS day, count(*)::int AS checks,
                count(*) FILTER (WHERE status = 'FAILED')::int AS failed
         FROM check_runs WHERE business_id = $1 AND queued_at >= $2 GROUP BY 1
       ),
       claims AS (
         SELECT (collected_at AT TIME ZONE 'UTC')::date AS day, ${verdictCounts("true")}
         FROM claim_rows WHERE collected_at >= $2 GROUP BY 1
       )
       SELECT to_char(d.day, 'YYYY-MM-DD') AS date,
              COALESCE(r.checks, 0) AS checks, COALESCE(r.failed, 0) AS failed,
              COALESCE(c.supported, 0) AS supported, COALESCE(c.wrong, 0) AS wrong, COALESCE(c.partial, 0) AS partial,
              COALESCE(c.unknown, 0) AS unknown, COALESCE(c.unreviewed, 0) AS unreviewed
       FROM day_series d LEFT JOIN runs r ON r.day = d.day LEFT JOIN claims c ON c.day = d.day
       ORDER BY d.day`,
      args.slice(0, 2),
    )) as Array<Record<string, unknown>>
    const providerRows = (yield* sql.unsafe(
      `${CLAIMS_CTE},
       answers AS (
         SELECT provider,
                count(*) FILTER (WHERE collected_at >= $2)::int AS answers,
                count(*) FILTER (WHERE collected_at < $2)::int AS prev_answers
         FROM observations
         WHERE business_id = $1 AND collected_at >= $3 GROUP BY provider
       ),
       claims AS (SELECT provider, ${verdictCounts("true")} FROM claim_rows WHERE collected_at >= $2 GROUP BY provider)
       SELECT COALESCE(a.provider, c.provider) AS provider, COALESCE(a.answers, 0) AS answers,
              COALESCE(a.prev_answers, 0) AS prev_answers,
              COALESCE(c.supported, 0) AS supported, COALESCE(c.wrong, 0) AS wrong, COALESCE(c.partial, 0) AS partial,
              COALESCE(c.unknown, 0) AS unknown, COALESCE(c.unreviewed, 0) AS unreviewed
       FROM answers a FULL OUTER JOIN claims c ON c.provider = a.provider
       WHERE COALESCE(a.answers, 0) > 0 OR c.provider IS NOT NULL
       ORDER BY answers DESC`,
      args,
    )) as Array<Record<string, unknown>>
    const questionRows = (yield* sql.unsafe(
      `${CLAIMS_CTE}
       SELECT q.id, q.prompt, q.label,
              (SELECT count(*)::int FROM check_runs r WHERE r.question_id = q.id AND r.queued_at >= $2) AS checks,
              (SELECT max(o.collected_at) FROM observations o JOIN check_runs r ON r.id = o.check_run_id WHERE r.question_id = q.id) AS last_checked_at,
              ${verdictCounts("cr.collected_at >= $2")}
       FROM buyer_questions q
       LEFT JOIN claim_rows cr ON cr.question_id = q.id
       WHERE q.business_id = $1
       GROUP BY q.id
       ORDER BY wrong DESC, partial DESC, checks DESC`,
      args.slice(0, 2),
    )) as Array<Record<string, unknown>>
    const factRows = (yield* sql.unsafe(
      `${CLAIMS_CTE}
       SELECT f.id, f.predicate, f.value_text, f.status, ${verdictCounts("true")}
       FROM claim_rows cr
       JOIN human_judgment_facts hjf ON hjf.judgment_id = cr.judgment_id
       JOIN authoritative_facts f ON f.id = hjf.fact_id
       WHERE cr.collected_at >= $2
       GROUP BY f.id
       ORDER BY wrong DESC, partial DESC`,
      args.slice(0, 2),
    )) as Array<Record<string, unknown>>
    // Collection volume per provider, not brand mentions or visibility.
    // Zero means no observations were collected, not no model mentioned it.
    const providerDailyRows = (yield* sql.unsafe(
      `WITH day_series AS (SELECT generate_series(($2::timestamptz AT TIME ZONE 'UTC')::date, (now() AT TIME ZONE 'UTC')::date, interval '1 day')::date AS day),
        present AS (SELECT DISTINCT provider FROM observations WHERE business_id = $1 AND collected_at >= $2),
        answers AS (
          SELECT (collected_at AT TIME ZONE 'UTC')::date AS day, provider, count(*)::int AS answers
          FROM observations WHERE business_id = $1 AND collected_at >= $2 GROUP BY 1, 2
        )
       SELECT to_char(d.day, 'YYYY-MM-DD') AS date, p.provider, COALESCE(o.answers, 0) AS answers
       FROM day_series d CROSS JOIN present p
       LEFT JOIN answers o ON o.day = d.day AND o.provider = p.provider
       ORDER BY d.day, p.provider`,
      args.slice(0, 2),
    )) as Array<Record<string, unknown>>

    // Citations returned with answers: totals plus a daily series so the
    // frontend can draw citation volume next to verdict volume. Days with no
    // citations still emit a zero row so trend charts render continuously.
    const citationTotalRows = (yield* sql.unsafe(
      `SELECT count(*) FILTER (WHERE o.collected_at >= $2)::int AS citations,
              count(*) FILTER (WHERE o.collected_at >= $2 AND c.attributed)::int AS attributed,
              count(*) FILTER (WHERE o.collected_at >= $3 AND o.collected_at < $2)::int AS prev_citations,
              count(*) FILTER (WHERE o.collected_at >= $3 AND o.collected_at < $2 AND c.attributed)::int AS prev_attributed
       FROM observation_citations c
       JOIN observations o ON o.id = c.observation_id
       WHERE o.business_id = $1 AND o.collected_at >= $3`,
      args,
    )) as Array<Record<string, number>>
    const citationDailyRows = (yield* sql.unsafe(
      `WITH day_series AS (SELECT generate_series(($2::timestamptz AT TIME ZONE 'UTC')::date, (now() AT TIME ZONE 'UTC')::date, interval '1 day')::date AS day),
        cites AS (
          SELECT (o.collected_at AT TIME ZONE 'UTC')::date AS day, count(*)::int AS citations,
                 count(*) FILTER (WHERE c.attributed)::int AS attributed
          FROM observation_citations c
          JOIN observations o ON o.id = c.observation_id
          WHERE o.business_id = $1 AND o.collected_at >= $2
          GROUP BY 1
        )
       SELECT to_char(d.day, 'YYYY-MM-DD') AS date, COALESCE(c.citations, 0) AS citations, COALESCE(c.attributed, 0) AS attributed
       FROM day_series d LEFT JOIN cites c ON c.day = d.day
       ORDER BY d.day`,
      args.slice(0, 2),
    )) as Array<Record<string, unknown>>

    const rt = runTotalRows[0] as Record<string, number>
    const ct = claimTotalRows[0] as Record<string, number>
    const cit = citationTotalRows[0] as Record<string, number>
    return {
      range: { days, from: start.toISOString(), to: now.toISOString() },
      current: {
        checks: rt["checks"] ?? 0,
        answers: rt["succeeded"] ?? 0,
        failed: rt["failed"] ?? 0,
        supported: ct["supported"] ?? 0,
        wrong: ct["wrong"] ?? 0,
        partial: ct["partial"] ?? 0,
        unknown: ct["unknown"] ?? 0,
        unreviewed: ct["unreviewed"] ?? 0,
      },
      previous: {
        checks: rt["prev_checks"] ?? 0,
        answers: rt["prev_succeeded"] ?? 0,
        supported: ct["prev_supported"] ?? 0,
        wrong: ct["prev_wrong"] ?? 0,
        partial: ct["prev_partial"] ?? 0,
        unknown: ct["prev_unknown"] ?? 0,
        unreviewed: ct["prev_unreviewed"] ?? 0,
      },
      daily: dailyRows,
      providers: providerRows,
      providerDaily: providerDailyRows.map((r: Record<string, unknown>) => ({
        date: r["date"] as string,
        provider: r["provider"] as string,
        answers: Number(r["answers"] ?? 0),
      })),
      questions: questionRows.map((r: Record<string, unknown>) => ({
        ...r,
        last_checked_at: r["last_checked_at"] ? new Date(r["last_checked_at"] as string).toISOString() : null,
      })),
      facts: factRows,
      citations: {
        total: cit["citations"] ?? 0,
        attributed: cit["attributed"] ?? 0,
        prevTotal: cit["prev_citations"] ?? 0,
        prevAttributed: cit["prev_attributed"] ?? 0,
        daily: citationDailyRows.map((r: Record<string, unknown>) => ({
          date: r["date"] as string,
          citations: Number(r["citations"] ?? 0),
          attributed: Number(r["attributed"] ?? 0),
        })),
      },
    }
  })

export const requireSession = Effect.flatMap(HttpServerRequest.HttpServerRequest, (req) => Effect.gen(function*() {
  const override = yield* Effect.serviceOption(SessionOverride)
  if (Option.isSome(override)) return { session: override.value }
  const token = sessionOf(req as unknown as { headers: Record<string, string | undefined> })
  if (!token) return yield* Effect.fail({ _tag: "NotAuthenticated" as const })
  const auth = yield* AuthRepository
  const s = yield* auth.getSession(token)
  if (!s) return yield* Effect.fail({ _tag: "NotAuthenticated" as const })
  return { session: s }
}))

/** Every route, unguarded. Serve `makeRouter()`; this is for route inventories in tests. */
export const makeRoutes = () => {
  const router = HttpRouter.empty
  const runtimeApi = router.pipe(
    // Unauthenticated liveness/readiness for load balancers, containers and
    // operators. Reports only what a passing monitor needs: whether the
    // process is serving, whether the database answers, and (when the
    // deployment states it) the short commit it serves. No configuration, no
    // secrets; full runtime metadata stays in /api/dev/runtime behind a
    // session.
    HttpRouter.get("/api/health", Effect.gen(function*() {
      const sql = yield* Effect.serviceOption(SqlClient.SqlClient)
      const db = yield* (sql === Option.none()
        ? Effect.succeed(false)
        : sql!.pipe(Effect.flatMap(s => s`SELECT 1 AS ok`), Effect.as(true), Effect.catchAll(() => Effect.succeed(false))))
      const version = readStartupGit().shortCommitSha
      return yield* json(db ? 200 : 503, { ok: db, db, version }, { "Cache-Control": "no-store" })
    }).pipe(Effect.catchAll(() => json(503, { ok: false, db: false, version: null })))),
    HttpRouter.get("/api/dev/runtime", Effect.gen(function*() {
      if (process.env["NODE_ENV"] === "production") return yield* json(404, { _tag: "NotFound" })
      // Runtime metadata is operator-only, using the same session boundary as other private API reads.
      yield* requireSession
      return yield* json(200, yield* runtimeDiagnostic, { "Cache-Control": "no-store" })
    }).pipe(Effect.catchAll(e => json(e._tag === "NotAuthenticated" ? 401 : 500,
      { _tag: e._tag === "NotAuthenticated" ? "NotAuthenticated" : "RuntimeUnavailable" })))),
  )

  const withSession = <A, E, R>(
    run: (session: Session) => Effect.Effect<A, E, R>,
  ) => Effect.flatMap(requireSession, ({ session }) => run(session))

  const api = router.pipe(
    // ---- auth ----
    HttpRouter.post(
      "/api/auth/signup",
      Effect.gen(function*() {
        const address = yield* clientAddress
        const wait = authThrottle.blockedFor(`signup:${address}`, LIMITS.signupPerAddress)
        if (wait > 0) return yield* json(429, { _tag: "TooManyAttempts" }, { "Retry-After": retryAfterSeconds(wait) })
        authThrottle.hit(`signup:${address}`, LIMITS.signupPerAddress)
        const raw = (yield* readJson) as unknown
        const body = decodeRequest(SignUpRequest, raw)
        if (!body) return yield* json(422, malformed)
        const email = String(body.email ?? "").trim().toLowerCase()
        const password = String(body.password ?? "")
        if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email)) return yield* json(422, { _tag: "InvalidFactValue", reason: "bad email" })
        if (password.length > MAX_PASSWORD_LENGTH) return yield* json(422, { _tag: "InvalidFactValue", reason: "password too long" })
        const passwordHash = yield* hashPasswordEffect(password).pipe(Effect.option)
        if (Option.isNone(passwordHash)) return yield* json(422, { _tag: "InvalidFactValue", reason: "password too short" })
        const accountName = String(body.accountName ?? `${email} account`)
        const auth = yield* AuthRepository
        const created = yield* auth.signup({ email, passwordHash: passwordHash.value, accountName }).pipe(
          Effect.catchAll((e) => (e instanceof EmailTaken ? Effect.succeed(null) : Effect.fail(e))),
        )
        if (!created) return yield* json(409, { _tag: "Conflict", message: "email taken" })
        const { sessionToken, accountId, userId } = created
        const baseUrl = yield* AppBaseUrl
        const secure = baseUrl.startsWith("https://")
        return yield* json(
          200,
          { userId, accountId },
          { "Set-Cookie": sessionCookieHeader(sessionToken, secure) },
        )
      }),
    ),
    HttpRouter.post(
      "/api/auth/signin",
      Effect.gen(function*() {
        const raw = (yield* readJson) as unknown
        const body = decodeRequest(SignInRequest, raw)
        if (!body) return yield* json(422, malformed)
        const email = String(body.email ?? "").trim().toLowerCase()
        const password = String(body.password ?? "")
        if (password.length > MAX_PASSWORD_LENGTH) return yield* json(401, { _tag: "NotAuthenticated" })
        // Checked before the password: a blocked guess learns nothing, even when it is right.
        const address = yield* clientAddress
        const addressKey = `signin:${address}`, emailKey = `signin-failed:${email}`
        const wait = Math.max(authThrottle.blockedFor(addressKey, LIMITS.signinPerAddress), authThrottle.blockedFor(emailKey, LIMITS.failuresPerEmail))
        if (wait > 0) return yield* json(429, { _tag: "TooManyAttempts" }, { "Retry-After": retryAfterSeconds(wait) })
        authThrottle.hit(addressKey, LIMITS.signinPerAddress)
        const auth = yield* AuthRepository
        const row = yield* auth.signinLookup(email)
        if (!(yield* verifyPasswordEffect(password, row?.passwordHash ?? null)) || !row) {
          authThrottle.hit(emailKey, LIMITS.failuresPerEmail)
          return yield* json(401, { _tag: "NotAuthenticated" })
        }
        authThrottle.clear(emailKey)
        const sessionToken = yield* auth.createSession({ userId: row.id, accountId: row.accountId })
        const baseUrl = yield* AppBaseUrl
        const secure = baseUrl.startsWith("https://")
        return yield* json(
          200,
          { userId: row.id, accountId: row.accountId },
          { "Set-Cookie": sessionCookieHeader(sessionToken, secure) },
        )
      }),
    ),
    HttpRouter.post(
      "/api/auth/signout",
      Effect.gen(function*() {
        const req = yield* HttpServerRequest.HttpServerRequest
        const sid = sessionOf(req as unknown as { headers: Record<string, string | undefined> })
        if (sid) {
          const auth = yield* AuthRepository
          yield* auth.deleteSession(sid).pipe(Effect.ignore)
        }
        return yield* json(200, { ok: true }, { "Set-Cookie": clearedCookieHeader() })
      }),
    ),
    HttpRouter.get(
      "/api/auth/me",
      Effect.gen(function*() {
        const s = yield* requireSession.pipe(Effect.catchAll(() => Effect.succeed(null)))
        if (!s) return yield* json(401, { _tag: "NotAuthenticated" })
        return yield* json(200, { userId: s.session.userId, accountId: s.session.accountId })
      }),
    ),
    // ---- businesses ----
    HttpRouter.get(
      "/api/businesses",
      withSession((session) =>
        Effect.gen(function*() {
          const repo = yield* BusinessRepository
          // ?archived=1 lists the archived ones instead, for restoring.
          const archived = new URL((yield* HttpServerRequest.HttpServerRequest).url, "http://localhost").searchParams.get("archived") === "1"
          const rows = archived ? yield* repo.listArchived(session.accountId) : yield* repo.list(session.accountId)
          // Each business's website and the icon its homepage declared, for its logo in the apps.
          const sql = yield* PgClient.PgClient
          const sites = new Map((yield* sql`SELECT b.id, p.website_url, s.discovery->>'iconUrl' AS icon_url FROM businesses b
              LEFT JOIN record_profiles p ON p.business_id = b.id LEFT JOIN business_setups s ON s.business_id = b.id
              WHERE b.account_id = ${session.accountId}`).map(r => [String(r["id"]), { websiteUrl: r["website_url"] ? String(r["website_url"]) : null, iconUrl: r["icon_url"] ? String(r["icon_url"]) : null }]))
          // A demo workspace's numbers are sample data; the apps say so beside its name.
          return yield* json(200, { businesses: rows.map(r => ({ ...r, ...(sites.get(r.id) ?? { websiteUrl: null, iconUrl: null }), sample: isDemoBusiness(r.id) })) })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.post(
      "/api/businesses",
      withSession((session) =>
        Effect.gen(function*() {
          const raw = (yield* readJson) as unknown
          const body = decodeRequest(CreateBusinessRequest, raw)
          if (!body) return yield* json(422, malformed)
          const name = body.name.trim()
          if (!name) return yield* json(422, { _tag: "InvalidFactValue", reason: "name required" })
          const repo = yield* BusinessRepository
          const row = yield* repo.create(session.accountId, name)
          return yield* json(200, { business: row })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // ---- facts ----
    HttpRouter.get(
      "/api/businesses/:id/facts",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          const scoped = yield* biz.getScoped(session.accountId, businessId)
          if (!scoped) return yield* json(404, { _tag: "BusinessNotFound" })
          const facts = yield* FactRepository
          const rows = yield* facts.listByBusiness(businessId)
          // Conflict surfacing (never auto-picks a winner; UI shows warning).
          const active = rows.filter((r) => r.status === "ACTIVE")
          const conflicts: Array<{ a: string; b: string }> = []
          for (let i = 0; i < active.length; i++) {
            for (let j = i + 1; j < active.length; j++) {
              const a = active[i] as (typeof active)[number]
              const b = active[j] as (typeof active)[number]
              if (a.subject === b.subject && a.predicate === b.predicate) {
                const as = new Date(a.validFrom).getTime()
                const ae = a.validUntil ? new Date(a.validUntil).getTime() : Infinity
                const bs = new Date(b.validFrom).getTime()
                const be = b.validUntil ? new Date(b.validUntil).getTime() : Infinity
                if (as < be && bs < ae) conflicts.push({ a: a.id, b: b.id })
              }
            }
          }
          // Authority contract: absent mode row means HOSTED (engineering
          // contract); provenance stays unknown (null) when never synced.
          const reads = yield* ProductReadRepository
          const mode = (yield* reads.authorityMode(businessId)) ?? "HOSTED"
          const provenanceRows = yield* reads.factProvenance(businessId)
          const provenance: Record<string, { manifestKey: string; manifestDigest: string; sourceRevision: string | null; syncedAt: string; sourceUrl: string | null } | null> = {}
          for (const r of rows) provenance[r.id] = null
          for (const p of provenanceRows) provenance[p.factId] = { manifestKey: p.manifestKey, manifestDigest: p.manifestDigest, sourceRevision: p.sourceRevision, syncedAt: p.syncedAt, sourceUrl: p.sourceUrl }
          return yield* json(200, { facts: rows, conflicts, authority: { mode }, provenance })
        }),
      ).pipe(
        Effect.catchAll(failureResponse),
        Effect.catchAllDefect(authorityConflict),
      ),
    ),
    HttpRouter.post(
      "/api/businesses/:id/facts",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          const scoped = yield* biz.getScoped(session.accountId, businessId)
          if (!scoped) return yield* json(404, { _tag: "BusinessNotFound" })
          const raw = (yield* readJson) as unknown
          const body = decodeRequest(CreateFactRequest, raw)
          if (!body) return yield* json(422, malformed)
          const subject = body.subject.trim()
          const predicate = body.predicate.trim()
          const valueText = body.valueText
          const valueType = body.valueType
          const validFrom = body.validFrom
          const validUntil = body.validUntil ?? null
          const sourceKind = body.sourceKind
          if (!subject || !predicate || !valueText.trim()) {
            return yield* json(422, { _tag: "InvalidFactValue", reason: "subject/predicate/value required" })
          }
          const facts = yield* FactRepository
          const overlapping = yield* facts.activeOverlapping({
            businessId,
            subject,
            predicate,
            validFrom,
            validUntil,
          })
          if (overlapping.length > 0) {
            return yield* json(422, {
              _tag: "FactAuthorityConflict",
              conflicts: overlapping.map((o) => ({ predicate, valueText: o.valueText, id: o.id })),
            })
          }
          const row = yield* facts.create({
            businessId,
            subject,
            predicate,
            valueText,
            valueType,
            validFrom,
            validUntil,
            sourceKind,
          })
          return yield* json(200, { fact: row })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.post(
      "/api/businesses/:id/facts/:factId/supersede",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          if (!isRouteId(p["id"] as string) || !isRouteId(p["factId"] as string)) {
            return yield* json(422, malformed)
          }
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, p["id"] as string))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const raw = (yield* readJson) as unknown
          const body = decodeRequest(SupersedeFactRequest, raw)
          if (!body) return yield* json(422, malformed)
          const facts = yield* FactRepository
          // Never mutate fact value in place: supersede creates v+1.
          const row = yield* facts.supersede({
            businessId: p["id"] as string,
            factId: p["factId"] as string,
            valueText: body.valueText,
            valueType: body.valueType,
            validFrom: body.validFrom,
            validUntil: body.validUntil ?? null,
            sourceKind: body.sourceKind,
          })
          return yield* json(200, { fact: row })
        }),
      ).pipe(
        Effect.catchAll(failureResponse),
        Effect.catchAllDefect(authorityConflict),
      ),
    ),
    HttpRouter.post(
      "/api/businesses/:id/facts/:factId/retire",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          if (!isRouteId(p["id"] as string) || !isRouteId(p["factId"] as string)) {
            return yield* json(422, malformed)
          }
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, p["id"] as string))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const facts = yield* FactRepository
          const row = yield* facts.retire(p["id"] as string, p["factId"] as string)
          if (!row) return yield* json(404, { _tag: "FactNotFound" })
          return yield* json(200, { fact: row })
        }),
      ).pipe(
        Effect.catchAll(failureResponse),
        Effect.catchAllDefect(authorityConflict),
      ),
    ),
    // ---- questions ----
    HttpRouter.get(
      "/api/businesses/:id/questions",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const q = yield* QuestionRepository
          return yield* json(200, { questions: yield* q.listByBusiness(businessId) })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.post(
      "/api/businesses/:id/questions",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const body = decodeRequest(CreateQuestionRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const prompt = body.prompt.trim()
          if (!prompt) return yield* json(422, { _tag: "InvalidFactValue", reason: "prompt required" })
          const q = yield* QuestionRepository
          const row = yield* q.create({
            businessId,
            label: body.label ?? null,
            prompt,
            origin: body.origin,
          })
          return yield* json(200, { question: row })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // ---- check runs ----
    HttpRouter.get(
      "/api/businesses/:id/check-runs",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const runs = yield* CheckRunRepository
          const obs = yield* ObservationRepository
          const list = yield* runs.listByBusiness(businessId)
          const withObs = yield* Effect.forEach(list, (r) =>
            Effect.map(obs.getByCheckRun(r.id), (o) => ({ ...r, observationId: o?.id ?? null })),
          )
          return yield* json(200, { checkRuns: withObs })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.post(
      "/api/businesses/:id/check-runs",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const body = decodeRequest(RunCheckRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const questionId = body.questionId
          // An omitted provider means the real hosted provider, never the fixture:
          // mock evidence must not enter production data by default.
          const provider = body.provider ?? "9router"
          if (provider === "mock" && !recordFixtureAllowed()) {
            return yield* json(409, { _tag: "CheckRunRefused", reason: "FixtureProviderDisabled" })
          }
          const requestedModel = body.requestedModel ?? null
          const q = yield* QuestionRepository
          if (!(yield* q.getScoped(businessId, questionId))) return yield* json(404, { _tag: "QuestionNotFound" })
          const runs = yield* CheckRunRepository
          // Every execution creates a CheckRun QUEUED; worker claims it.
          // provider is schema-restricted to mock|9router; the 9router model
          // pin is enforced by the Effect provider adapter.
          const row = yield* runs.enqueue({ businessId, questionId, provider, requestedModel })
          return yield* json(200, { checkRun: row })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // ---- observations ----
    HttpRouter.get(
      "/api/observations/:observationId",
      Effect.gen(function*() {
        const s = yield* requireSession.pipe(Effect.catchAll(() => Effect.succeed(null)))
        if (!s) return yield* json(401, { _tag: "NotAuthenticated" })
        const params = yield* HttpRouter.RouteContext
        const observationId = (params.params as Record<string, string>)["observationId"] as string
        if (!isRouteId(observationId)) return yield* json(422, malformed)
        const sql = yield* SqlClient.SqlClient
        // Account scoping: observation's business must belong to session account.
        const fullRows = (yield* sql.unsafe(
          `SELECT o.*, b.account_id FROM observations o JOIN businesses b ON b.id = o.business_id WHERE o.id = $1`,
          [observationId],
        )) as Array<Record<string, unknown>>
        const row = fullRows[0] as { account_id: string; business_id: string } | undefined
        if (!row || row.account_id !== s.session.accountId) {
          return yield* json(404, { _tag: "ObservationNotFound" })
        }
        // Load claims for this observation + judgments for issue context.
        const claimRows = (yield* sql.unsafe(
          `SELECT * FROM candidate_claims WHERE observation_id = $1 ORDER BY created_at ASC`,
          [observationId],
        )) as Array<Record<string, unknown>>
        const citations = yield* citationEvidenceForObservation(s.session.accountId, String(row.business_id), observationId)
        const obsRows = (yield* sql.unsafe(
          `SELECT o.*, r.content_text AS raw_text FROM observations o JOIN raw_evidence r ON r.id = o.raw_evidence_id WHERE o.id = $1`,
          [observationId],
        )) as Array<Record<string, unknown>>
        return yield* json(200, {
          observation: obsRows[0] as unknown,
          claims: claimRows,
          // Provider-returned citations exactly as stored, with tracked
          // representation matches where canonical URLs agree.
          citations: citations ?? [],
        })
      }),
    ),
    // ---- claims ----
    HttpRouter.post(
      "/api/claims",
      withSession((session) =>
        Effect.gen(function*() {
          const body = decodeRequest(CreateClaimRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const observationId = body.observationId
          const text = body.text.trim()
          if (!text) return yield* json(422, { _tag: "InvalidFactValue", reason: "claim text required" })
          const sql = yield* SqlClient.SqlClient
          const foundRows = (yield* sql.unsafe(
            `SELECT o.business_id, b.account_id FROM observations o JOIN businesses b ON b.id = o.business_id WHERE o.id = $1`,
            [observationId],
          )) as Array<Record<string, unknown>>
          const r = foundRows[0] as { business_id: string; account_id: string } | undefined
          if (!r || r.account_id !== session.accountId) return yield* json(404, { _tag: "ObservationNotFound" })
          const claims = yield* ClaimRepository
          // Manual transcription only; no automatic extraction, no invented offsets.
          const row = yield* claims.create({
            businessId: r.business_id,
            observationId,
            text,
            origin: "MANUAL_TRANSCRIPTION",
          })
          return yield* json(200, { claim: row })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // ---- judgments ----
    HttpRouter.post(
      "/api/judgments",
      withSession((session) =>
        Effect.gen(function*() {
          const body = decodeRequest(CreateJudgmentRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const claimId = body.claimId
          const verdict = body.verdict
          const sql = yield* SqlClient.SqlClient
          const foundRows = (yield* sql.unsafe(
            `SELECT c.business_id, b.account_id FROM candidate_claims c JOIN businesses b ON b.id = c.business_id WHERE c.id = $1`,
            [claimId],
          )) as Array<Record<string, unknown>>
          const r = foundRows[0] as { business_id: string; account_id: string } | undefined
          if (!r || r.account_id !== session.accountId) return yield* json(404, { _tag: "ClaimNotFound" })
          const judgments = yield* JudgmentRepository
          const row = yield* judgments.create({
            businessId: r.business_id,
            claimId,
            verdict,
            notes: body.notes ?? null,
            factIds: body.factIds,
          })
          return yield* json(200, { judgment: row })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // ---- issues (derived) ----
    HttpRouter.get(
      "/api/businesses/:id/issues",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const reads = yield* ProductReadRepository
          const rows = yield* reads.issueList(businessId)
          const issues: Array<Record<string, unknown>> = rows
            .map((r) => ({ ...r, state: issueStateOf(r["verdict"] as string | null) }))
            .filter((r) => (r["state"] as string) !== "RESOLVED")
          // Batched citation evidence: one representation load for the whole
          // inbox, matched per issue observation (never one query per issue).
          const representations = (yield* loadRepresentations(session.accountId, businessId)) ?? []
          const allCitations = yield* reads.aiCitations(businessId)
          const byObservation = new Map<string, Array<Record<string, unknown>>>()
          for (const c of allCitations) {
            const key = String(c["observation_id"])
            const arr = byObservation.get(key) ?? []
            arr.push(c)
            byObservation.set(key, arr)
          }
          const withEvidence = issues.map((issue) => ({
            ...issue,
            citation_evidence: assembleCitationEvidence(
              (byObservation.get(String(issue["observation_id"])) ?? []).map((c) => ({
                uri: (c["uri"] as string | null) ?? null,
                title: (c["title"] as string | null) ?? null,
                position: (c["position"] as number | null) ?? null,
                attributed: Boolean(c["attributed"]),
              })),
              representations,
            ),
          }))
          return yield* json(200, { issues: withEvidence })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // ---- analytics (derived, read-only) ----
    // Counts and breakdowns only: no composite scores. Claim verdicts use the
    // head of each judgment chain, the same rule as the issues inbox. Days are
    // bucketed in UTC (the V1 normalization convention).
    HttpRouter.get(
      "/api/businesses/:id/analytics",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const req = yield* HttpServerRequest.HttpServerRequest
          const daysParam = new URL(req.url, "http://localhost").searchParams.get("days") ?? "30"
          const days = Number(daysParam)
          if (!Number.isInteger(days) || days < 1 || days > 365) return yield* json(422, malformed)

          const data = yield* loadAnalytics(businessId, days)
          return yield* json(200, { analytics: data })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.get(
      "/api/businesses/:id/overview",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const sql = yield* SqlClient.SqlClient
          const countRows = (yield* sql.unsafe(
            `SELECT
                   (SELECT count(*) FROM check_runs WHERE business_id = $1 AND status = 'SUCCEEDED') AS completed,
                   (SELECT max(o.collected_at) FROM observations o WHERE o.business_id = $1) AS last_checked,
                   (SELECT count(*) FROM candidate_claims c LEFT JOIN human_judgments j ON j.claim_id = c.id AND NOT EXISTS (SELECT 1 FROM human_judgments child WHERE child.supersedes_id = j.id) WHERE c.business_id = $1 AND j.id IS NULL) AS unreviewed,
                   (SELECT count(*) FROM candidate_claims c JOIN human_judgments j ON j.claim_id = c.id AND NOT EXISTS (SELECT 1 FROM human_judgments child WHERE child.supersedes_id = j.id) WHERE c.business_id = $1 AND j.verdict IN ('CONTRADICTED','PARTIAL','INSUFFICIENT_EVIDENCE')) AS needs_attention`,
            [businessId],
          )) as Array<Record<string, unknown>>
          return yield* json(200, { overview: countRows[0] })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
  )
  // Product Surface V1 reads live in a second pipe: HttpRouter pipe
  // overloads cap a single chain, so new routes concatenate instead of
  // extending the original chain past its arity limit.
  const productApi = router.pipe(
    // Providers (public allowlist only; never secrets). The web client needs
    // the configured 9Router model allowlist to send a valid requestedModel.
    HttpRouter.get(
      "/api/providers",
      Effect.gen(function*() {
        const s = yield* requireSession.pipe(Effect.catchAll(() => Effect.succeed(null)))
        if (!s) return yield* json(401, { _tag: "NotAuthenticated" })
        return yield* json(200, yield* loadProviderCatalog(assaySyntheticEnabled(), recordFixtureAllowed()))
      }),
    ),
    // Operator-driven source tracking: deliberate user action only.
    // Discovery never auto-creates targets or bindings.
    HttpRouter.post(
      "/api/businesses/:id/representations/targets",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const body = decodeRequest(CreateSourceTargetRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const target = yield* createTarget(businessId, { url: body.url, control: body.control })
          if (!target) return yield* json(422, { _tag: "InvalidFactValue", reason: "URL must be an http(s) URL" })
          return yield* json(200, { target })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.post(
      "/api/businesses/:id/representations/targets/:targetId/bindings",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const targetId = p["targetId"] as string
          if (!isRouteId(businessId) || !isRouteId(targetId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const body = decodeRequest(CreateSourceBindingRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          if (!body.extractorSelector.trim()) return yield* json(422, { _tag: "InvalidFactValue", reason: "selector required" })
          const binding = yield* createBinding(businessId, targetId, {
            factId: body.factId,
            extractorKind: body.extractorKind,
            extractorSelector: body.extractorSelector,
            comparator: body.comparator,
          })
          if (!binding) return yield* json(404, { _tag: "RepresentationNotFound" })
          return yield* json(200, { binding })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.get(
      "/api/businesses/:id/representations",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          return yield* json(200, { representations: yield* loadRepresentations(session.accountId, businessId) })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.get(
      "/api/businesses/:id/representations/:bindingId",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          if (!isRouteId(p["id"] as string)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, p["id"] as string))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const detail = yield* loadRepresentationDetail(session.accountId, p["id"] as string, p["bindingId"] as string)
          if (!detail) return yield* json(404, { _tag: "RepresentationNotFound" })
          return yield* json(200, detail)
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // Bounded on-demand source re-collection for one tracked binding.
    // Synchronous hosted collection: scoped reads, safe fetch outside any
    // transaction, atomic observation/value persist. Unknown and
    // cross-business bindings both read as 404 without leaking existence.
    HttpRouter.post(
      "/api/businesses/:id/representations/:bindingId/check",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const bindingId = p["bindingId"] as string
          if (!isRouteId(businessId) || !isRouteId(bindingId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const collected = yield* collectSourceBinding(businessId, bindingId)
          if (!collected) return yield* json(404, { _tag: "RepresentationNotFound" })
          return yield* json(200, collected)
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.get(
      "/api/businesses/:id/issues/:claimId",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          if (!isRouteId(p["id"] as string)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, p["id"] as string))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const detail = yield* loadIssueDetail(session.accountId, p["id"] as string, p["claimId"] as string)
          if (!detail) return yield* json(404, { _tag: "IssueNotFound" })
          return yield* json(200, detail)
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // Recorded actions for one issue: the product write path for the ACT
    // stage. The body describes what was done; actor identity comes from
    // the authenticated session (never request JSON). Appends only;
    // corrections stay out of scope.
    HttpRouter.post(
      "/api/businesses/:id/issues/:claimId/interventions",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const claimId = p["claimId"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          // Malformed ids read as unknown claims (404), never opaque SQL errors.
          if (!isRouteId(claimId)) return yield* json(404, { _tag: "IssueNotFound" })
          const body = decodeRequest(CreateInterventionRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const target = body.target.trim()
          if (!target) return yield* json(422, { _tag: "InvalidFactValue", reason: "target required" })
          const recorded = yield* recordIntervention(businessId, claimId, session.userId, {
            type: body.type,
            target,
            performedAt: body.performedAt ?? new Date().toISOString(),
            notes: body.notes ?? null,
            sourceBindingId: body.sourceBindingId ?? null,
          })
          // Unknown claim, or a claim from another business: 404 without
          // leaking existence.
          if (!recorded) return yield* json(404, { _tag: "IssueNotFound" })
          return yield* json(200, { intervention: recorded })
        }),
      ).pipe(
        // A rejected append is an expected input problem (422), never 500.
        Effect.catchTag("InterventionCorrectionInvalid", (e) =>
          json(422, { _tag: "InterventionCorrectionInvalid", reason: e.reason }),
        ),
        Effect.catchAll(failureResponse),
      ),
    ),
    HttpRouter.get(
      "/api/businesses/:id/issues/:claimId/interventions",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const claimId = p["claimId"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          if (!isRouteId(claimId)) return yield* json(404, { _tag: "IssueNotFound" })
          const rows = yield* loadInterventions(businessId, claimId)
          if (!rows) return yield* json(404, { _tag: "IssueNotFound" })
          return yield* json(200, { interventions: rows })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // Durable rechecks for one issue. POST derives the question, provider,
    // and requested model from the issue lineage and enqueues a QUEUED
    // check run plus its intent; the body carries at most an optional
    // intervention link. GET lists attempts (intents plus check statuses
    // plus finalized lineage links). Observed comparison stays derived at
    // read time; nothing here asserts an outcome.
    HttpRouter.post(
      "/api/businesses/:id/issues/:claimId/reobservations",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const claimId = p["claimId"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          // Malformed ids read as unknown claims (404), never opaque SQL errors.
          if (!isRouteId(claimId)) return yield* json(404, { _tag: "IssueNotFound" })
          const body = decodeRequest(CreateReobservationRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const created = yield* requestRecheck(businessId, claimId, session.userId, {
            interventionId: body.interventionId ?? null,
          })
          // Unknown claim, or a claim from another business: 404 without
          // leaking existence.
          if (!created) return yield* json(404, { _tag: "IssueNotFound" })
          return yield* json(200, { checkRun: created.checkRun, intent: created.intent })
        }),
      ).pipe(
        // An unrelated intervention is an expected input problem (422), never 500.
        Effect.catchTag("ReobservationInterventionMismatch", (e) =>
          json(422, { _tag: "ReobservationInterventionMismatch", reason: e.reason }),
        ),
        Effect.catchTag("ReobservationAlreadyActive", () =>
          json(409, { _tag: "ReobservationAlreadyActive", reason: "a recheck is already queued or running for this issue" }),
        ),
        Effect.catchTag("ReobservationOriginalObservationMismatch", (e) =>
          json(422, { _tag: "ReobservationOriginalObservationMismatch", reason: e.reason }),
        ),
        Effect.catchAll(failureResponse),
      ),
    ),
    HttpRouter.get(
      "/api/businesses/:id/issues/:claimId/reobservations",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const claimId = p["claimId"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          if (!isRouteId(claimId)) return yield* json(404, { _tag: "IssueNotFound" })
          const attempts = yield* listRecheckAttempts(businessId, claimId)
          if (!attempts) return yield* json(404, { _tag: "IssueNotFound" })
          return yield* json(200, { attempts })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // Derived issue loop: the issue beside its recorded actions, linked
    // source verification, re-observation attempts, and the latest
    // before/after comparison. Read-only; the vocabulary stays inside the
    // allowed outcome map defined in issue-loop.ts.
    HttpRouter.get(
      "/api/businesses/:id/issues/:claimId/loop",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const claimId = p["claimId"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          if (!isRouteId(claimId)) return yield* json(404, { _tag: "IssueNotFound" })
          const loop = yield* loadIssueLoop(session.accountId, businessId, claimId)
          if (!loop) return yield* json(404, { _tag: "IssueNotFound" })
          return yield* json(200, { loop })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // Sealed evidence packet for one issue: the stored lineage as a valid V1
    // packet (digest + signatures[] + claims/judgments/interventions/
    // reobservations) plus the controlled-language rendering. Read-only; the
    // lineage load scopes account -> business -> issue, so an unknown or
    // foreign issue reads 404 without leaking existence, and an unformable
    // lineage fails closed (500) instead of exporting. Optional `generatedAt`
    // (RFC 3339, protocol Timestamp) pins the export time so a client can
    // reproduce identical packet bytes and therefore the same digest.
    HttpRouter.get(
      "/api/businesses/:id/issues/:claimId/packet",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          const businessId = p["id"] as string
          const claimId = p["claimId"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          // Malformed ids read as unknown claims (404), never opaque SQL errors.
          if (!isRouteId(claimId)) return yield* json(404, { _tag: "IssueNotFound" })
          const req = yield* HttpServerRequest.HttpServerRequest
          const requested = new URL(req.url, "http://localhost").searchParams.get("generatedAt")
          const generatedAt = Schema.decodeUnknownEither(Timestamp)(requested ?? new Date().toISOString())
          if (generatedAt._tag === "Left") return yield* json(422, malformed)
          const exported = yield* loadIssuePacket(session.accountId, businessId, claimId, generatedAt.right)
          if (!exported) return yield* json(404, { _tag: "IssueNotFound" })
          return yield* json(200, exported)
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.get(
      "/api/businesses/:id/facts/:factId/history",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const p = params.params as Record<string, string>
          if (!isRouteId(p["id"] as string) || !isRouteId(p["factId"] as string)) {
            return yield* json(422, malformed)
          }
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, p["id"] as string))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const facts = yield* FactRepository
          const fact = yield* facts.getScoped(p["id"] as string, p["factId"] as string)
          if (!fact) return yield* json(404, { _tag: "FactNotFound" })
          const reads = yield* ProductReadRepository
          // Authority history follows supersedes_id lineage, not mutable
          // subject/predicate metadata. Forks fail closed, never flattened.
          const lineage = yield* reads.factLineage(p["id"] as string, p["factId"] as string)
          let ordered: ReadonlyArray<Record<string, unknown>>
          try {
            const checked = assertLinearLineage(
              lineage.map((r) => ({ id: String(r["id"]), supersedes_id: (r["supersedes_id"] as string | null) ?? null, version: Number(r["version"]) })),
            )
            const byId = new Map(checked.map((c) => [c.id, c]))
            ordered = lineage
              .filter((r) => byId.has(String(r["id"])))
              .sort((a, b) => Number(a["version"]) - Number(b["version"]))
          } catch (e) {
            if (e instanceof FactLineageForked) return yield* json(500, { _tag: "FactLineageForked", reason: e.message })
            throw e
          }
          // Each version keeps its own provenance; never retrofitted.
          const provenance = yield* reads.factProvenance(p["id"] as string)
          const provenanceByFact = new Map(provenance.map((r) => [r.factId, r] as const))
          return yield* json(200, {
            fact,
            history: ordered.map((r) => ({ ...(r as Record<string, unknown>), provenance: provenanceByFact.get(String(r["id"])) ?? null })),
          })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    // Private, scoped conversation. Provider failures never expose raw payloads.
    HttpRouter.post(
      "/api/businesses/:id/agent/messages",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          if (!(yield* agentOriginAllowed)) return yield* json(403, { _tag: "OriginRefused" })
          const body = decodeRequest(AgentMessageRequest, (yield* readJson) as unknown)
          if (!body) return yield* json(422, malformed)
          const reply = yield* sendSessionTurn({ accountId: session.accountId, userId: session.userId, businessId }, body)
          return yield* json(200, reply)
        }),
      ).pipe(Effect.catchAll((e) => {
        if (typeof e === "object" && e !== null && "_tag" in e) {
          if (e._tag === "NotAuthenticated") return json(401, { _tag: "NotAuthenticated" })
          if (e._tag === "AgentModelError" && "reason" in e) return json(503, { _tag: "AgentUnavailable", reason: e.reason })
          if (e._tag === "AgentConversationRefused" && "reason" in e) return json(e.reason === "NOT_FOUND" ? 404 : 409, { _tag: "ConversationUnavailable", reason: e.reason })
        }
        return json(500, { _tag: "AgentRequestFailed" })
      })),
    ),
    // Chat history: every saved conversation of the signed-in user in this
    // account; ?archived=1 lists the ones they archived instead.
    HttpRouter.get("/api/agent/conversations", withSession(session => Effect.gen(function*() {
      const req = yield* HttpServerRequest.HttpServerRequest
      const archived = new URL(req.url, "http://localhost").searchParams.get("archived") === "1"
      return yield* json(200, { conversations: yield* listConversations({ accountId: session.accountId, userId: session.userId }, archived) })
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "ConversationUnavailable" })))),
    HttpRouter.post("/api/agent/conversations/:id/archive", withSession(session => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const id = params["id"] ?? ""
      if (!isRouteId(id)) return yield* json(422, malformed)
      if (!(yield* agentOriginAllowed)) return yield* json(403, { _tag: "OriginRefused" })
      const body = decodeRequest(Schema.Struct({ archived: Schema.Boolean }), yield* readJson)
      if (!body) return yield* json(422, malformed)
      if (!(yield* archiveConversation({ accountId: session.accountId, userId: session.userId }, id, body.archived))) return yield* json(404, { _tag: "ConversationUnavailable" })
      return yield* json(200, { archived: body.archived })
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "ConversationUnavailable" })))),
    HttpRouter.get("/api/businesses/:id/agent/conversation", withSession(session => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const businessId = params["id"] ?? ""
      if (!isRouteId(businessId)) return yield* json(422, malformed)
      if (!(yield* (yield* BusinessRepository).getScoped(session.accountId, businessId))) return yield* json(404, { _tag: "BusinessNotFound" })
      const req = yield* HttpServerRequest.HttpServerRequest
      const conversationId = new URL(req.url, "http://localhost").searchParams.get("conversationId") ?? undefined
      if (conversationId !== undefined && !isRouteId(conversationId)) return yield* json(422, malformed)
      return yield* json(200, { conversation: yield* loadConversation({ accountId: session.accountId, userId: session.userId, businessId }, conversationId) }, { "cache-control": "no-store" })
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "ConversationUnavailable" })))),
    HttpRouter.del("/api/businesses/:id/agent/conversation", withSession(session => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const businessId = params["id"] ?? ""
      if (!isRouteId(businessId)) return yield* json(422, malformed)
      if (!(yield* (yield* BusinessRepository).getScoped(session.accountId, businessId))) return yield* json(404, { _tag: "BusinessNotFound" })
      if (!(yield* agentOriginAllowed)) return yield* json(403, { _tag: "OriginRefused" })
      const req = yield* HttpServerRequest.HttpServerRequest
      const conversationId = new URL(req.url, "http://localhost").searchParams.get("conversationId") ?? undefined
      if (conversationId !== undefined && !isRouteId(conversationId)) return yield* json(422, malformed)
      yield* deleteConversation({ accountId: session.accountId, userId: session.userId, businessId }, conversationId)
      return yield* json(200, { deleted: true })
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "ConversationUnavailable" })))),
  )
  // Business memory in its own chain, for the same HttpRouter arity reason.
  const memoryApi = router.pipe(
    // Business memory: the notes the agent keeps about this business, for the team to read, add and forget.
    HttpRouter.get("/api/businesses/:id/memory", withSession(session => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const businessId = params["id"] ?? ""
      if (!isRouteId(businessId)) return yield* json(422, malformed)
      if (!(yield* (yield* BusinessRepository).getScoped(session.accountId, businessId))) return yield* json(404, { _tag: "BusinessNotFound" })
      return yield* json(200, { memories: yield* listMemories(session.accountId, businessId), limit: MAX_ACTIVE }, { "cache-control": "no-store" })
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "MemoryUnavailable" })))),
    HttpRouter.post("/api/businesses/:id/memory", withSession(session => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const businessId = params["id"] ?? ""
      if (!isRouteId(businessId)) return yield* json(422, malformed)
      if (!(yield* agentOriginAllowed)) return yield* json(403, { _tag: "OriginRefused" })
      if (!(yield* (yield* BusinessRepository).getScoped(session.accountId, businessId))) return yield* json(404, { _tag: "BusinessNotFound" })
      const body = decodeRequest(Remember, yield* readJson)
      if (!body) return yield* json(422, malformed)
      const result = yield* rememberNote({ accountId: session.accountId, userId: session.userId, businessId }, body, "OPERATOR")
      return yield* json(result.saved ? 201 : 200, result)
    })).pipe(Effect.catchAll(e => {
      const tag = typeof e === "object" && e !== null && "_tag" in e ? e._tag : null
      return json(tag === "NotAuthenticated" ? 401 : tag === "MemoryFull" ? 409 : 500, { _tag: tag === "MemoryFull" ? "MemoryFull" : "MemoryUnavailable" })
    }))),
    HttpRouter.post("/api/businesses/:id/memory/:memoryId/forget", withSession(session => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const businessId = params["id"] ?? "", memoryId = params["memoryId"] ?? ""
      if (!isRouteId(businessId) || !isRouteId(memoryId)) return yield* json(422, malformed)
      if (!(yield* agentOriginAllowed)) return yield* json(403, { _tag: "OriginRefused" })
      if (!(yield* forgetNote({ accountId: session.accountId, userId: session.userId, businessId }, memoryId))) return yield* json(404, { _tag: "MemoryNotFound" })
      return yield* json(200, { forgotten: true })
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "MemoryUnavailable" })))),
    // A server access log, for AI crawler and AI referral traffic. Only aggregates are kept.
    HttpRouter.post("/api/businesses/:id/ai-traffic-logs", withSession(session => Effect.gen(function*() {
      const { params } = yield* HttpRouter.RouteContext
      const businessId = params["id"] ?? ""
      if (!isRouteId(businessId)) return yield* json(422, malformed)
      if (!(yield* agentOriginAllowed)) return yield* json(403, { _tag: "OriginRefused" })
      if (!(yield* (yield* BusinessRepository).getScoped(session.accountId, businessId))) return yield* json(404, { _tag: "BusinessNotFound" })
      const req = yield* HttpServerRequest.HttpServerRequest
      if (Number(req.headers["content-length"] ?? 0) > MAX_LOG_BYTES) return yield* json(413, { _tag: "LogTooLarge", maxBytes: MAX_LOG_BYTES })
      const text = yield* req.text
      if (!text.trim() || Buffer.byteLength(text) > MAX_LOG_BYTES) return yield* json(text.trim() ? 413 : 422, { _tag: text.trim() ? "LogTooLarge" : "EmptyLog", maxBytes: MAX_LOG_BYTES })
      const name = new URL(req.url, "http://localhost").searchParams.get("name")
      const result = yield* importTrafficLog({ accountId: session.accountId, userId: session.userId, businessId }, text, name)
      return yield* json(result.saved ? 201 : 422, result.saved ? result : { _tag: "UnrecognizedLog", lines: result.lines })
    })).pipe(Effect.catchAll(e => json(typeof e === "object" && e !== null && "_tag" in e && e._tag === "NotAuthenticated" ? 401 : 500, { _tag: "LogUnavailable" }))))
  )
  // Discovery V1 lives in a third chain for the same HttpRouter arity
  // reason: scopes, runs (QUEUED immediately, 409 on duplicate active),
  // and candidate summaries grouped per page + lineage.
  const toDiscoveryRunDto = (
    r: DiscoveryRunRow,
    skippedByReason: ReadonlyArray<{ reason: string; count: number }>,
  ) => {
    // pages_skipped_robots already counts every robots-denied page (seed and
    // crawl time); frontier SKIPPED rows with other reasons add the rest, so
    // robots-denied pages are never double-counted.
    const otherSkipped = skippedByReason
      .filter((s) => s.reason !== "ROBOTS_DISALLOWED")
      .reduce((n, s) => n + s.count, 0)
    return {
      id: r.id,
      scope_id: r.scopeId,
      state: r.state,
      queued_at: r.queuedAt,
      started_at: r.startedAt,
      completed_at: r.completedAt,
      partial_reason: r.state === "PARTIAL" ? (r.failureDetailSafe ?? r.failureClass) : null,
      failure_reason: r.state === "FAILED" ? (r.failureDetailSafe ?? r.failureClass) : null,
      pages_checked: r.pagesFetched + r.pagesNotModified + r.pagesFailed,
      pages_skipped: r.pagesSkippedRobots + otherSkipped,
      candidates_found: r.candidatesFound,
    }
  }

  const discoveryApi = router.pipe(
    HttpRouter.get(
      "/api/businesses/:id/discovery/scopes",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const found = yield* loadDiscoveryScopes(session.accountId, businessId)
          if (!found) return yield* json(404, { _tag: "BusinessNotFound" })
          return yield* json(200, {
            scopes: found.map((s) => ({
              id: s.id,
              business_id: s.businessId,
              root_url: s.rootUrl,
              canonical_origin: s.canonicalOrigin,
              path_prefix: s.pathPrefix,
              enabled: s.enabled,
              ownership_assertion: s.ownershipAssertion,
              created_at: s.createdAt,
            })),
          })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.post(
      "/api/businesses/:id/discovery/scopes",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const raw = (yield* readJson) as unknown as { root_url?: unknown } | null
          const checked = validateDiscoveryScopeRoot(raw !== null && typeof raw === "object" ? (raw as Record<string, unknown>)["root_url"] : null)
          if (!checked.ok) return yield* json(422, { _tag: "InvalidFactValue", reason: checked.reason })
          const scopes = yield* DiscoveryScopeRepository
          const dup = (yield* scopes.listByBusiness(businessId)).find(
            (s) => s.canonicalOrigin === checked.canonicalOrigin && s.pathPrefix === checked.pathPrefix,
          )
          if (dup) return yield* json(409, { _tag: "Conflict", message: "scope exists" })
          const created = yield* scopes
            .create({ businessId, rootUrl: checked.rootUrl, canonicalOrigin: checked.canonicalOrigin, pathPrefix: checked.pathPrefix })
            .pipe(
              Effect.catchAll((e) =>
                /duplicate/i.test(String(e)) ? Effect.succeed(null) : Effect.fail(e),
              ),
            )
          if (!created) return yield* json(409, { _tag: "Conflict", message: "scope exists" })
          return yield* json(200, {
            scope: {
              id: created.id,
              business_id: created.businessId,
              root_url: created.rootUrl,
              canonical_origin: created.canonicalOrigin,
              path_prefix: created.pathPrefix,
              enabled: created.enabled,
              ownership_assertion: created.ownershipAssertion,
              created_at: created.createdAt,
            },
          })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.get(
      "/api/businesses/:id/discovery/runs",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const req = yield* HttpServerRequest.HttpServerRequest
          const scopeId = new URL(req.url, "http://localhost").searchParams.get("scope_id")
          if (scopeId !== null && !isRouteId(scopeId)) return yield* json(422, malformed)
          const found = yield* loadDiscoveryRuns(session.accountId, businessId, scopeId ?? undefined)
          if (!found) return yield* json(404, { _tag: "BusinessNotFound" })
          const frontier = yield* DiscoveryFrontierRepository
          const dtos = yield* Effect.forEach(found, (r) =>
            Effect.map(frontier.skippedByReason(businessId, r.id), (reasons) => toDiscoveryRunDto(r, reasons)),
          )
          return yield* json(200, { runs: dtos })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.post(
      "/api/businesses/:id/discovery/runs",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const biz = yield* BusinessRepository
          if (!(yield* biz.getScoped(session.accountId, businessId))) {
            return yield* json(404, { _tag: "BusinessNotFound" })
          }
          const raw = (yield* readJson) as unknown as { scope_id?: unknown } | null
          const scopeId = raw !== null && typeof raw === "object" ? (raw as Record<string, unknown>)["scope_id"] : null
          if (typeof scopeId !== "string" || !isRouteId(scopeId)) {
            return yield* json(422, { _tag: "InvalidFactValue", reason: "scope_id required" })
          }
          const scopes = yield* DiscoveryScopeRepository
          if (!(yield* scopes.getScoped(businessId, scopeId))) {
            // Unknown or cross-account scope: 404 without leaking existence.
            return yield* json(404, { _tag: "ScopeNotFound" })
          }
          const runs = yield* DiscoveryRunRepository
          if (isDuplicateActiveRun(yield* runs.listByScope(businessId, scopeId), scopeId)) {
            return yield* json(409, { _tag: "Conflict", message: "scope already has an active run" })
          }
          // QUEUED immediately; the DiscoveryRunner claims it. No sync scan.
          const created = yield* runs
            .enqueue({ businessId, scopeId, matcherVersion: MATCHER_VERSION, policyVersion: POLICY_VERSION })
            .pipe(
              Effect.catchAll((e) =>
                e instanceof DiscoveryActiveRunConflict ? Effect.succeed(null) : Effect.fail(e),
              ),
            )
          if (!created) return yield* json(409, { _tag: "Conflict", message: "scope already has an active run" })
          return yield* json(200, { run: toDiscoveryRunDto(created, []) })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
    HttpRouter.get(
      "/api/businesses/:id/discovery/candidates",
      withSession((session) =>
        Effect.gen(function*() {
          const params = yield* HttpRouter.RouteContext
          const businessId = (params.params as Record<string, string>)["id"] as string
          if (!isRouteId(businessId)) return yield* json(422, malformed)
          const req = yield* HttpServerRequest.HttpServerRequest
          const query = new URL(req.url, "http://localhost").searchParams
          const scopeId = query.get("scope_id")
          const runId = query.get("run_id")
          if (scopeId === null && runId === null) return yield* json(422, malformed)
          if (scopeId !== null && !isRouteId(scopeId)) return yield* json(422, malformed)
          if (runId !== null && !isRouteId(runId)) return yield* json(422, malformed)
          const found = yield* loadDiscoveryCandidates(session.accountId, businessId, {
            ...(scopeId !== null ? { scopeId } : {}),
            ...(runId !== null ? { runId } : {}),
          })
          if (!found) return yield* json(404, { _tag: "BusinessNotFound" })
          return yield* json(200, found)
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
  )
  // Archive or restore a business: out of the lists and scheduled work, nothing deleted.
  const archiveApi = HttpRouter.empty.pipe(
    HttpRouter.post(
      "/api/businesses/:id/archive",
      withSession((session) =>
        Effect.gen(function*() {
          const { params } = yield* HttpRouter.RouteContext
          const body = (yield* readJson) as { archived?: unknown } | null
          if (typeof body?.archived !== "boolean" || !isRouteId(params["id"] ?? "")) return yield* json(422, malformed)
          const ok = yield* (yield* BusinessRepository).setArchived(session.accountId, params["id"] ?? "", body.archived)
          return ok ? yield* json(200, { archived: body.archived }) : yield* json(404, { _tag: "BusinessNotFound" })
        }),
      ).pipe(Effect.catchAll(failureResponse)),
    ),
  )
  const routes = HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(campaignPublicationApi(withSession), HttpRouter.concat(campaignResultsApi(withSession), HttpRouter.concat(strategyApi(withSession), channelsApi(withSession)))), HttpRouter.concat(desktopOAuthApi(), artifactsApi(withSession))), HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(accountActionsApi(withSession), HttpRouter.concat(contentCalendarApi(withSession), insiderKnowledgeApi(withSession))), HttpRouter.concat(campaignsApi(withSession), campaignOutcomeApi(withSession))), HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(agentRequestApi(withSession), objectivesApi(withSession)), followupPolicyApi(withSession)), HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(runtimeApi, harnessApi(withSession)), HttpRouter.concat(decisionApi(withSession), connectionRequestApi(withSession))), HttpRouter.concat(
    HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(api, archiveApi), productApi), discoveryApi), memoryApi),
    HttpRouter.concat(HttpRouter.concat(siteApi(withSession), assayApi(withSession)), HttpRouter.concat(HttpRouter.concat(recordApi(withSession), HttpRouter.concat(HttpRouter.concat(acquisitionApi(withSession), HttpRouter.concat(wordpressApi(withSession), HttpRouter.concat(webflowApi(withSession), connectionsApi(withSession)))), HttpRouter.concat(trackingScheduleApi(withSession), HttpRouter.concat(HttpRouter.concat(answerScheduleApi(withSession), HttpRouter.concat(aiSearchApi(withSession), HttpRouter.concat(ugcApi(withSession), ugcCatalogApi(withSession)))), HttpRouter.concat(researchConnectionsApi(withSession), HttpRouter.concat(mcpGrantsApi(withSession), HttpRouter.concat(mcpApi, HttpRouter.concat(aiTrafficFeedApi(withSession), HttpRouter.concat(mcpConnectionsApi(withSession), HttpRouter.concat(playbooksApi(withSession), HttpRouter.concat(chatSharesApi(withSession), HttpRouter.concat(usageApi(withSession), HttpRouter.concat(decisionFeedbackApi(withSession), HttpRouter.concat(capabilitySignalsApi(withSession), HttpRouter.concat(agentRollbackApi(withSession), HttpRouter.concat(liveChangesApi(withSession), pluginsApi(withSession))))))))))))))))), HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(agentProposalApi(withSession), growthApi(withSession)), growthMeasurementApi(withSession)), HttpRouter.concat(growthReportApi(withSession), HttpRouter.concat(growthExecutionApi(withSession), HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(HttpRouter.concat(growthGa4Api(withSession), searchConsoleApi(withSession)), HttpRouter.concat(HttpRouter.concat(adsApi(withSession), revenueApi(withSession)), acquisitionSuggestionApi(withSession))), briefApi(withSession)), setupApi(withSession, setupDraft))))))),
  )))))
  return HttpRouter.concat(nativeToolsApi(withSession), HttpRouter.concat(routes, HttpRouter.concat(prospectingApi(withSession), outreachPublicApi)))
}

/** The served app: every route behind the business-ownership check, all behind the origin check. */
export const makeRouter = () => withOriginGuard(HttpRouter.use(makeRoutes(), withBusinessAccess(requireSession)))

export const RepoLayers = {
  GrowthRepositoriesLive,
  SetupRepositoryLive,
  GrowthMeasurementRepositoryLive,
  AgentProposalRepositoryLive,
  AssayRepositoryLive,
  AssayReviewRepositoryLive,
  BusinessRepositoryLive,
  FactRepositoryLive,
  QuestionRepositoryLive,
  CheckRunRepositoryLive,
  ObservationRepositoryLive,
  ClaimRepositoryLive,
  JudgmentRepositoryLive,
  ReobservationIntentRepositoryLive,
  ReobservationRepositoryLive,
  ProductReadRepositoryLive,
  DiscoveryScopeRepositoryLive,
  DiscoveryRunRepositoryLive,
  DiscoveryFrontierRepositoryLive,
  SiteTargetRepositoryLive,
  SiteRunRepositoryLive,
  SitePageObservationRepositoryLive,
  SiteFindingRepositoryLive,
  SiteFindingEventRepositoryLive,
  SiteFixProposalRepositoryLive,
  SiteMutationRepositoryLive,
  SiteVerificationRepositoryLive,
  SiteOperatorEventRepositoryLive,
  SiteGscRepositoryLive,
}
