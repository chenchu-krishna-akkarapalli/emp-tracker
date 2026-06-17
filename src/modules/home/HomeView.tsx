/**
 * Home — the zero-click dashboard (UX_RESEARCH §1: answers before questions).
 * Composes the shared component library; live numbers come from the registry
 * and the attendance transport — sample series are labeled as such until the
 * `analytics` module ships.
 */
import { useEffect, useState } from "react";
import { PulseBars, RadialGauge, Sparkline } from "../../components/charts";
import { Chip, GlassCard, KpiTile } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { AttendanceStateDto } from "../../types";
import { statusCounts } from "../registry";

export function HomeView() {
  const [att, setAtt] = useState<AttendanceStateDto | null>(null);
  const counts = statusCounts();

  useEffect(() => {
    transport.attendanceState().then(setAtt).catch(() => setAtt(null));
  }, []);

  const punches = (att?.queued ?? 0) + (att?.synced_total ?? 0);
  const syncPct = punches > 0 ? Math.round(((att?.synced_total ?? 0) / punches) * 100) : 100;

  return (
    <div className="max-w-[1100px] space-y-5">
      {/* KPI strip — live data */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-4">
        <KpiTile
          label="MODULES LIVE"
          value={`${counts.live + counts.wip}/${counts.total}`}
          aux={
            <>
              <Chip tone="mint">{counts.live} live</Chip>
              <Chip tone="amber">{counts.wip} wip</Chip>
              <Chip tone="dim">{counts.spec} spec</Chip>
            </>
          }
        />
        <KpiTile
          label="MY PUNCHES"
          value={String(punches)}
          tone="mint"
          aux={
            <>
              <Chip tone="amber">{att?.queued ?? "—"} queued</Chip>
              <Chip tone="mint">{att?.synced_total ?? "—"} on hub</Chip>
            </>
          }
        />
        <KpiTile
          label="SURFACE"
          value={transport.surface.toUpperCase()}
          aux={
            <Chip tone="cyan">
              {transport.surface === "desktop" ? "native core · offline-first" : "hub session · direct"}
            </Chip>
          }
        />
        <KpiTile
          label="LEDGER"
          value="∞"
          aux={
            <>
              <Chip tone="mint">append-only</Chip>
              <Sparkline points={[2, 3, 3, 5, 4, 6, 7, 9]} label="ledger growth trend, sample" />
            </>
          }
        />
      </div>

      {/* charts row */}
      <div className="grid lg:grid-cols-[300px_1fr] gap-4">
        <GlassCard className="p-5 flex flex-col items-center">
          <div className="self-start">
            <div className="font-display text-[15px] font-semibold">Punch sync</div>
            <div className="text-[11.5px] text-faint">local queue → Docker hub</div>
          </div>
          <RadialGauge
            percent={syncPct}
            value={`${syncPct}%`}
            sub={`${att?.synced_total ?? 0} of ${punches} synced`}
            label={`Punch sync coverage ${syncPct} percent`}
          />
        </GlassCard>

        <GlassCard className="p-5">
          <div className="flex items-baseline justify-between mb-2">
            <div>
              <div className="font-display text-[15px] font-semibold">Weekly hours</div>
              <div className="text-[11.5px] text-faint">vs previous week (ghost)</div>
            </div>
            <Chip tone="dim">sample — analytics module is spec</Chip>
          </div>
          <PulseBars
            series={[7.8, 8.4, 7.2, 9.1, 8.0, 2.4, 0.8]}
            ghost={[7.2, 8.0, 6.6, 8.6, 7.4, 3.8, 1.6]}
            labels={["M", "T", "W", "T", "F", "S", "S"]}
            label="Weekly logged hours, sample data, Thursday peak 9.1"
          />
        </GlassCard>
      </div>
    </div>
  );
}
