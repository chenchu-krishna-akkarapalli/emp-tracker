/**
 * AuthoritativeClockProvider — owns the SINGLE authoritative-clock subscription
 * for the whole app. Every shift timer reads `serverNowMs` from this context, so
 * N timers (e.g. the HR Live Monitor rows) share ONE connection — never one
 * EventSource/listener per timer.
 *
 * The clock value originates in the Rust core (desktop/mobile: Tauri `clock-tick`
 * event; web: hub SSE `clock_tick`), so elapsed shift time is computed from the
 * server clock and resists client wall-clock manipulation
 * (PLAYBOOK_TIME_ATTENDANCE Task 2 / zero-trust time integrity).
 */
import { createContext, useEffect, useState, type ReactNode } from "react";
import { transport } from "../lib/transport";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";

export type ClockContextValue = {
  /** Latest authoritative epoch-ms from the Rust clock engine; null until first tick. */
  serverNowMs: number | null;
};

export const ClockContext = createContext<ClockContextValue>({ serverNowMs: null });

export function AuthoritativeClockProvider({ children }: { children: ReactNode }) {
  const [serverNowMs, setServerNowMs] = useState<number | null>(null);

  useEffect(() => {
    if (isTauri) {
      // Desktop / mobile: one Tauri event listener for the whole app.
      let unlisten: (() => void) | undefined;
      import("@tauri-apps/api/event").then(({ listen }) => {
        listen<{ server_unix_ms: number }>("clock-tick", (ev) => {
          setServerNowMs(ev.payload.server_unix_ms);
        }).then((fn) => {
          unlisten = fn;
        });
      });
      return () => unlisten?.();
    }

    // Web / mobile-web: one EventSource listening only for the named `clock_tick`.
    const token = sessionStorage.getItem("et.token");
    if (!token) return;
    const ws = encodeURIComponent(transport.workstationId());
    const es = new EventSource(
      `${API_BASE}/v1/notifications/stream?token=${encodeURIComponent(token)}&ws=${ws}`
    );
    es.addEventListener("clock_tick", (ev) => {
      try {
        const data = JSON.parse((ev as MessageEvent).data as string) as {
          payload?: { server_unix_ms?: number };
        };
        if (typeof data.payload?.server_unix_ms === "number") {
          setServerNowMs(data.payload.server_unix_ms);
        }
      } catch {
        /* ignore malformed ticks */
      }
    });
    es.onerror = () => es.close();
    return () => es.close();
  }, []);

  return <ClockContext.Provider value={{ serverNowMs }}>{children}</ClockContext.Provider>;
}
