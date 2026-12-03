import { useEffect, useId, useRef, useState } from "react";
import type { HistorySample } from "../bindings/HistorySample";
import { num, time } from "../format";
import { tr } from "../i18n";

export type Series = {
  label: string;
  /** CSS color, use the --series-N variables in fixed order */
  color: string;
  get: (s: HistorySample) => number | null;
};

/** Limit drawn as a thin dashed reference line (it may change over time) */
export type Reference = {
  label: string;
  get: (s: HistorySample) => number | null;
};

const PAD = { top: 8, right: 12, bottom: 20, left: 40 };
/** Samples further apart than this (1 Hz sampling) are not connected, e.g. across standby */
const GAP_MS = 5_000;

function useWidth() {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(600);
  useEffect(() => {
    if (!ref.current) return;
    const ro = new ResizeObserver(([e]) => setWidth(Math.max(200, e.contentRect.width)));
    ro.observe(ref.current);
    return () => ro.disconnect();
  }, []);
  return [ref, width] as const;
}

/** Smallest step of 1, 2, 2.5 or 5 × 10^n that is at least `v` */
function niceStep(v: number): number {
  if (!(v > 0)) return 1;
  const p = 10 ** Math.floor(Math.log10(v));
  const n = v / p;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * p;
}

/** Reference lines widen the axis only up to this factor of the data range, so a far away
 *  limit (e.g. 50 W fast limit at 5 W draw) does not squash the curves */
const REF_REACH = 1.5;

/**
 * Y-axis range with four to six steps of a round size, fitted to the data (#7). With `zero`
 * the axis starts at 0 (power), otherwise just below the lowest value (temperature, clock).
 */
export function scaleY(
  data: number[],
  refs: number[],
  { zero, min, max }: { zero: boolean; min?: number; max?: number },
): { lo: number; hi: number; step: number } {
  let lo = data.length ? Math.min(...data) : 0;
  let hi = data.length ? Math.max(...data) : 1;
  const nonNegative = lo >= 0;
  const reach = Math.max(hi - lo, Math.abs(hi) * 0.5) * REF_REACH;
  for (const r of refs) if (r <= hi + reach && r >= lo - reach) [lo, hi] = [Math.min(lo, r), Math.max(hi, r)];
  if (zero) lo = Math.min(0, lo);
  // Keep sensor noise small: span at least a quarter of the value
  const minSpan = Math.max(1, Math.abs(hi) * 0.25);
  if (hi - lo < minSpan) {
    const mid = (hi + lo) / 2;
    [lo, hi] = [mid - minSpan / 2, mid + minSpan / 2];
  }
  if (nonNegative) lo = Math.max(0, lo);
  if (min !== undefined) lo = Math.max(min, lo);
  if (max !== undefined) hi = max;
  // A little headroom above the highest value, unless the upper end is fixed
  const top = max !== undefined ? hi : hi + (hi - lo) * 0.05;
  const step = niceStep((top - lo) / 5);
  return {
    lo: Math.floor(lo / step) * step,
    hi: max !== undefined ? max : Math.ceil(top / step) * step,
    step,
  };
}

/** Path with gaps where values are missing */
function path(points: ([number, number] | null)[]): string {
  let d = "";
  let pen = false;
  for (const p of points) {
    if (!p) {
      pen = false;
      continue;
    }
    d += `${pen ? "L" : "M"}${p[0].toFixed(1)},${p[1].toFixed(1)}`;
    pen = true;
  }
  return d;
}

/** Axis label for the left end, e.g. "−10 min" or "−30 s" */
function spanLabel(ms: number): string {
  return ms >= 60_000 ? `−${Math.round(ms / 60_000)} min` : `−${Math.round(ms / 1000)} s`;
}

/**
 * Time series chart over a fixed time window ending now: one y-axis, 2px lines, recessive
 * grid, legend with current values, crosshair + tooltip on hover. Gaps in the data (standby,
 * app paused) stay empty instead of being bridged.
 */
