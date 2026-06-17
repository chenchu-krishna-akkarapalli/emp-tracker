/**
 * Aurora Core — futuristic chart components (DESIGN_SYSTEM.md §6 recipes).
 * Pure SVG, no library; every chart carries role="img" + aria-label.
 */

const AURORA_GRADIENT = (
  <linearGradient id="aurora-grad" x1="0" y1="0" x2="1" y2="0">
    <stop offset="0" stopColor="#22D3EE" />
    <stop offset="1" stopColor="#8B5CF6" />
  </linearGradient>
);

/** Spark line for KPI tiles — 1.5px stroke, pulsing end dot. */
export function Sparkline({
  points,
  width = 84,
  height = 30,
  color = "#22D3EE",
  label,
}: {
  points: number[];
  width?: number;
  height?: number;
  color?: string;
  label: string;
}) {
  if (points.length < 2) return null;
  const max = Math.max(...points);
  const min = Math.min(...points);
  const span = max - min || 1;
  const step = (width - 4) / (points.length - 1);
  const coords = points.map((p, i) => ({
    x: 2 + i * step,
    y: height - 4 - ((p - min) / span) * (height - 8),
  }));
  const path = coords.map((c, i) => `${i === 0 ? "M" : "L"}${c.x.toFixed(1)} ${c.y.toFixed(1)}`).join(" ");
  const end = coords[coords.length - 1];
  return (
    <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label={label}>
      <path d={path} fill="none" stroke={color} strokeWidth="1.6" style={{ filter: `drop-shadow(0 0 5px ${color}66)` }} />
      <circle cx={end.x} cy={end.y} r="2.4" fill={color} className="pulse-dot" />
    </svg>
  );
}

/** Radial gauge — aurora arc with round caps, mono value in the center. */
export function RadialGauge({
  percent,
  value,
  sub,
  size = 170,
  label,
}: {
  percent: number;
  value: string;
  sub: string;
  size?: number;
  label: string;
}) {
  const clamped = Math.max(0, Math.min(100, percent));
  const r = size * 0.37;
  const circumference = 2 * Math.PI * r;
  const arc = (clamped / 100) * circumference;
  const c = size / 2;
  return (
    <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} role="img" aria-label={label}>
      <defs>{AURORA_GRADIENT}</defs>
      <circle cx={c} cy={c} r={r} fill="none" stroke="var(--glasshi)" strokeWidth={size * 0.065} />
      <circle
        cx={c}
        cy={c}
        r={r}
        fill="none"
        stroke="url(#aurora-grad)"
        strokeWidth={size * 0.065}
        strokeLinecap="round"
        strokeDasharray={`${arc} ${circumference}`}
        transform={`rotate(-90 ${c} ${c})`}
        style={{ filter: "drop-shadow(0 0 6px rgba(34,211,238,.45))" }}
      />
      <text x={c} y={c - 2} textAnchor="middle" fontFamily="JetBrains Mono, monospace" fontSize={size * 0.16} fill="var(--ink)">
        {value}
      </text>
      <text x={c} y={c + size * 0.11} textAnchor="middle" fontFamily="JetBrains Mono, monospace" fontSize={size * 0.058} fill="var(--faint)">
        {sub}
      </text>
    </svg>
  );
}

/** Pulse bars — rounded bars with ghost (previous period) behind. */
export function PulseBars({
  series,
  ghost,
  labels,
  width = 270,
  height = 140,
  label,
}: {
  series: number[];
  ghost?: number[];
  labels?: string[];
  width?: number;
  height?: number;
  label: string;
}) {
  const max = Math.max(...series, ...(ghost ?? []), 1);
  const n = series.length;
  const slot = width / n;
  const barW = Math.min(20, slot * 0.5);
  const plotH = height - 18;
  const bar = (v: number) => (v / max) * (plotH - 8);
  return (
    <svg width="100%" viewBox={`0 0 ${width} ${height}`} role="img" aria-label={label}>
      <defs>{AURORA_GRADIENT}</defs>
      {ghost?.map((v, i) => (
        <rect
          key={`g${i}`}
          x={i * slot + (slot - barW) / 2 - 3}
          y={plotH - bar(v)}
          width={barW}
          height={bar(v)}
          rx="5"
          fill="var(--glasshi)"
        />
      ))}
      {series.map((v, i) => {
        const peak = v === Math.max(...series);
        return (
          <rect
            key={`s${i}`}
            x={i * slot + (slot - barW) / 2}
            y={plotH - bar(v)}
            width={barW}
            height={bar(v)}
            rx="5"
            fill="url(#aurora-grad)"
            style={peak ? { filter: "drop-shadow(0 0 6px rgba(34,211,238,.45))" } : undefined}
          />
        );
      })}
      {labels?.map((l, i) => (
        <text
          key={`l${i}`}
          x={i * slot + slot / 2}
          y={height - 4}
          textAnchor="middle"
          fontFamily="JetBrains Mono, monospace"
          fontSize="9.5"
          fill="var(--faint)"
        >
          {l}
        </text>
      ))}
    </svg>
  );
}
