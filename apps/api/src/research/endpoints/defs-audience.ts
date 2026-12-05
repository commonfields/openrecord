// Who follows an account: follower lists and the profiles behind them on X,
// TikTok and Instagram through the business's own TikHub key. Every list
// becomes the same follower shape. TikHub documents the request but not the
// row fields, so rows are read by known field names wherever they sit.
import { Schema } from "effect"
import { normalizeUrl } from "../inputs.js"
import { arr, obj, txt, num, ok, none } from "./defs-public.js"
import type { AnyEndpoint, Parsed, Provider } from "./types.js"

export const AUDIENCE_PROVIDERS: ReadonlyArray<Provider> = [{ id: "tikhub", name: "TikHub", hosts: ["api.tikhub.io"], auth: { kind: "bearer" }, paid: true,
  connect: { how: "Create a TikHub API token for public follower lists and profiles on X, TikTok and Instagram. Requests are billed to your TikHub balance.", url: "https://user.tikhub.io", format: /^[\x21-\x7e]{16,400}$/, example: "Your TikHub API token" },
  note: "Public follower lists and profiles as returned by TikHub. A list is the platform's own order; private accounts show no bio." }]

export const Follower = Schema.Struct({ platform: Schema.String, handle: Schema.String, name: Schema.NullOr(Schema.String), bio: Schema.NullOr(Schema.String), followers: Schema.NullOr(Schema.Number),
  location: Schema.NullOr(Schema.String), avatar: Schema.NullOr(Schema.String), website: Schema.NullOr(Schema.String), verified: Schema.NullOr(Schema.Boolean), createdAt: Schema.NullOr(Schema.String), badge: Schema.NullOr(Schema.String), private: Schema.NullOr(Schema.Boolean) })
export type Follower = typeof Follower.Type
export const Followers = Schema.Struct({ platform: Schema.String, account: Schema.String, followers: Schema.Array(Follower), next: Schema.NullOr(Schema.String) })

const Handle = Schema.String.pipe(Schema.pattern(/^@?[A-Za-z0-9._]{1,40}$/))
const Cursor = Schema.optional(Schema.String.pipe(Schema.pattern(/^[A-Za-z0-9_=:.,+/|-]{1,600}$/)))
const T = "https://api.tikhub.io/api/v1"
const handle = (h: string) => h.replace(/^@/, "").toLowerCase()
const at = (r: Record<string, unknown>, path: string) => path.split(".").reduce<unknown>((v, p) => v && typeof v === "object" ? (v as Record<string, unknown>)[p] : undefined, r)
const first = (r: Record<string, unknown>, paths: ReadonlyArray<string>) => { for (const p of paths) { const v = at(r, p); if (v !== undefined && v !== null && v !== "") return v } return null }
const list = (v: unknown): Record<string, unknown>[] => { let best: Record<string, unknown>[] = []
  const walk = (x: unknown, d: number) => { if (d > 5 || !x || typeof x !== "object") return
    if (Array.isArray(x)) { const rows = x.filter((y): y is Record<string, unknown> => !!y && typeof y === "object" && !Array.isArray(y)); if (rows.length > best.length) best = rows; return }
    for (const y of Object.values(x)) walk(y, d + 1) }
  walk(v, 0); return best }
