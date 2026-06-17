/**
 * useAuthoritativeTimer — reads the shared authoritative clock and computes
 * elapsed shift duration as PURE INTEGER MATH on server timestamps.
 *
 * Time integrity rule (zero-trust): elapsed is `serverNow - checkIn`, both fed by
 * the Rust clock engine. This hook never calls `new Date()` or `performance.now()`,
 * so manipulating the client OS clock cannot drift the timer.
 */
import { useContext } from "react";
import { ClockContext } from "./AuthoritativeClockProvider";

export type AuthoritativeTimer = {
  /** Latest authoritative epoch-ms; null until the first tick arrives. */
  serverNowMs: number | null;
  /** Elapsed ms since `checkInUnixMs`, clamped ≥ 0. Returns 0 before the first tick. */
  elapsedMs: (checkInUnixMs: number) => number;
  /** Elapsed time formatted "HH:MM:SS". */
  formatElapsed: (checkInUnixMs: number) => string;
};

export function useAuthoritativeTimer(): AuthoritativeTimer {
  const { serverNowMs } = useContext(ClockContext);

  const elapsedMs = (checkInUnixMs: number): number =>
    serverNowMs == null ? 0 : Math.max(0, serverNowMs - checkInUnixMs);

  const formatElapsed = (checkInUnixMs: number): string => {
    const total = Math.floor(elapsedMs(checkInUnixMs) / 1000);
    const hh = String(Math.floor(total / 3600)).padStart(2, "0");
    const mm = String(Math.floor((total % 3600) / 60)).padStart(2, "0");
    const ss = String(total % 60).padStart(2, "0");
    return `${hh}:${mm}:${ss}`;
  };

  return { serverNowMs, elapsedMs, formatElapsed };
}
