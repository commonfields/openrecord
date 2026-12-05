import type { Provider, Request } from "./endpoints/types.js"
import type { LocalReadInput } from "./local-business-input.js"

export const LOCAL_PROVIDERS: ReadonlyArray<Provider> = [
  { id: "serper", name: "Serper", hosts: ["google.serper.dev", "scrape.serper.dev"], auth: { kind: "api_key", in: "header", name: "X-API-KEY" }, paid: true,
    connect: { url: "https://serper.dev/api-keys", how: "Create a Serper API key for Maps, reviews, web search and website extraction. Calls use your own Serper credits.", format: /^[A-Za-z0-9_-]{16,200}$/, example: "Your Serper API key" }, note: "Public Google results and website content reported by Serper. Provider credits and terms apply." },
  { id: "scrapecreators", name: "ScrapeCreators", hosts: ["api.scrapecreators.com"], auth: { kind: "api_key", in: "header", name: "x-api-key" }, paid: true,
    connect: { url: "https://app.scrapecreators.com", how: "Copy your ScrapeCreators API key from its dashboard for public social profiles and Google ads.", format: /^[A-Za-z0-9_-]{16,200}$/, example: "Your ScrapeCreators API key" }, note: "Public profile and ad data as reported by ScrapeCreators. Credits are billed directly to your account." },
  { id: "crawl4ai", name: "Crawl4AI", hosts: ["api.crawl4ai.com"], auth: { kind: "bearer" }, paid: true,
    connect: { url: "https://crawl4ai.com/app/", how: "Create a Crawl4AI API key for Facebook profiles and Meta Ad Library research.", format: /^[A-Za-z0-9_-]{16,200}$/, example: "sk_live_..." }, note: "Public page and ad research from Crawl4AI. A matched company name can be ambiguous; verify its identity. Your provider credits apply." },
  { id: "localfalcon", name: "Local Falcon", hosts: ["api.localfalcon.com"], auth: { kind: "bearer" }, paid: true,
    connect: { url: "https://www.localfalcon.com/api/credentials/", how: "Enable On-Demand API access and copy the API key. Subscription and request charges apply directly to your account.", format: /^[A-Za-z0-9._-]{16,300}$/, example: "Your Local Falcon API key" }, note: "Google Maps rank observed for one keyword at one geographic point. Subscription and request charges apply. No redistribution of provider service access." },
  { id: "mapsdata", name: "MapsData", hosts: ["mapsdata.ai"], auth: { kind: "bearer" }, paid: true,
    connect: { url: "https://mapsdata.ai/settings", how: "Create a MapsData API key. Discovery jobs spend your account's scraping credits when delivered.", format: /^[A-Za-z0-9_-]{16,200}$/, example: "mdk_live_..." }, note: "Asynchronous Google Maps discovery and public email enrichment. A queued job is pending; results and credit usage arrive later." },
  { id: "openrouter_local", name: "OpenRouter (evidence judge)", hosts: ["openrouter.ai"], auth: { kind: "bearer" }, paid: true,
    connect: { url: "https://openrouter.ai/keys", how: "Create an OpenRouter API key with a spending limit for TypeSafe Jev evidence decisions.", format: /^[A-Za-z0-9_-]{16,200}$/, example: "sk-or-..." }, note: "Model inference over supplied evidence, never independent verification. Your OpenRouter spending limit and model charges apply." },
]

type Operation = typeof LocalReadInput.Type["operation"] | "job_status" | "job_results"
export const LOCAL_SOURCES = {
  search: { provider: "serper", path: "/maps", method: "POST" },
  reviews: { provider: "serper", path: "/reviews", method: "POST" },
  website: { provider: "serper", path: "/", method: "POST" },
  web_search: { provider: "serper", path: "/search", method: "POST" },
  instagram: { provider: "scrapecreators", path: "/v1/instagram/profile", method: "GET" },
  youtube: { provider: "scrapecreators", path: "/v1/youtube/channel", method: "GET" },
  google_ads: { provider: "scrapecreators", path: "/v1/google/company/ads", method: "GET" },
  google_advertisers: { provider: "scrapecreators", path: "/v1/google/adLibrary/advertisers/search", method: "GET" },
  facebook: { provider: "crawl4ai", path: "/recipes/facebook-profile", method: "POST" },
  meta_ads: { provider: "crawl4ai", path: "/recipes/meta-ads-advertiser", method: "POST" },
  maps_rank: { provider: "localfalcon", path: "/v1/result/", method: "GET" },
  category_search: { provider: "mapsdata", path: "/categories", method: "GET" },
  category_validate: { provider: "mapsdata", path: "/categories/validate", method: "GET" },
  regions: { provider: "mapsdata", path: "/regions", method: "GET" },
  usage: { provider: "mapsdata", path: "/usage", method: "GET" },
  bulk_validate: { provider: "mapsdata", path: "/jobs", method: "POST" },
  bulk_discovery: { provider: "mapsdata", path: "/jobs", method: "POST" },
  job_status: { provider: "mapsdata", path: "/jobs/", method: "GET" },
  job_results: { provider: "mapsdata", path: "/jobs/", method: "GET" },
  judge: { provider: "openrouter_local", path: "/api/alpha/decisions", method: "POST" },
} as const satisfies Record<Operation, { provider: string; path: string; method: "GET" | "POST" }>

/** Closed provider paths; caller data can never select a host or authorization header. */
export const localRequest = (input: typeof LocalReadInput.Type, observationId?: string): Request => {
  const source = LOCAL_SOURCES[input.operation]
  let parameters: Record<string, string | number | boolean | undefined> | Record<string, unknown> = { ...input.parameters }
  switch (input.operation) {
    case "search": parameters = { q: input.parameters.q, hl: input.parameters.language }; break
    case "reviews": parameters = { placeId: input.parameters.place_id, sortBy: input.parameters.sort, nextPageToken: input.parameters.cursor }; break
    case "website": parameters = { url: input.parameters.url, includeMarkdown: true, includeLinks: true }; break
    case "web_search": parameters = { q: input.parameters.q, num: Math.max(10, input.parameters.limit ?? 10) }; break
    case "instagram": parameters = { handle: input.parameters.username }; break
    case "youtube": parameters = { channelId: input.parameters.channel_id }; break
    case "facebook": parameters = { profile: input.parameters.url }; break
    case "meta_ads": parameters = { page: input.parameters.page_id ?? input.parameters.company_domain ?? input.parameters.company_name, limit: 20, active_status: "active" }; break
    case "google_ads": parameters = { ...input.parameters, get_ad_details: "false" }; break
    case "bulk_validate": parameters = { ...input.parameters, dry_run: true, limit_basis: "rows", max_emails_per_company: 1, include_variants: false }; break
    case "bulk_discovery": parameters = { ...input.parameters, limit_basis: "rows", max_emails_per_company: 1, include_variants: false }; break
    case "judge": parameters = { ...input.parameters, model: "typesafe/jev-1.13" }; break
  }
  const host = input.operation === "website" ? "scrape.serper.dev" : LOCAL_PROVIDERS.find(p => p.id === source.provider)!.hosts[0]!
  const prefix = source.provider === "mapsdata" ? "/api/v1" : ""
  return {
    method: source.method, url: `https://${host}${prefix}${source.path}`,
    ...(source.method === "GET" ? { query: Object.fromEntries(Object.entries(parameters).filter(([, v]) => v !== undefined).map(([k, v]) => [k, String(v)])) } : { body: parameters }),
    ...(input.operation === "bulk_discovery" && observationId ? { headers: { "Idempotency-Key": observationId } } : {}),
  }
}