const cursor = (v: unknown) => { const s = txt(v, 600); return s && s !== "0" && /^[A-Za-z0-9_=:.,+/|-]+$/.test(s) ? s : null }
const iso = (v: unknown) => { const n = num(v); if (n !== null) return n > 1e9 && n < 1e11 ? new Date(n * 1000).toISOString() : null; const s = txt(v, 80); const t = s ? Date.parse(s) : NaN; return Number.isNaN(t) ? null : new Date(t).toISOString() }
const envelope = (j: unknown): Parsed | null => { const r = obj(j); const code = num(r["code"]); return code !== null && code !== 200 ? { failed: code === 401 ? "AUTH" : code === 402 ? "BALANCE_EXHAUSTED" : "PROVIDER_FAILED" } : null }
const follower = (platform: string, r: Record<string, unknown>): Follower | null => {
  const h = txt(first(r, ["screen_name", "unique_id", "username", "handle", "legacy.screen_name"]), 60)
  if (!h) return null
  const avatar = txt(first(r, ["profile_image", "profile_image_url_https", "avatar_300x300.url_list.0", "avatar_thumb.url_list.0", "profile_pic_url", "avatar"]), 2000)
  return { platform, handle: h.toLowerCase(), name: txt(first(r, ["name", "nickname", "full_name", "displayName", "legacy.name"]), 120),
    bio: txt(first(r, ["description", "signature", "biography", "bio", "legacy.description"]), 600), followers: num(first(r, ["followers_count", "follower_count", "edge_followed_by.count", "followersCount", "legacy.followers_count"])),
    location: txt(first(r, ["location", "legacy.location"]), 120), avatar: avatar ? normalizeUrl(avatar.replace("_normal.", "_200x200.")) : null,
    website: (() => { const w = txt(first(r, ["url", "website", "external_url", "bio_links.0.url", "legacy.url"]), 2000); return w ? normalizeUrl(w) : null })(),
    verified: typeof first(r, ["blue_verified", "is_verified", "verified"]) === "boolean" ? first(r, ["blue_verified", "is_verified", "verified"]) as boolean : null,
    createdAt: iso(first(r, ["created_at", "create_time", "legacy.created_at"])), badge: txt(first(r, ["affiliates.label.description", "affiliates.description"]), 120),
    private: typeof first(r, ["is_private", "protected"]) === "boolean" ? first(r, ["is_private", "protected"]) as boolean : null }
}
const page = (platform: string, account: string, j: unknown, next: string | null): Parsed => {
  const failed = envelope(j); if (failed) return failed
  const rows = list(obj(j)["data"] ?? j).flatMap(r => { const f = follower(platform, r); return f ? [f] : [] })
  return rows.length ? ok({ platform, account, followers: rows.slice(0, 200), next }, { note: "One page of followers in the platform's own order. Counts cover the pages read, not the whole audience." })
    : none("No followers on this page.")
}
const profile = (platform: string, j: unknown, h: string): Parsed => {
  const failed = envelope(j); if (failed) return failed
  const d = obj(obj(j)["data"]), candidates = [obj(d["user"]), d, obj(obj(d["user"])["result"]), obj(obj(obj(d["user"])["result"])["legacy"])]
  const f = candidates.map(c => follower(platform, { ...c, screen_name: c["screen_name"] ?? c["username"] ?? h })).find(x => x && (x.bio || x.followers !== null))
  return f ? ok({ platform, account: h, followers: [f], next: null }, { note: "One public profile as returned." }) : none("No profile returned.")
}

const endpoint = (e: Omit<AnyEndpoint, "provider" | "platform" | "label" | "cache">): AnyEndpoint => ({ ...e, provider: "tikhub", platform: "audience", label: "SEEN", cache: "day" })
const XFollowers = Schema.Struct({ handle: Handle, cursor: Cursor })
const ByHandle = Schema.Struct({ handle: Handle })
const TikTokFollowers = Schema.Struct({ handle: Handle, secUserId: Schema.String.pipe(Schema.pattern(/^[A-Za-z0-9_-]{10,200}$/)), pageToken: Cursor, minTime: Schema.optional(Schema.Int.pipe(Schema.nonNegative())) })

