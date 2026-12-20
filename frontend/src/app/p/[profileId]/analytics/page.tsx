"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type { Campaign, ProfileMetrics } from "@/lib/types";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import {
  ChannelBarChart,
  DeliveryFunnelChart,
  DeliveryTrendLineChart,
  MessageActivityAreaChart,
  OutcomeDonutChart,
} from "@/components/analytics-charts";

export default function ProfileAnalyticsPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [days, setDays] = useState(14);
  const [metrics, setMetrics] = useState<ProfileMetrics | null>(null);
  const [campaigns, setCampaigns] = useState<Campaign[]>([]);

  useEffect(() => {
    Promise.all([
      api.profileMetrics(profileId, days).catch(() => null),
      api.listCampaigns(profileId).catch(() => []),
    ]).then(([m, c]) => {
      setMetrics(m);
      setCampaigns(c);
    });
  }, [profileId, days]);

  const campaignBarData = campaigns.slice(0, 8).map((c) => ({
    label: c.name.slice(0, 12),
    sent: c.sent_count,
    failed: c.failed_count,
  }));

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Profile Analytics</h1>
            <p className="text-sm text-muted-foreground">
              Real PostgreSQL telemetry distinguishing sent, accepted, delivered, read, and failed events.
            </p>
          </div>
          <div className="flex gap-2">
            {[7, 14, 30].map((d) => (
              <Button
                key={d}
                size="sm"
                variant={days === d ? "default" : "outline"}
                onClick={() => setDays(d)}
              >
                Last {d} days
              </Button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Channel Activity (Area)</CardTitle>
              <CardDescription>Daily email & WhatsApp outbound dispatches.</CardDescription>
            </CardHeader>
            <CardContent>
              <MessageActivityAreaChart data={metrics?.time_series ?? []} />
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Delivery vs Failures (Line)</CardTitle>
              <CardDescription>Provider-verified deliveries vs failures over time.</CardDescription>
            </CardHeader>
            <CardContent>
              <DeliveryTrendLineChart data={metrics?.time_series ?? []} />
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Campaign Performance (Bar)</CardTitle>
              <CardDescription>Sent vs failed across recent campaigns.</CardDescription>
            </CardHeader>
            <CardContent>
              <ChannelBarChart data={campaignBarData} />
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Message Outcome Mix (Donut)</CardTitle>
              <CardDescription>Breakdown of delivered, read, failed, and pending.</CardDescription>
            </CardHeader>
            <CardContent>
              <OutcomeDonutChart
                slices={[
                  { label: "Sent / Accepted", value: metrics?.successful_messages ?? 0, color: "#10b981" },
                  { label: "Delivered", value: metrics?.delivered_messages ?? 0, color: "#0ea5e9" },
                  { label: "Read", value: metrics?.read_messages ?? 0, color: "#f59e0b" },
                  { label: "Failed", value: metrics?.failed_messages ?? 0, color: "#f43f5e" },
                ]}
              />
            </CardContent>
          </Card>
        </div>

        <Card className="border-border">
          <CardHeader>
            <CardTitle className="text-base">Delivery & Read Conversion Funnel</CardTitle>
          </CardHeader>
          <CardContent>
            <DeliveryFunnelChart
              stages={[
                { label: "Sent / Accepted", value: metrics?.successful_messages ?? 0 },
                { label: "Delivered", value: metrics?.delivered_messages ?? 0 },
                { label: "Read", value: metrics?.read_messages ?? 0 },
              ]}
            />
          </CardContent>
        </Card>
      </div>
    </AppShell>
  );
}
