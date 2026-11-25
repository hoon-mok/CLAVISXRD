// SPDX-License-Identifier: Apache-2.0
// The window of a sign-in. Its last page (public/oauth/callback.html) is ours and passes the answer on.
import type { SignInWindow } from "./agent/oauth";

const CHANNEL = "clavisxrd.oauth";

/** Null when the browser blocks the window. */
export function openSignIn(): SignInWindow | null {
  const w = window.open("", "_blank", "width=560,height=760");
  if (!w) return null;
  return {
    redirect: new URL("oauth/callback.html", location.href.split(/[?#]/)[0]).href,
    go: (url) => {
      w.opener = null;
      w.location.replace(url);
    },
    answer: (state, signal) =>
      new Promise((ok, no) => {
        const c = new BroadcastChannel(CHANNEL);
        const end = () => c.close();
        c.onmessage = (e: MessageEvent<unknown>) => {
          const p = new URLSearchParams(typeof e.data === "string" ? e.data : "");
          if (p.get("state") !== state) return;
          end();
          ok(p);
        };
        signal.addEventListener("abort", () => {
          end();
          no(signal.reason);
        }, { once: true });
      }),
  };
}