export const AUDIENCE_ENDPOINTS: readonly AnyEndpoint[] = [
  endpoint({ id: "audience.x_followers", title: "An X account's followers", docs: "https://api.tikhub.io/#/Twitter-Web-API/fetch_user_followers_api_v1_twitter_web_fetch_user_followers_get",
    description: "Read one page (about 50) of an X account's followers: handle, name, follower count, stated location, verification, account age and company badge. Bios usually need audience.x_profile. Page on with cursor.",
    input: XFollowers, subject: (i: typeof XFollowers.Type) => handle(i.handle),
    request: (i: typeof XFollowers.Type) => ({ method: "GET", url: `${T}/twitter/web/fetch_user_followers`, query: { screen_name: handle(i.handle), cursor: i.cursor } }),
    parse: (j: unknown, i: typeof XFollowers.Type) => { const d = obj(obj(j)["data"]); return page("x", handle(i.handle), j, d["more_users"] === false ? null : cursor(d["next_cursor"])) } }),
  endpoint({ id: "audience.x_profile", title: "One X profile with bio", docs: "https://api.tikhub.io/#/Twitter-Web-API/fetch_user_profile_api_v1_twitter_web_fetch_user_profile_get",
    description: "Read one public X profile: bio, website, stated location, follower count and account age. Use it for followers whose list row has no bio.",
    input: ByHandle, subject: (i: typeof ByHandle.Type) => handle(i.handle),
    request: (i: typeof ByHandle.Type) => ({ method: "GET", url: `${T}/twitter/web/fetch_user_profile`, query: { screen_name: handle(i.handle) } }), parse: (j: unknown, i: typeof ByHandle.Type) => profile("x", j, handle(i.handle)) }),
  endpoint({ id: "audience.tiktok_ids", title: "A TikTok account's IDs", docs: "https://api.tikhub.io/#/TikTok-App-V3-API/fetch_user_country_by_username_api_v1_tiktok_app_v3_fetch_user_country_by_username_get",
    description: "Look up a TikTok username's user ID, secure user ID and country, needed before reading its followers.",
    input: ByHandle, subject: (i: typeof ByHandle.Type) => handle(i.handle),
    request: (i: typeof ByHandle.Type) => ({ method: "GET", url: `${T}/tiktok/app/v3/fetch_user_country_by_username`, query: { username: handle(i.handle) } }),
    parse: (j: unknown) => { const failed = envelope(j); if (failed) return failed; const d = obj(obj(j)["data"]); const sec = txt(d["sec_user_id"], 200)
      return sec ? ok({ userId: txt(d["user_id"], 40), secUserId: sec, country: txt(d["country"], 10) }) : none("No TikTok account with that username.") } }),
  endpoint({ id: "audience.tiktok_followers", title: "A TikTok account's followers", docs: "https://api.tikhub.io/#/TikTok-App-V3-API/fetch_user_follower_list_api_v1_tiktok_app_v3_fetch_user_follower_list_get",
    description: "Read one page of a TikTok account's followers with their bios: handle, nickname, bio, follower count, region and avatar. Needs secUserId from audience.tiktok_ids. Page on with pageToken.",
    input: TikTokFollowers, subject: (i: typeof TikTokFollowers.Type) => handle(i.handle),
    request: (i: typeof TikTokFollowers.Type) => ({ method: "GET", url: `${T}/tiktok/app/v3/fetch_user_follower_list`, query: { sec_user_id: i.secUserId, count: 50, min_time: i.minTime ?? 0, page_token: i.pageToken ?? "" } }),
    parse: (j: unknown, i: typeof TikTokFollowers.Type) => { const d = obj(obj(j)["data"]); return page("tiktok", handle(i.handle), j, d["has_more"] === false ? null : cursor(d["next_page_token"])) } }),
  endpoint({ id: "audience.instagram_followers", title: "An Instagram account's followers", docs: "https://api.tikhub.io/#/Instagram-V2-API/fetch_user_followers_api_v1_instagram_v2_fetch_user_followers_get",
    description: "Read one page of a public Instagram account's followers: handle and name (bios need audience.instagram_profile). Private accounts are kept but cannot be read. Page on with cursor.",
    input: XFollowers, subject: (i: typeof XFollowers.Type) => handle(i.handle),
    request: (i: typeof XFollowers.Type) => ({ method: "GET", url: `${T}/instagram/v2/fetch_user_followers`, query: { username: handle(i.handle), pagination_token: i.cursor } }),
    parse: (j: unknown, i: typeof XFollowers.Type) => page("instagram", handle(i.handle), j, cursor(obj(obj(j)["data"])["pagination_token"] ?? obj(j)["pagination_token"])) }),
  endpoint({ id: "audience.instagram_profile", title: "One Instagram profile with bio", docs: "https://api.tikhub.io/#/Instagram-V1-API/fetch_user_info_by_username_api_v1_instagram_v1_fetch_user_info_by_username_get",
    description: "Read one public Instagram profile: bio, website, follower count, business account and verification.",
    input: ByHandle, subject: (i: typeof ByHandle.Type) => handle(i.handle),
    request: (i: typeof ByHandle.Type) => ({ method: "GET", url: `${T}/instagram/v1/fetch_user_info_by_username`, query: { username: handle(i.handle) } }), parse: (j: unknown, i: typeof ByHandle.Type) => profile("instagram", j, handle(i.handle)) }),
]
export const readFollowerRows = (findings: unknown) => arr(obj(findings)["followers"])
