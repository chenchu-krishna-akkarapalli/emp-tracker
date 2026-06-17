/**
 * Module `rbac` — frontend half (PLAYBOOK_RBAC_SECURITY Task 4).
 * Frontend visibility is UX sugar only: the Rust core re-validates every call.
 */
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { transport } from "../../lib/transport";
import type { SessionDto } from "../../types";
import { hasBits } from "./bits";

type AuthContextValue = {
  session: SessionDto | null;
  loading: boolean;
  login: (
    code: string,
    password: string,
    os?: string,
    cpu?: string,
    ram?: string,
    ipAddress?: string,
    latitude?: number | null,
    longitude?: number | null
  ) => Promise<void>;
  logout: () => Promise<void>;
  can: (bits: number) => boolean;
  /** Checks the attendance clearance mask (separate from the ESS `clearance` mask). */
  canAttendance: (bits: number) => boolean;
};

const AuthContext = createContext<AuthContextValue | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<SessionDto | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    transport
      .currentSession()
      .then(setSession)
      .catch(() => setSession(null))
      .finally(() => setLoading(false));
  }, []);

  const login = async (
    code: string,
    password: string,
    os?: string,
    cpu?: string,
    ram?: string,
    ipAddress?: string,
    latitude?: number | null,
    longitude?: number | null
  ) => {
    setSession(await transport.login(code, password, os, cpu, ram, ipAddress, latitude, longitude));
  };

  const logout = async () => {
    await transport.logout();
    setSession(null);
  };

  const can = (bits: number) => (session ? hasBits(session.clearance, bits) : false);
  const canAttendance = (bits: number) =>
    session ? hasBits(session.attendance_clearance, bits) : false;

  return (
    <AuthContext.Provider value={{ session, loading, login, logout, can, canAttendance }}>
      {children}
    </AuthContext.Provider>
  );
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error("useAuth must be used inside <AuthProvider>");
  return ctx;
}

/**
 * Zero-trust honesty (UX_RESEARCH §6): a control the user can't execute renders
 * locked with the missing clearance named — hidden ≠ protected.
 */
export function HRModuleGuard({
  bits,
  requirementLabel,
  space = "ess",
  children,
}: {
  bits: number;
  requirementLabel: string;
  /** Which clearance mask to check. Defaults to the ESS `clearance` mask. */
  space?: "ess" | "attendance";
  children: ReactNode;
}) {
  const { can, canAttendance } = useAuth();
  const allowed = space === "attendance" ? canAttendance(bits) : can(bits);
  if (allowed) return <>{children}</>;
  return (
    <div className="relative opacity-45 pointer-events-none select-none" aria-disabled="true">
      {children}
      <span className="absolute -top-2 right-0 font-mono text-[10px] tracking-wider text-rose">
        🔒 requires {requirementLabel}
      </span>
    </div>
  );
}