export default function LineChart({
  title,
  unit,
  digits = 1,
  samples,
  series,
  refs = [],
  height = 170,
  yMax,
  zero = true,
  windowMs = 10 * 60_000,
}: {
  title: string;
  unit: string;
  digits?: number;
  samples: HistorySample[];
  series: Series[];
  refs?: Reference[];
  height?: number;
  /** Fixed upper bound (e.g. 100 % usage); otherwise derived from the data */
  yMax?: number;
  /** Start the y-axis at 0; `false` fits it to the values (temperature, clock) */
  zero?: boolean;
  /** Shown time span up to now */
  windowMs?: number;
}) {
  const [box, width] = useWidth();
  const [hover, setHover] = useState<number | null>(null);
  const clipId = `clip${useId().replace(/[^a-zA-Z0-9_-]/g, "")}`;
  const plotW = width - PAD.left - PAD.right;
  const plotH = height - PAD.top - PAD.bottom;

  const span = windowMs;
  const newest = samples.length ? samples[samples.length - 1].t : 0;
  const t1 = Math.max(Date.now(), newest);
  const visible = samples.filter((s) => s.t >= t1 - span);
  const n = visible.length;
  const finite = (v: number | null): v is number => v !== null && Number.isFinite(v);
  const data = visible.flatMap((s) => series.map((x) => x.get(s))).filter(finite);
  const refValues = visible.flatMap((s) => refs.map((r) => r.get(s))).filter(finite);
  const { lo, hi, step } = scaleY(data, refValues, { zero, max: yMax });
  const x = (t: number) => PAD.left + ((t - (t1 - span)) / span) * plotW;
  const y = (v: number) => PAD.top + plotH - ((Math.min(Math.max(v, lo), hi) - lo) / (hi - lo)) * plotH;
  /** Unclamped, for reference lines that may lie outside (clipped) */
  const yRaw = (v: number) => PAD.top + plotH - ((v - lo) / (hi - lo)) * plotH;
  const ticks: number[] = [];
  for (let v = lo; v <= hi + step / 1000; v += step) ticks.push(v);
  const last = n ? visible[n - 1] : null;
  const shown = hover !== null && visible[hover] ? visible[hover] : null;

  /** SVG path of one value, lifting the pen at missing values and time gaps */
  const line = (get: (s: HistorySample) => number | null, clamp = true) => {
    const points: ([number, number] | null)[] = [];
    visible.forEach((s, i) => {
      if (i > 0 && s.t - visible[i - 1].t > GAP_MS) points.push(null);
      const v = get(s);
      points.push(v !== null ? [x(s.t), clamp ? y(v) : yRaw(v)] : null);
    });
    return path(points);
  };

  const onMove = (e: React.MouseEvent<SVGRectElement>) => {
    if (!n) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const t = t1 - span + ((e.clientX - rect.left) / rect.width) * span;
    let best = 0;
    for (let i = 1; i < n; i++) if (Math.abs(visible[i].t - t) < Math.abs(visible[best].t - t)) best = i;
    // Nothing to show in a gap
    setHover(Math.abs(visible[best].t - t) <= GAP_MS ? best : null);
  };

  const fmt = (v: number | null) => num(v, digits, unit);

  return (
    <figure className="min-w-0">
      <figcaption className="mb-2 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <span className="text-sm font-semibold">{title}</span>
        <span className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-slate-600 dark:text-slate-300">
          {series.map((s) => (
            <span key={s.label} className="flex items-center gap-1.5">
              <span className="inline-block h-0.5 w-4 rounded" style={{ background: s.color }} />
              {s.label}
              <span className="font-semibold tabular-nums text-slate-900 dark:text-slate-100">{fmt(last && s.get(last))}</span>
            </span>
          ))}
          {refs.map((r) => (
            <span key={r.label} className="flex items-center gap-1.5">
              <span className="inline-block w-4 border-t border-dashed" style={{ borderColor: "var(--chart-ref)" }} />
              {r.label}
              <span className="tabular-nums">{fmt(last && r.get(last))}</span>
            </span>
          ))}
        </span>
      </figcaption>
      <div ref={box} className="relative">
        <svg width={width} height={height} role="img" aria-label={title} className="block">
          {ticks.map((v) => (
            <g key={v}>
              <line x1={PAD.left} x2={width - PAD.right} y1={y(v)} y2={y(v)} stroke="var(--chart-grid)" strokeWidth={1} />
              <text x={PAD.left - 6} y={y(v) + 3} textAnchor="end" className="fill-slate-500 text-[10px] tabular-nums">
                {num(v, step < 1 ? 1 : 0)}
              </text>
            </g>
          ))}
          <text x={PAD.left} y={height - 4} className="fill-slate-500 text-[10px]">
            {spanLabel(span)}
          </text>
          <text x={width - PAD.right} y={height - 4} textAnchor="end" className="fill-slate-500 text-[10px]">
            {tr("jetzt", "now")}
          </text>
          <defs>
            <clipPath id={clipId}>
              <rect x={PAD.left} y={PAD.top} width={Math.max(0, plotW)} height={plotH} />
            </clipPath>
          </defs>
          {refs.map((r) => (
            <path
              key={r.label}
              clipPath={`url(#${clipId})`}
              d={line(r.get, false)}
              fill="none"
              stroke="var(--chart-ref)"
              strokeWidth={1}
              strokeDasharray="4 3"
            />
          ))}
          {series.map((s) => (
            <path
              key={s.label}
              d={line(s.get)}
              fill="none"
              stroke={s.color}
              strokeWidth={2}
              strokeLinejoin="round"
              strokeLinecap="round"
            />
          ))}
          {shown && (
            <g>
              <line x1={x(shown.t)} x2={x(shown.t)} y1={PAD.top} y2={PAD.top + plotH} stroke="var(--chart-ref)" strokeWidth={1} />
              {series.map((s) => {
                const v = s.get(shown);
                return v === null ? null : (
                  <circle
                    key={s.label}
                    cx={x(shown.t)}
                    cy={y(v)}
                    r={4}
                    fill={s.color}
                    className="stroke-white dark:stroke-slate-900"
                    strokeWidth={2}
                  />
                );
              })}
            </g>
          )}
          <rect
            x={PAD.left}
            y={PAD.top}
            width={Math.max(0, plotW)}
            height={plotH}
            fill="transparent"
            onMouseMove={onMove}
            onMouseLeave={() => setHover(null)}
          />
          {n === 0 && (
            <text x={PAD.left + plotW / 2} y={PAD.top + plotH / 2} textAnchor="middle" className="fill-slate-400 text-xs">
              {tr("Sammle Daten…", "Collecting data…")}
            </text>
          )}
        </svg>
        {shown && (
          <div
            className="pointer-events-none absolute top-1 z-10 rounded-lg border border-slate-200 bg-white px-3 py-2 text-xs shadow-md dark:border-slate-700 dark:bg-slate-800"
            style={x(shown.t) > width / 2 ? { right: width - x(shown.t) + 8 } : { left: x(shown.t) + 8 }}
          >
            <div className="mb-1 text-slate-500">{time(shown.t)}</div>
            {series.map((s) => (
              <div key={s.label} className="flex items-center justify-between gap-4">
                <span className="flex items-center gap-1.5">
                  <span className="inline-block h-2 w-2 rounded-full" style={{ background: s.color }} />
                  {s.label}
                </span>
                <span className="font-semibold tabular-nums">{fmt(s.get(shown))}</span>
              </div>
            ))}
            {refs.map((r) => (
              <div key={r.label} className="flex justify-between gap-4 text-slate-500">
                <span>{r.label}</span>
                <span className="tabular-nums">{fmt(r.get(shown))}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    </figure>
  );
}
