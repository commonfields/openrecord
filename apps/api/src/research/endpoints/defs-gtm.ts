// Direct provider contracts, written from each provider's official reference.
// These are research reads, including POST searches; no contact is sent a message.
import { Schema } from "effect"
import { Domain, normalizeDomain } from "../inputs.js"
import { compactJson } from "./generated.js"
import { arr, none, num, obj, ok, txt } from "./defs-public.js"
import type { AnyEndpoint, Parsed, Provider } from "./types.js"

const Key = /^[\x21-\x7e]{16,400}$/
export const GTM_PROVIDERS: ReadonlyArray<Provider> = [
  { id: "apollo", name: "Apollo", hosts: ["api.apollo.io"], auth: { kind: "api_key", in: "header", name: "x-api-key" }, paid: true,
    connect: { how: "Create an Apollo API key with company search, company and people enrichment, job postings and people search access. Calls use your own account credits and eligibility.", url: "https://developer.apollo.io/keys", format: Key, example: "Your Apollo API key" }, note: "Direct Apollo data; plans, credits and API permissions apply. A matched company or person is not a qualified lead. Search can return masked names; never invent the missing name." },
  { id: "hunter", name: "Hunter", hosts: ["api.hunter.io"], auth: { kind: "api_key", in: "query", name: "api_key" }, paid: true,
    connect: { how: "Copy your Hunter API key. Email finding and verification spend your account's credits; a found or valid address does not grant permission to contact it.", url: "https://hunter.io/api-keys", format: Key, example: "Your Hunter API key" }, note: "Direct Hunter lookup and verification. Catch-all and unknown results are not deliverable confirmations. No emails are sent." },
  { id: "harvest", name: "HarvestAPI", hosts: ["api.harvestapi.io"], auth: { kind: "api_key", in: "header", name: "X-API-Key" }, paid: true,
    connect: { how: "Create a HarvestAPI key for public LinkedIn posts. Provider credits and access terms apply.", url: "https://harvestapi.io/admin/api-keys", format: Key, example: "Your HarvestAPI key" }, note: "Public LinkedIn content returned by HarvestAPI; not a LinkedIn login, private-message connection or posting permission." },
  { id: "aiark", name: "AI Ark", hosts: ["api.ai-ark.com"], auth: { kind: "api_key", in: "header", name: "X-TOKEN" }, paid: true,
    connect: { how: "Create an AI Ark API token with mobile finder access. Phone lookups are billed to your own account; identity and permission to contact still require review.", url: "https://app.ai-ark.com/settings/api-management/dashboard", format: Key, example: "Your AI Ark API token" }, note: "Direct AI Ark mobile lookup. A returned number is provider data, not verified ownership or consent to call." },
]
const Text = Schema.String.pipe(Schema.minLength(2), Schema.maxLength(160), Schema.pattern(/^[^\r\n*]+$/))
const Limit = Schema.optional(Schema.Int.pipe(Schema.between(1, 100)))
const Page = Schema.optional(Schema.Int.pipe(Schema.between(1, 500)))
const LinkedIn = Schema.String.pipe(Schema.maxLength(300), Schema.pattern(/^https:\/\/(www\.)?linkedin\.com\/in\/[A-Za-z0-9%_-]+\/?$/))
const Email = Schema.String.pipe(Schema.maxLength(254), Schema.pattern(/^[^\s@]+@[^\s@]+\.[^\s@]+$/))
const Companies = Schema.Struct({ keywords: Text, locations: Schema.optional(Schema.Array(Text).pipe(Schema.maxItems(10))), limit: Limit, page: Page })
const People = Schema.Struct({ domain: Domain, titles: Schema.Array(Text).pipe(Schema.minItems(1), Schema.maxItems(10)), limit: Limit, page: Page })
const DomainIn = Schema.Struct({ domain: Domain })
const Jobs = Schema.Struct({ organizationId: Schema.String.pipe(Schema.pattern(/^[a-fA-F0-9]{24}$/)), limit: Limit, page: Page })
const Find = Schema.Struct({ domain: Domain, firstName: Text, lastName: Text })
const Posts = Schema.Struct({ profile: LinkedIn, page: Page, paginationToken: Schema.optional(Schema.String.pipe(Schema.maxLength(1000))) })
const Phone = Schema.Union(Schema.Struct({ linkedin: LinkedIn }), Schema.Struct({ domain: Domain, name: Text }))
const apollo = "https://api.apollo.io/api/v1"
const hunter = "https://api.hunter.io/v2"
const apolloSearch = (path: string, pairs: Array<[string,string]>) => ({ method: "POST" as const, url: `${apollo}${path}?${new URLSearchParams(pairs)}` })
const error = (j: unknown) => { const o = obj(j); return o["error"] || o["error_message"] || arr(o["errors"]).length ? { failed: "PROVIDER_FAILED" } as const : null }
const list = (j: unknown, key: string, note: string): Parsed => {
  const failed = error(j); if (failed) return failed
  const o = obj(j)
  if (!Array.isArray(o[key])) return { failed: "MALFORMED" }
  const rows = arr(o[key])
  return rows.length ? ok({ items: rows.slice(0,100).map(x => compactJson(x)), returned: rows.length, total: num(o["total_entries"] ?? obj(o["pagination"])["total_entries"]), pagination: compactJson(o["pagination"]) }, { note }) : none(note)
}

