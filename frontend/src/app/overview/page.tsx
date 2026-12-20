"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type { AuditLog, GlobalMetrics, Profile, SystemHealth } from "@/lib/types";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import {
  MessageActivityAreaChart,
  OutcomeDonutChart,
} from "@/components/analytics-charts";
import {
  Activity,
  Briefcase,
  CheckCircle2,
  Clock,
  GitBranch,
  Mail,
  MessageSquare,
  Plus,
  Users,
} from "lucide-react";

export default function GlobalOverviewPage() {
  const [metrics, setMetrics] = useState<GlobalMetrics | null>(null);
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [activity, setActivity] = useState<AuditLog[]>([]);
  const [days, setDays] = useState(14);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    Promise.all([
      api.globalMetrics(days).catch(() => null),
      api.systemHealth().catch(() => null),
      api.listProfiles().catch(() => []),
      api.systemActivity().catch(() => []),
    ])
      .then(([m, h, p, a]) => {
        if (!active) return;
        setMetrics(m);
        setHealth(h);
        setProfiles(p);
        setActivity(a.slice(0, 8));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [days]);

  const kpis = metrics
    ? [
        {
          label: "Active Profiles",
          value: `${metrics.active_profiles} / ${metrics.total_profiles}`,
          icon: Briefcase,
        },
        {
          label: "Connected Gmail / WA",
          value: `${metrics.connected_gmail_accounts} / ${metrics.connected_whatsapp_accounts}`,
          icon: Mail,
        },
        { label: "Total Contacts", value: metrics.total_contacts, icon: Users },
        { label: "Emails Sent", value: metrics.total_emails_sent, icon: Mail },
        { label: "WhatsApp Sent", value: metrics.total_whatsapp_sent, icon: MessageSquare },
        {
          label: "Success / Failed",
          value: `${metrics.successful_messages} / ${metrics.failed_messages}`,
          icon: CheckCircle2,
        },
        { label: "Pending Jobs", value: metrics.pending_jobs, icon: Clock },
        { label: "Active Workflows", value: metrics.active_workflows, icon: GitBranch },
      ]
    : [];

  return (
    <AppShell>
      <div className="space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Global Overview</h1>
            <p className="text-sm text-muted-foreground">
              Cross-profile telemetry, provider connections, and background worker health.
            </p>
          </div>
          <div className="flex items-center gap-2">
            {[7, 14, 30].map((d) => (
              <Button
                key={d}
                size="sm"
                variant={days === d ? "default" : "outline"}
                onClick={() => setDays(d)}
              >
                {d}d
              </Button>
            ))}
            <Button size="sm" render={<Link href="/profiles/new" />} nativeButton={false}>
              <Plus className="mr-1.5 h-4 w-4" />
              New Profile
            </Button>
          </div>
        </div>

        {/* KPI Grid */}
        {loading ? (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
            {Array.from({ length: 8 }).map((_, i) => (
              <Skeleton key={i} className="h-24 rounded-xl" />
            ))}
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
            {kpis.map((k) => {
              const Icon = k.icon;
              return (
                <Card key={k.label} className="border-border">
                  <CardContent className="p-4 flex items-center justify-between">
                    <div>
                      <p className="text-xs text-muted-foreground">{k.label}</p>
                      <p className="text-2xl font-semibold font-mono tabular-nums mt-1">
                        {k.value}
                      </p>
                    </div>
                    <div className="h-9 w-9 rounded-lg bg-primary/10 text-primary flex items-center justify-center">
                      <Icon className="h-4 w-4" />
                    </div>
                  </CardContent>
                </Card>
              );
            })}
          </div>
        )}

        {/* Bklit Charts */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <Card className="lg:col-span-2 border-border">
            <CardHeader>
              <CardTitle className="text-base">Cross-Profile Message Activity</CardTitle>
              <CardDescription>
                Daily outbound email and WhatsApp dispatch volume from PostgreSQL logs.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <MessageActivityAreaChart data={metrics?.time_series ?? []} />
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Delivery Outcome Breakdown</CardTitle>
              <CardDescription>Successful vs failed dispatches & queued jobs.</CardDescription>
            </CardHeader>
            <CardContent>
              <OutcomeDonutChart
                slices={[
                  {
                    label: "Successful",
                    value: metrics?.successful_messages ?? 0,
                    color: "#10b981",
                  },
                  {
                    label: "Failed",
                    value: metrics?.failed_messages ?? 0,
                    color: "#f43f5e",
                  },
                  {
                    label: "Pending",
                    value: metrics?.pending_jobs ?? 0,
                    color: "#f59e0b",
                  },
                ]}
              />
            </CardContent>
          </Card>
        </div>

        {/* Profiles & Recent Activity */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <Card className="border-border">
            <CardHeader className="flex flex-row items-center justify-between">
              <div>
                <CardTitle className="text-base">Workspaces ({profiles.length})</CardTitle>
                <CardDescription>Isolated profile tenants on this server.</CardDescription>
              </div>
              <Button variant="outline" size="sm" render={<Link href="/profiles" />} nativeButton={false}>
                Manage
              </Button>
            </CardHeader>
            <CardContent className="divide-y divide-border">
              {profiles.length === 0 ? (
                <p className="text-sm text-muted-foreground py-6 text-center">
                  No profiles created yet.
                </p>
              ) : (
                profiles.slice(0, 6).map((p) => (
                  <div key={p.id} className="py-2.5 flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <Link
                        href={`/p/${p.id}`}
                        className="font-medium text-sm hover:text-primary truncate block"
                      >
                        {p.name}
                      </Link>
                      <p className="text-xs text-muted-foreground capitalize">
                        {p.profile_type} · {p.timezone}
                      </p>
                    </div>
                    <Badge variant={p.status === "active" ? "default" : "secondary"}>
                      {p.status}
                    </Badge>
                  </div>
                ))
              )}
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader className="flex flex-row items-center justify-between">
              <div>
                <CardTitle className="text-base">System Health & Recent Activity</CardTitle>
                <CardDescription>
                  API uptime {health?.uptime_seconds ?? 0}s · {health?.workers.length ?? 0} worker(s)
                </CardDescription>
              </div>
              <Button variant="outline" size="sm" render={<Link href="/audit-logs" />} nativeButton={false}>
                <Activity className="mr-1.5 h-3.5 w-3.5" />
                Audit Log
              </Button>
            </CardHeader>
            <CardContent className="divide-y divide-border">
              {activity.length === 0 ? (
                <p className="text-sm text-muted-foreground py-6 text-center">
                  No audit events recorded yet.
                </p>
              ) : (
                activity.map((a) => (
                  <div key={a.id} className="py-2 flex items-center justify-between text-xs gap-3">
                    <div className="min-w-0">
                      <span className="font-mono font-medium text-foreground">{a.action}</span>
                      <span className="text-muted-foreground ml-2">{a.resource_type}</span>
                    </div>
                    <span className="text-muted-foreground shrink-0 font-mono">
                      {new Date(a.created_at).toLocaleTimeString()}
                    </span>
                  </div>
                ))
              )}
            </CardContent>
          </Card>
        </div>
      </div>
    </AppShell>
  );
}
