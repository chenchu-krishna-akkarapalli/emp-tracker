/**
 * Aurora Core — shared UI components (DESIGN_SYSTEM.md §5).
 * Every surface (desktop · web · mobile) composes from this file; no view
 * should re-implement switches, cards, chips, toasts, or buttons.
 */
import type { ReactNode } from "react";

export function Switch({
  label,
  checked,
  onToggle,
}: {
  label: string;
  checked: boolean;
  onToggle: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      className="switch"
      role="switch"
      aria-checked={checked}
      onClick={() => onToggle(!checked)}
    >
      <span className="label">{label}</span>
      <span className="track">
        <span className="knob" />
      </span>
    </button>
  );
}

export function GlassCard({
  className = "",
  children,
}: {
  className?: string;
  children: ReactNode;
}) {
  return <div className={`glass rounded-2xl ${className}`}>{children}</div>;
}

const CHIP_TONES = {
  cyan: "bg-cyan/15 text-cyan",
  mint: "bg-mint/15 text-mint",
  amber: "bg-amber/15 text-amber",
  rose: "bg-rose/15 text-rose",
  violet: "bg-violet/15 text-violet",
  dim: "bg-glasshi text-faint",
} as const;

export type ChipTone = keyof typeof CHIP_TONES;

export function Chip({ tone = "dim", children }: { tone?: ChipTone; children: ReactNode }) {
  return (
    <span
      className={`font-mono text-[10px] tracking-wider px-2 py-0.5 rounded-full ${CHIP_TONES[tone]}`}
    >
      {children}
    </span>
  );
}

export type Toast = { kind: "ok" | "err"; text: string } | null;

/** Core verdicts shown verbatim — zero-trust honesty (UX_RESEARCH §6). */
export function ToastBox({ toast }: { toast: Toast }) {
  if (!toast) return null;
  return (
    <div
      role="status"
      className={`rounded-xl px-4 py-3 text-[13px] border ${
        toast.kind === "ok"
          ? "border-mint/35 bg-mint/10 text-mint"
          : "border-rose/35 bg-rose/10 text-rose"
      }`}
    >
      {toast.text}
    </div>
  );
}

export function AuroraButton({
  children,
  onClick,
  disabled,
  type = "button",
  className = "",
}: {
  children: ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  type?: "button" | "submit";
  className?: string;
}) {
  return (
    <button
      type={type}
      onClick={onClick}
      disabled={disabled}
      className={`rounded-xl font-display font-semibold text-void bg-gradient-to-br from-cyan
                  to-violet glow-active transition hover:brightness-110 disabled:opacity-50 ${className}`}
    >
      {children}
    </button>
  );
}

export function GhostButton({
  children,
  onClick,
  disabled,
  className = "",
}: {
  children: ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={`rounded-xl text-[13px] font-semibold border border-line text-cyan
                  hover:bg-glasshi transition disabled:opacity-40 ${className}`}
    >
      {children}
    </button>
  );
}

/** KPI tile per DESIGN_SYSTEM §5.4: label → mono value → delta/aux slot. */
export function KpiTile({
  label,
  value,
  tone = "cyan",
  aux,
  pii,
}: {
  label: string;
  value: string;
  tone?: ChipTone;
  aux?: ReactNode;
  pii?: boolean;
}) {
  const valueColor =
    tone === "mint" ? "text-mint" : tone === "amber" ? "text-amber" : tone === "rose" ? "text-rose" : "text-ink";
  return (
    <GlassCard className="p-4">
      <div className="text-[11px] font-mono tracking-wider text-faint">{label}</div>
      <div className={`font-mono tabular-nums text-[26px] mt-1 ${valueColor}`} data-pii={pii ? "" : undefined}>{value}</div>
      {aux && <div className="mt-1.5 flex items-center justify-between gap-2">{aux}</div>}
    </GlassCard>
  );
}