export const GTM_ENDPOINTS: ReadonlyArray<AnyEndpoint> = [
  { id: "gtm.accounts", provider: "apollo", platform: "gtm", title: "Build a target company list", label: "SEEN", input: Companies, docs: "https://docs.apollo.io/reference/organization-search",
    description: "Search company accounts by keywords and optional locations on your own Apollo account. One bounded page; provider filters and coverage are not proof of buying intent.", subject: (i: typeof Companies.Type) => i.keywords.toLowerCase(),
    request: (i: typeof Companies.Type) => apolloSearch("/mixed_companies/search", [["q_organization_keyword_tags[]",i.keywords], ...(i.locations ?? []).map(location => ["organization_locations[]",location] satisfies [string,string]), ["per_page",String(i.limit ?? 25)],["page",String(i.page ?? 1)]]),
    parse: j => list(j, "organizations", "Apollo's company database at observation time; verify fit and identity before enrichment.") },
  { id: "gtm.company", provider: "apollo", platform: "gtm", title: "Company enrichment and technology stack", label: "ESTIMATED", input: DomainIn, docs: "https://docs.apollo.io/reference/organization-enrichment",
    description: "Enrich a company domain with Apollo's firmographics and detected technologies. Headcount, revenue and technology detection may be estimates or stale; not observed internal systems.", subject: (i: typeof DomainIn.Type) => normalizeDomain(i.domain)!,
    request: (i: typeof DomainIn.Type) => ({ method: "GET", url: `${apollo}/organizations/enrich`, query: { domain: normalizeDomain(i.domain)! } }),
    parse: j => { const failed = error(j); if (failed) return failed; const organization = obj(obj(j)["organization"]); return Object.keys(organization).length ? ok({ label: "ESTIMATED", organization: compactJson(organization), technologies: compactJson(organization["current_technologies"] ?? organization["technologies"] ?? []) }) : none("No company matched; not proof the business does not exist.") } },
  { id: "gtm.hiring", provider: "apollo", platform: "gtm", title: "Company job postings", label: "SEEN", input: Jobs, docs: "https://docs.apollo.io/reference/organization-jobs-postings",
    description: "Read job postings for an Apollo organization ID from company search or enrichment. Posting activity is a signal to review, not proof of funding, purchase intent or a current vacancy.", subject: (i: typeof Jobs.Type) => i.organizationId,
    request: (i: typeof Jobs.Type) => ({ method: "GET", url: `${apollo}/organizations/${i.organizationId}/job_postings`, query: { per_page: i.limit ?? 25, page: i.page ?? 1 } }), parse: j => list(j, "organization_job_postings", "Provider job-posting records; confirm whether each role is still open.") },
  { id: "gtm.decision_makers", provider: "apollo", platform: "gtm", title: "Find people by employer and role", label: "SEEN", input: People, docs: "https://docs.apollo.io/reference/people-api-search",
    description: "Find possible decision-makers by company domain and job titles. People search does not reveal email or phone and may mask names. Employment may refer to past roles; confirm current employer and authority.", subject: (i: typeof People.Type) => normalizeDomain(i.domain)!,
    request: (i: typeof People.Type) => apolloSearch("/mixed_people/api_search", [["q_organization_domains_list[]",normalizeDomain(i.domain)!], ...i.titles.map(title => ["person_titles[]",title] satisfies [string,string]), ["include_similar_titles","false"],["per_page",String(i.limit ?? 25)],["page",String(i.page ?? 1)]]), parse: j => list(j, "people", "Candidate people only; confirm current employer, unmasked name and role. No email or phone is revealed by this search.") },
  { id: "gtm.person", provider: "apollo", platform: "gtm", title: "Resolve a candidate person's full profile", label: "SEEN", input: Schema.Struct({ personId: Schema.String.pipe(Schema.pattern(/^[a-fA-F0-9]{24}$/)) }), docs: "https://docs.apollo.io/reference/people-enrichment",
    description: "Resolve an Apollo candidate ID to its available full name, employer and LinkedIn profile before contact research. Personal-email reveal, mobile reveal and enrichment waterfalls are disabled. Matching may consume provider credits; preserve match confidence and confirm current employment.", subject: (i: { personId: string }) => i.personId,
    request: (i: { personId: string }) => ({ method: "POST", url: `${apollo}/people/match`, query: { id: i.personId, reveal_personal_emails: false, reveal_phone_number: false, run_waterfall_email: false, run_waterfall_phone: false } }),
    parse: j => { const failed = error(j); if (failed) return failed; const p = obj(obj(j)["person"]); return Object.keys(p).length ? ok({ person: compactJson(p), matchConfidence: txt(obj(j)["match_confidence"] ?? p["match_confidence"],40) }, { note: "Provider identity match, not proof of current employment or consent. Never substitute an obfuscated name for a complete name." }) : none("The provider did not return a person match.") } },
  { id: "gtm.linkedin_posts", provider: "harvest", platform: "gtm", title: "Read a person's public LinkedIn posts", label: "SEEN", input: Posts, docs: "https://docs.harvestapi.io/linkedin-api-reference/profile/profile-posts",
    description: "Read one bounded page of public posts for a known LinkedIn profile. Use the returned pagination token when present. Posts support research and personalization, not private access or consent to outreach.", subject: (i: typeof Posts.Type) => i.profile,
    request: (i: typeof Posts.Type) => ({ method: "GET", url: "https://api.harvestapi.io/linkedin/profile-posts", query: { profile: i.profile, page: i.page ?? 1, paginationToken: i.paginationToken } }), parse: j => list(j, "elements", "Public posts as this provider returned them, not the person's private activity.") },
  { id: "gtm.work_email", provider: "hunter", platform: "gtm", title: "Find a person's work email", label: "INFERRED", input: Find, docs: "https://hunter.io/api-documentation/v2#email-finder",
    description: "Find a work email from a confirmed full name and company domain. Preserve whether the address was found or inferred and its verification date. A match does not authorize outreach; verify separately.", subject: (i: typeof Find.Type) => `${i.firstName} ${i.lastName} @ ${normalizeDomain(i.domain)}`,
    request: (i: typeof Find.Type) => ({ method: "GET", url: `${hunter}/email-finder`, query: { domain: normalizeDomain(i.domain)!, first_name: i.firstName, last_name: i.lastName } }),
    parse: j => { const failed = error(j); if (failed) return failed; const d = obj(obj(j)["data"]); return typeof d["email"] === "string" ? ok({ email: txt(d["email"],254), provenance: txt(d["provenance"],40), score: num(d["score"]), verification: compactJson(d["verification"]), sources: compactJson(d["sources"]) }, { note: "A guessed or found address is not a fresh deliverability check or permission to send." }) : none("No work email returned.") } },
  { id: "gtm.verify_email", provider: "hunter", platform: "gtm", title: "Verify an email address", label: "SEEN", input: Schema.Struct({ email: Email }), cache: "none", docs: "https://hunter.io/api-documentation/v2#email-verifier",
    description: "Ask Hunter to assess an email's deliverability now. Preserve valid, invalid, accept-all and unknown distinctions. Pending verification is not a completed result. No email is sent by OpenRecord.", subject: (i: { email: string }) => i.email.toLowerCase(),
    request: (i: { email: string }) => ({ method: "GET", url: `${hunter}/email-verifier`, query: { email: i.email } }),
    parse: j => { const failed = error(j); if (failed) return failed; const d = obj(obj(j)["data"]); const status = txt(d["status"],40); return status ? ok({ assessment: status, result: txt(d["result"],40), score: num(d["score"]), acceptAll: d["accept_all"] === true, email: txt(d["email"],254) }, { note: "Provider assessment at this time, not guaranteed delivery, recipient identity or consent. Catch-all and unknown need review." }) : { failed: "VERIFICATION_PENDING" } } },
  { id: "gtm.phone", provider: "aiark", platform: "gtm", title: "Find a phone number for a known person", label: "SEEN", input: Phone, docs: "https://docs.ai-ark.com/reference/people-mobile-phone-finder-v2",
    description: "Look up a person's phone by public LinkedIn profile or confirmed name and company domain. A no-match is unknown; a number does not establish current ownership, reachability or consent to call.", subject: (i: typeof Phone.Type) => "linkedin" in i ? i.linkedin : `${i.name} @ ${normalizeDomain(i.domain)}`,
    request: (i: typeof Phone.Type) => ({ method: "POST", url: "https://api.ai-ark.com/api/developer-portal/v2/people/mobile-phone-finder", body: "linkedin" in i ? { linkedin: i.linkedin } : { domain: normalizeDomain(i.domain)!, name: i.name } }),
    parse: j => { const failed = error(j); if (failed) return failed; const data = obj(j)["data"]; return data && typeof data === "object" && Object.keys(data).length ? ok({ match: compactJson(data) }, { note: "Provider match only. Confirm identity, phone ownership and permission before contacting." }) : none("No person or phone matched; nothing was verified.") } },
]
