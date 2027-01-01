import {
  getNonEmptyArray,
  jsonError,
  proxyToncenterJson,
  type PagesContext,
  validateToncenterRequest,
} from "../../../../../worker/toncenterProxy"

const HASH_PATTERN = /^[0-9a-f]{64}$/i
const COMPLETE_TRACE_CACHE_CONTROL = "public, max-age=300, s-maxage=604800"

export async function onRequest(context: PagesContext): Promise<Response> {
  const network = validateToncenterRequest(context)
  if (network instanceof Response) {
    return network
  }

  const requestUrl = new URL(context.request.url)
  const validationError = validateSearchParams(requestUrl.searchParams)
  if (validationError) {
    return jsonError(400, validationError)
  }

  const hashParam = requestUrl.searchParams.has("tx_hash") ? "tx_hash" : "msg_hash"
  const hash = requestUrl.searchParams.get(hashParam)?.toLowerCase()
  if (!hash || !HASH_PATTERN.test(hash)) {
    const kind = hashParam === "tx_hash" ? "transaction" : "message"
    return jsonError(400, `${hashParam} must be a 64-character hexadecimal ${kind} hash`)
  }

  const includeActions = requestUrl.searchParams.get("include_actions") === "true"
  const searchParams = new URLSearchParams({[hashParam]: hash})
  if (includeActions) {
    searchParams.set("include_actions", "true")
  }
  return await proxyToncenterJson(context, {
    network,
    version: "v3",
    endpoint: "traces",
    searchParams,
    cacheControlFor: payload =>
      isCompleteTraceResponse(payload) ? COMPLETE_TRACE_CACHE_CONTROL : undefined,
  })
}

function validateSearchParams(searchParams: URLSearchParams): string | undefined {
  for (const key of searchParams.keys()) {
    if (key !== "tx_hash" && key !== "msg_hash" && key !== "include_actions") {
      return `Unsupported query parameter: ${key}`
    }
  }
  if (searchParams.getAll("tx_hash").length + searchParams.getAll("msg_hash").length !== 1) {
    return "Exactly one tx_hash or msg_hash query parameter is required"
  }
  const includeActions = searchParams.getAll("include_actions")
  if (includeActions.length > 1 || (includeActions.length === 1 && includeActions[0] !== "true")) {
    return "include_actions must be true when provided"
  }
  return undefined
}

function isCompleteTraceResponse(value: unknown): boolean {
  const traces = getNonEmptyArray(value, "traces")
  if (!traces) {
    return false
  }
  return traces.every(trace => {
    if (!isRecord(trace)) {
      return false
    }
    const candidate = trace as {
      is_incomplete?: unknown
      trace_info?: {pending_messages?: unknown}
    }
    return candidate.is_incomplete === false && candidate.trace_info?.pending_messages === 0
  })
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null
}
