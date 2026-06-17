/**
 * Module `core-hr` — People hub + ESS self-service console.
 * The live backend anchor is still the core HR module; this view integrates the
 * wider People group by showing the current profile, backend-backed overview
 * metrics, and the exact frontend/native/hub file coverage for each submodule.
 */
import { useEffect, useState } from "react";
import {
  AuroraButton,
  Chip,
  GlassCard,
  KpiTile,
  ToastBox,
  type Toast,
} from "../../components/ui";
import { transport } from "../../lib/transport";
import type { PeopleOverviewDto } from "../../types";
import { ESS } from "../rbac/bits";

export function ProfileView() {
  const [overview, setOverview] = useState<PeopleOverviewDto | null>(null);
  const [phone, setPhone] = useState("");
  const [address, setAddress] = useState("");
  const [bank, setBank] = useState("");
  const [toast, setToast] = useState<Toast>(null);
  const [saving, setSaving] = useState(false);
  const [smtpRecipient, setSmtpRecipient] = useState("");
  const [sendingTest, setSendingTest] = useState(false);
  const [smtpToast, setSmtpToast] = useState<Toast>(null);

  const load = async () => {
    const data = await transport.getPeopleOverview();
    setOverview(data);
    setPhone(data.profile.phone ?? "");
    setAddress(data.profile.personal_address ?? "");
    setBank("");
  };

  useEffect(() => {
    load().catch((e: Error) => setToast({ kind: "err", text: e.message }));
  }, []);

  const save = async () => {
    if (!overview) return;
    const profile = overview.profile;
    setSaving(true);
    setToast(null);
    try {
      const update: Record<string, string> = {};
      if (phone !== (profile.phone ?? "")) update.phone = phone;
      if (address !== (profile.personal_address ?? "")) update.personal_address = address;
      if (bank.trim() !== "") update.bank_token = bank.trim();
      if (Object.keys(update).length === 0) {
        setToast({ kind: "ok", text: "Nothing to save." });
        return;
      }
      const fresh = await transport.updateProfile(update);
      setOverview((current) => (current ? { ...current, profile: fresh } : current));
      setPhone(fresh.phone ?? "");
      setAddress(fresh.personal_address ?? "");
      setBank("");
      setToast({ kind: "ok", text: "Saved — logged to the append-only ledger." });
    } catch (e) {
      // Zero-trust honesty: surface the core's verdict verbatim.
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setSaving(false);
    }
  };

  if (!overview) {
    return (
      <div className="glass rounded-2xl p-6 text-dim text-sm animate-pulse">
        Loading People through the firewall...
      </div>
    );
  }

  const profile = overview.profile;
  const field =
    "w-full rounded-xl border border-line bg-glass px-3.5 py-2.5 text-[14px] text-ink " +
    "placeholder:text-faint outline-none transition focus:border-cyan/60 " +
    "disabled:opacity-45 disabled:cursor-not-allowed";

  return (
    <div className="max-w-[1100px] space-y-5">
      <div className="grid grid-cols-2 xl:grid-cols-4 gap-4">
        <KpiTile
          label="ACTIVE PEOPLE"
          value={String(overview.active_people)}
          aux={<Chip tone="mint">{profile.department ?? "unassigned dept"}</Chip>}
        />
        <KpiTile
          label="DEPARTMENTS"
          value={String(overview.department_count)}
          aux={<Chip tone="dim">live from {transport.surface}</Chip>}
        />
        <KpiTile
          label="ACCESS SCOPE"
          value={String(overview.accessible_people)}
          tone={overview.manager_review ? "mint" : "cyan"}
          aux={
            <Chip tone={overview.manager_review ? "mint" : "dim"}>
              {overview.manager_review ? "manager review enabled" : "self-service only"}
            </Chip>
          }
        />
        <KpiTile
          label="WRITABLE FIELDS"
          value={String(overview.writable_fields)}
          aux={
            <>
              <Chip tone={overview.can_write_personal ? "mint" : "dim"}>personal</Chip>
              <Chip tone={overview.can_write_financial ? "mint" : "dim"}>financial</Chip>
            </>
          }
        />
      </div>

      <GlassCard className="p-5 flex items-center gap-4">
        <div className="w-12 h-12 rounded-full grid place-items-center font-semibold text-sm bg-glasshi">
          {profile.full_name.split(" ").map((w) => w[0]).slice(0, 2).join("")}
        </div>
        <div className="min-w-0">
          <div className="font-display text-[17px] font-semibold">{profile.full_name}</div>
          <div className="text-[12.5px] text-dim">
            <span className="font-mono">{profile.employee_code}</span>
            {" · "}{profile.designation ?? "—"}{" · "}{profile.department ?? "—"}
          </div>
          <div className="text-[11px] text-faint mt-1">
            Overview contract: {transport.surface === "desktop"
              ? "src-tauri/src/modules/core_hr.rs"
              : "server/src/profile.rs"}
          </div>
        </div>
        <div className="ml-auto flex gap-1.5 flex-wrap justify-end">
          {[
            { bit: ESS.READ_PROFILE, label: "READ" },
            { bit: ESS.WRITE_PERSONAL, label: "WRITE" },
            { bit: ESS.WRITE_FINANCIAL, label: "FIN" },
            { bit: ESS.MANAGER_REVIEW, label: "MGR" },
          ].map(({ bit, label }) => (
            <span
              key={label}
              className={`font-mono text-[10px] tracking-wider px-2 py-0.5 rounded-full ${
                (profile.clearance & bit) === bit
                  ? "bg-cyan/15 text-cyan"
                  : "bg-glasshi text-faint line-through"
              }`}
            >
              {label}
            </span>
          ))}
        </div>
      </GlassCard>


      <GlassCard className="p-5 space-y-4">
        <div className="font-display text-[15px] font-semibold">Self-service fields</div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <label className="space-y-1.5">
            <span className="text-[11px] font-mono tracking-wider text-faint">EMAIL · read-only</span>
            <input className={field} value={profile.email} disabled />
          </label>
          <label className="space-y-1.5">
            <span className="text-[11px] font-mono tracking-wider text-faint">
              PHONE {overview.can_write_personal ? "" : "· locked"}
            </span>
            <input
              className={field}
              value={phone}
              onChange={(e) => setPhone(e.currentTarget.value)}
              placeholder="+91 ..."
              disabled={!overview.can_write_personal}
              data-pii
            />
          </label>
        </div>

        <label className="block space-y-1.5">
          <span className="text-[11px] font-mono tracking-wider text-faint">
            PERSONAL ADDRESS · encrypted at rest {overview.can_write_personal ? "" : "· locked"}
          </span>
          <textarea
            className={`${field} min-h-[72px] resize-none`}
            value={address}
            onChange={(e) => setAddress(e.currentTarget.value)}
            placeholder="Street, city, PIN"
            disabled={!overview.can_write_personal}
            data-pii
          />
        </label>

        <label className="block space-y-1.5">
          <span className="text-[11px] font-mono tracking-wider text-faint">
            BANKING TOKEN · current{" "}
            <span data-pii className="text-dim">{profile.bank_token_masked ?? "not set"}</span>
            {!overview.can_write_financial && (
              <span className="text-rose"> · locked by WRITE_FINANCIAL</span>
            )}
          </span>
          <input
            className={field}
            value={bank}
            onChange={(e) => setBank(e.currentTarget.value)}
            placeholder={overview.can_write_financial ? "Enter new token to replace" : "Locked by clearance"}
            disabled={!overview.can_write_financial}
            data-pii
          />
        </label>

        <div className="flex flex-wrap items-center gap-3 pt-1">
          <AuroraButton onClick={save} disabled={saving} className="h-10 px-5 text-[13.5px]">
            {saving ? "Crossing the bridge..." : "Save changes"}
          </AuroraButton>
          <span className="text-[11px] text-faint">
            Every mutation: G2 to G3 to G5 to encrypted store to G7 ledger
          </span>
        </div>

        <ToastBox toast={toast} />
      </GlassCard>

      {/* SMTP Test Panel — HR / Manager only */}
      {overview.manager_review && (
        <GlassCard className="p-5 space-y-4 border-violet/20">
          <div>
            <div className="text-[10px] font-mono tracking-widest text-faint">SMTP · MAIL SERVICE TEST</div>
            <div className="font-display text-[15px] font-semibold mt-0.5">Send Test Credential Email</div>
            <p className="text-[12.5px] text-dim mt-1">
              Fires a live SMTP email via the sync hub. Requires the hub to be running with{" "}
              <span className="font-mono text-cyan">SMTP_USERNAME</span> +{" "}
              <span className="font-mono text-cyan">SMTP_PASSWORD</span> set.
            </p>
          </div>

          <div className="flex gap-3 items-end">
            <label className="flex-1 space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">RECIPIENT EMAIL</span>
              <input
                value={smtpRecipient}
                onChange={(e) => setSmtpRecipient(e.target.value)}
                type="email"
                placeholder="e.g. akkarapallichenchukrishna@gmail.com"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2.5 text-[13.5px] text-ink outline-none focus:border-violet/50"
              />
            </label>
            <AuroraButton
              disabled={sendingTest || !smtpRecipient}
              onClick={async () => {
                setSendingTest(true);
                setSmtpToast(null);
                try {
                  const msg = await transport.sendTestEmail(smtpRecipient);
                  setSmtpToast({ kind: "ok", text: msg });
                } catch (e) {
                  setSmtpToast({ kind: "err", text: (e as Error).message });
                } finally {
                  setSendingTest(false);
                }
              }}
              className="h-[46px] px-5 text-[13px] whitespace-nowrap"
            >
              {sendingTest ? "Sending..." : "Send Test"}
            </AuroraButton>
          </div>
          <ToastBox toast={smtpToast} />

          {/* Credential quick-reference for reset DBs */}
          <div className="border-t border-line pt-4 space-y-2">
            <div className="text-[10px] font-mono tracking-widest text-faint">SEEDED LOGIN CREDENTIALS</div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <div className="bg-glasshi rounded-xl p-3 border border-line space-y-1">
                <div className="text-[10px] text-faint tracking-wider">HR ADMINISTRATOR</div>
                <div className="font-mono text-[13px] font-semibold text-cyan">EMP-9000</div>
                <div className="text-[11px] text-dim">akkarapallichenchukrishna@gmail.com</div>
                <div className="text-[10px] text-faint">clearance: 0b1111 · full HR access</div>
              </div>
              <div className="bg-glasshi rounded-xl p-3 border border-line space-y-1">
                <div className="text-[10px] text-faint tracking-wider">ENGINEERING MANAGER</div>
                <div className="font-mono text-[13px] font-semibold text-violet">EMP-0001</div>
                <div className="text-[11px] text-dim">krishnanord@gmail.com</div>
                <div className="text-[10px] text-faint">clearance: 0b0111 · manager review</div>
              </div>
            </div>
          </div>
        </GlassCard>
      )}
    </div>
  );
}
