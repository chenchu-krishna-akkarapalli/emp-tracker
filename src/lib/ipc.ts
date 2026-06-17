import { invoke } from "@tauri-apps/api/core";

/**
 * Typed IPC bridge. Every call crosses the AEGIS firewall in the Rust core —
 * errors returned here are gate verdicts and are shown to the user verbatim
 * (zero-trust honesty: the core's "no" is the real "no").
 */
export async function ipc<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : "IPC transport failure");
  }
}
