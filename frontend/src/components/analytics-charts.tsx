"use client";

import React, { useId, useMemo } from "react";
import { arc } from "d3-shape";
import { motion } from "motion/react";
import { AreaChart } from "@/components/charts/area-chart";
import { Area } from "@/components/charts/area";
import { LineChart } from "@/components/charts/line-chart";
import { Line } from "@/components/charts/line";
import { BarChart } from "@/components/charts/bar-chart";
import { Bar } from "@/components/charts/bar";
import { BarXAxis } from "@/components/charts/bar-x-axis";
import { Grid } from "@/components/charts/grid";
import { XAxis } from "@/components/charts/x-axis";
import { ChartTooltip } from "@/components/charts/tooltip";
import { PieChart } from "@/components/charts/pie-chart";
import { PieSlice } from "@/components/charts/pie-slice";
import { FunnelChart } from "@/components/charts/funnel-chart";
import type { TimeSeriesPoint } from "@/lib/types";

export function MessageActivityAreaChart({ data }: { data: TimeSeriesPoint[] }) {
  const chartData = useMemo(
    () =>
      data.map((d) => ({
        date: new Date(`${d.day}T00:00:00Z`),
        email_sent: d.email_sent,
        whatsapp_sent: d.whatsapp_sent,
        failed: d.failed,
      })),
    [data]
  );

  if (chartData.length === 0) {
    return (
      <div className="h-56 flex items-center justify-center text-sm text-muted-foreground">
        No message activity recorded in this period.
      </div>
    );
  }

  return (
    <AreaChart data={chartData} xDataKey="date" aspectRatio="2.4 / 1">
      <Grid horizontal />
      <Area dataKey="email_sent" fill="var(--chart-1)" fillOpacity={0.35} />
      <Area dataKey="whatsapp_sent" fill="var(--chart-2)" fillOpacity={0.35} />
      <XAxis />
      <ChartTooltip />
    </AreaChart>
  );
}

export function DeliveryTrendLineChart({ data }: { data: TimeSeriesPoint[] }) {
  const chartData = useMemo(
    () =>
      data.map((d) => ({
        date: new Date(`${d.day}T00:00:00Z`),
        delivered: d.delivered,
        failed: d.failed,
      })),
    [data]
  );

  if (chartData.length === 0) {
    return (
      <div className="h-56 flex items-center justify-center text-sm text-muted-foreground">
        No delivery events recorded yet.
      </div>
    );
  }

  return (
    <LineChart data={chartData} xDataKey="date" aspectRatio="2.4 / 1">
      <Grid horizontal />
      <Line dataKey="delivered" stroke="var(--chart-1)" />
      <Line dataKey="failed" stroke="var(--chart-4)" />
      <XAxis />
      <ChartTooltip />
    </LineChart>
  );
}

export function ChannelBarChart({
  data,
}: {
  data: Array<{ label: string; sent: number; failed: number }>;
}) {
  if (data.length === 0) {
    return (
      <div className="h-56 flex items-center justify-center text-sm text-muted-foreground">
        No campaign volume yet.
      </div>
    );
  }
  return (
    <BarChart data={data} xDataKey="label" aspectRatio="2.4 / 1">
      <Grid horizontal />
      <Bar dataKey="sent" fill="var(--chart-1)" lineCap="round" />
      <Bar dataKey="failed" fill="var(--chart-4)" lineCap="round" />
      <BarXAxis />
      <ChartTooltip showCrosshair={false} />
    </BarChart>
  );
}

export function OutcomeDonutChart({
  slices,
}: {
  slices: Array<{ label: string; value: number; color: string }>;
}) {
  const nonZero = slices.filter((s) => s.value > 0);
  if (nonZero.length === 0) {
    return (
      <div className="h-52 flex items-center justify-center text-sm text-muted-foreground">
        No outcome data yet.
      </div>
    );
  }

  return (
    <div className="flex flex-col sm:flex-row items-center gap-6 justify-center">
      <PieChart data={nonZero} size={200} innerRadius={60} padAngle={0.03} cornerRadius={4}>
        {nonZero.map((s, idx) => (
          <PieSlice key={s.label} index={idx} color={s.color} />
        ))}
      </PieChart>
      <div className="space-y-2 text-xs">
        {slices.map((s) => (
          <div key={s.label} className="flex items-center justify-between gap-6">
            <span className="flex items-center gap-2 text-muted-foreground">
              <span
                className="h-2.5 w-2.5 rounded-full"
                style={{ backgroundColor: s.color }}
              />
              {s.label}
            </span>
            <span className="font-mono font-medium tabular-nums">{s.value}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

export function DeliveryFunnelChart({
  stages,
}: {
  stages: Array<{ label: string; value: number; displayValue?: string }>;
}) {
  if (stages.every((s) => s.value === 0)) {
    return (
      <div className="h-48 flex items-center justify-center text-sm text-muted-foreground">
        Send messages or run a campaign to populate delivery funnel data.
      </div>
    );
  }
  return <FunnelChart data={stages} color="var(--chart-1)" layers={3} />;
}

export function DeliveryGaugeChart({
  value,
  label = "Success Rate",
  size = 216,
  thickness = 18,
}: {
  value: number;
  label?: string;
  size?: number;
  thickness?: number;
}) {
  const gradId = useId().replace(/:/g, "");
  const clamped = Math.max(0, Math.min(100, Number.isFinite(value) ? value : 0));
  const height = Math.round(size * 0.62);
  const cx = size / 2;
  const cy = height - 10;
  const outerR = Math.min(size * 0.44, height - 16);
  const innerR = outerR - thickness;

  const { trackPath, fillPath } = useMemo(() => {
    const startAngle = -Math.PI / 2;
    const endAngle = Math.PI / 2;
    const valueAngle = startAngle + (clamped / 100) * Math.PI;
    const trackGen = arc<unknown>()
      .innerRadius(innerR)
      .outerRadius(outerR)
      .startAngle(startAngle)
      .endAngle(endAngle)
      .cornerRadius(thickness / 2);

    const fillGen = arc<unknown>()
      .innerRadius(innerR)
      .outerRadius(outerR)
      .startAngle(startAngle)
      .endAngle(valueAngle)
      .cornerRadius(thickness / 2);

    return {
      trackPath: trackGen({}) || "",
      fillPath: clamped > 0 ? fillGen({}) || "" : "",
    };
  }, [innerR, outerR, thickness, clamped]);

  return (
    <div className="relative flex flex-col items-center justify-center select-none">
      <svg width={size} height={height} viewBox={`0 0 ${size} ${height}`} className="overflow-visible">
        <defs>
          <linearGradient id={`orqio-gauge-${gradId}`} x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="#2563EB" />
            <stop offset="100%" stopColor="#60A5FA" />
          </linearGradient>
        </defs>
        <g transform={`translate(${cx}, ${cy})`}>
          <path d={trackPath} fill="var(--chart-track, #ECEEF1)" />
          {fillPath && (
            <motion.path
              d={fillPath}
              fill={`url(#orqio-gauge-${gradId})`}
              initial={{ opacity: 0, scale: 0.94 }}
              animate={{ opacity: 1, scale: 1 }}
              transition={{ duration: 0.55, ease: [0.22, 1, 0.36, 1] }}
            />
          )}
        </g>
      </svg>
      <div className="pointer-events-none absolute bottom-2 flex flex-col items-center text-center">
        <span className="text-[11px] font-medium text-muted-foreground">{label}</span>
        <span className="text-2xl font-extrabold tracking-tight text-foreground tabular-nums">
          {clamped.toFixed(1)}%
        </span>
      </div>
    </div>
  );
}
