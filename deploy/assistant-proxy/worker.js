// Forma's assistant proxy: a Cloudflare Worker that stands between studio.artea.ro and Groq, so
// the Groq key never reaches a browser. It forwards one kind of request (a chat completion with
// tools), from Forma's own pages only, with the model and the sizes fixed here.
//
// Secret (Settings > Variables and Secrets):  GROQ_API_KEY
// Optional plain variables:
//   MODEL            the Groq model every request uses (default below)
//   ALLOWED_ORIGINS  comma-separated pages that may call it (default: https://studio.artea.ro)
//   PER_MINUTE       requests one address may make a minute (default 30)
//
// What it cannot do: stop someone determined from copying a request out of the browser and
// repeating it from a script. The limits below slow that down; a spending limit on the Groq
// account is what bounds it.

const GROQ = "https://api.groq.com/openai/v1/chat/completions";
const DEFAULT_MODEL = "openai/gpt-oss-120b";
const DEFAULT_ORIGINS = ["https://studio.artea.ro"];
const MAX_BODY = 400_000; // bytes of JSON in one request
const MAX_MESSAGES = 120;
const MAX_TOOLS = 16;
const MAX_ANSWER_TOKENS = 4096;

// Requests per address in the current minute. A Worker keeps this only while its instance
// lives, so it is a brake, not a meter.
const seen = new Map();

function allowedOrigins(env) {
  const list = (env.ALLOWED_ORIGINS || "").split(",").map((s) => s.trim()).filter(Boolean);
  return list.length ? list : DEFAULT_ORIGINS;
}

function cors(origin) {
  return {
    "Access-Control-Allow-Origin": origin,
    "Access-Control-Allow-Methods": "POST, GET, OPTIONS",
    "Access-Control-Allow-Headers": "content-type",
    "Access-Control-Max-Age": "86400",
    Vary: "Origin",
  };
}

function answer(status, body, origin) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", ...(origin ? cors(origin) : {}) },
  });
}

function overLimit(request, env) {
  const limit = Math.max(1, parseInt(env.PER_MINUTE || "30", 10) || 30);
  const who = request.headers.get("CF-Connecting-IP") || "unknown";
  const minute = Math.floor(Date.now() / 60000);
  const entry = seen.get(who);
  if (!entry || entry.minute !== minute) {
    if (seen.size > 5000) seen.clear();
    seen.set(who, { minute, count: 1 });
    return false;
  }
  entry.count += 1;
  return entry.count > limit;
}

export default {
  async fetch(request, env) {
    const origin = request.headers.get("Origin") || "";
    const known = allowedOrigins(env).includes(origin);
    const url = new URL(request.url);

    if (request.method === "OPTIONS") {
      return known ? new Response(null, { status: 204, headers: cors(origin) }) : new Response(null, { status: 403 });
    }
    // A plain look at the address says whether it is set up, and nothing else.
    if (request.method === "GET") {
      return answer(200, { ok: true, service: "forma-assistant", model: env.MODEL || DEFAULT_MODEL, key: Boolean(env.GROQ_API_KEY) }, known ? origin : null);
    }
    if (request.method !== "POST" || url.pathname !== "/chat") {
      return answer(404, { error: { message: "Not found" } }, known ? origin : null);
    }
    if (!known) {
      return answer(403, { error: { message: "This address answers Forma only." } }, null);
    }
    if (!env.GROQ_API_KEY) {
      return answer(503, { error: { message: "The assistant is not set up yet: its key is missing." } }, origin);
    }
    if (overLimit(request, env)) {
      return answer(429, { error: { message: "Too many requests. Try again in a minute." } }, origin);
    }

    const text = await request.text();
    if (text.length > MAX_BODY) {
      return answer(413, { error: { message: "The conversation is too long. Start a new chat." } }, origin);
    }
    let asked;
    try {
      asked = JSON.parse(text);
    } catch {
      return answer(400, { error: { message: "Not JSON." } }, origin);
    }
    const messages = Array.isArray(asked.messages) ? asked.messages : null;
    if (!messages || messages.length === 0 || messages.length > MAX_MESSAGES) {
      return answer(400, { error: { message: "`messages` must be a list of 1 to " + MAX_MESSAGES + "." } }, origin);
    }
    const tools = Array.isArray(asked.tools) ? asked.tools.slice(0, MAX_TOOLS) : [];

    // Only these fields go on: the model, the sizes and the key are this Worker's to choose.
    const body = {
      model: env.MODEL || DEFAULT_MODEL,
      messages,
      temperature: 0.2,
      max_completion_tokens: MAX_ANSWER_TOKENS,
      stream: false,
    };
    if (tools.length) {
      body.tools = tools;
      body.tool_choice = "auto";
    }

    let reply;
    try {
      reply = await fetch(GROQ, {
        method: "POST",
        headers: { "content-type": "application/json", authorization: "Bearer " + env.GROQ_API_KEY },
        body: JSON.stringify(body),
      });
    } catch (e) {
      return answer(502, { error: { message: "Groq could not be reached." } }, origin);
    }
    // Groq's answer as it is, errors too: Forma says them to the person.
    return new Response(reply.body, {
      status: reply.status,
      headers: { "content-type": reply.headers.get("content-type") || "application/json", ...cors(origin) },
    });
  },
};
