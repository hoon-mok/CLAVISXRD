// SPDX-License-Identifier: Apache-2.0
// Sign-in in the browser with providers that let any app use it: authorization code with PKCE, no client secret.

export type SignInId = "openrouter" | "huggingface";
export const SIGN_IN: SignInId[] = ["openrouter", "huggingface"];

/** The sign-in window and the parameters it comes back with. */
export interface SignInWindow {
  go(url: string): void;
  /** Where the provider sends the user back to. */
  redirect: string;
  /** Parameters of the answer with this state. */
  answer(state: string, signal: AbortSignal): Promise<URLSearchParams>;
}

/** The app describes itself to Hugging Face with this document; it holds the allowed redirects. */
export const HF_CLIENT = "https://clavisxrd.vercel.app/.well-known/oauth-cimd";

const base64url = (b: Uint8Array) => btoa(String.fromCharCode(...b)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
const random = () => base64url(crypto.getRandomValues(new Uint8Array(32)));
const sha256 = async (s: string) => base64url(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s))));

async function exchange(url: string, body: BodyInit, type: string, signal: AbortSignal): Promise<Record<string, unknown>> {
  const res = await fetch(url, { method: "POST", headers: { "content-type": type }, body, signal, credentials: "omit", referrerPolicy: "no-referrer" });
  const r = (await res.json().catch(() => null)) as Record<string, unknown> | null;
  if (!res.ok || !r) throw new Error(`the sign-in was refused (${res.status})`);
  return r;
}

/** Opens the provider's page and returns the key or token it grants. */
export async function signIn(id: SignInId, win: SignInWindow, signal: AbortSignal): Promise<string> {
  const verifier = random();
  const state = random();
  const pkce = { code_challenge: await sha256(verifier), code_challenge_method: "S256", state };
  const url = new URL(id === "openrouter" ? "https://openrouter.ai/auth" : "https://huggingface.co/oauth/authorize");
  // The OpenRouter key is meant for this visit, so it ends by itself after a day.
  const query = id === "openrouter" ? { callback_url: win.redirect, key_label: "CLAVISXRD", expiration: "1-day", ...pkce } : { client_id: HF_CLIENT, redirect_uri: win.redirect, response_type: "code", scope: "openid inference-api", ...pkce };
  for (const [k, v] of Object.entries(query)) url.searchParams.set(k, v);
  const back = win.answer(state, signal);
  win.go(url.href);
  const p = await back;
  const code = p.get("code");
  if (!code) throw new Error(`the sign-in ended without a code${p.get("error") ? `: ${p.get("error")!.slice(0, 100)}` : ""}`);
  const r =
    id === "openrouter"
      ? await exchange("https://openrouter.ai/api/v1/auth/keys", JSON.stringify({ code, code_verifier: verifier, code_challenge_method: "S256" }), "application/json", signal)
      : await exchange("https://huggingface.co/oauth/token", new URLSearchParams({ grant_type: "authorization_code", client_id: HF_CLIENT, code, code_verifier: verifier, redirect_uri: win.redirect }).toString(), "application/x-www-form-urlencoded", signal);
  const key = id === "openrouter" ? r.key : r.access_token;
  if (typeof key !== "string" || !key) throw new Error("the provider gave no key");
  return key;
}
