"use client";

import React, { useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { AnimatePresence, motion } from "motion/react";
import { AppShell } from "@/components/app-shell";
import { useApp } from "@/components/providers";
import { api } from "@/lib/api";
import type { AuditLog, GlobalMetrics, Profile, SystemHealth } from "@/lib/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import SmoothTab, { type SwipeTabItem } from "@/components/kokonutui/smooth-tab";
import {
  DeliveryGaugeChart,
  MessageActivityAreaChart,
  OutcomeDonutChart,
} from "@/components/analytics-charts";
import {
  Activity,
  ArrowUpRight,
  Briefcase,
  ExternalLink,
  GitBranch,
  KeyRound,
  Mail,
  Plus,
  Server,
  Sparkles,
  Users,
  Zap,
} from "lucide-react";

function formatUptime(sec: number) {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m ${sec % 60}s`;
}

function ProfileRows({
  list,
  onSelect,
}: {
  list: Profile[];
  onSelect: (id: string) => void;
}) {
  if (list.length === 0) {
    return (
      <div className="rounded-2xl bg-secondary/50 p-6 text-center text-xs text-muted-foreground space-y-2">
        <p>No profiles match this filter yet.</p>
        <Button
          size="sm"
          className="rounded-full"
          render={<Link href="/profiles/new" />}
          nativeButton={false}
        >
          Create Profile
        </Button>
      </div>
    );
  }

  return (
    <div className="space-y-2">
      {list.slice(0, 6).map((p) => {
        const initials = p.name
          .trim()
          .split(/\s+/)
          .slice(0, 2)
          .map((s) => s[0])
          .join("")
          .toUpperCase();

        return (
          <Link
            key={p.id}
            href={`/p/${p.id}`}
            onClick={() => onSelect(p.id)}
            className="flex flex-wrap sm:flex-nowrap items-center justify-between gap-3 rounded-2xl bg-secondary/55 hover:bg-secondary/90 px-3.5 py-2.5 transition-colors"
          >
            <div className="flex items-center gap-3 min-w-0 flex-1">
              <div className="h-8 w-8 shrink-0 rounded-full border border-border bg-card flex items-center justify-center font-mono text-[10.5px] font-bold text-foreground">
                {initials || "PR"}
              </div>
              <div className="min-w-0">
                <div className="text-[13px] font-semibold text-foreground truncate">
                  {p.name}
                </div>
                <div className="text-[11px] font-mono text-muted-foreground truncate capitalize">
                  {p.profile_type} · {p.timezone}
                </div>
              </div>
            </div>

            <div className="font-mono text-[11px] text-muted-foreground hidden md:block">
              {p.slug}
            </div>

            <div className="flex items-center gap-2">
              <Badge
                variant={
                  p.status === "active"
                    ? "success"
                    : p.status === "archived"
                    ? "risk"
                    : "warning"
                }
                className="text-[10.5px] capitalize"
              >
                {p.status}
              </Badge>
              <ArrowUpRight className="h-3.5 w-3.5 text-muted-foreground" />
            </div>
          </Link>
        );
      })}
    </div>
  );
}

export default function GlobalOverviewPage() {
  const { selectProfile } = useApp();
  const [metrics, setMetrics] = useState<GlobalMetrics | null>(null);
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [activity, setActivity] = useState<AuditLog[]>([]);
  const [days, setDays] = useState(14);
  const [loading, setLoading] = useState(true);
  const [insightIndex, setInsightIndex] = useState(0);
  const [profileFilter, setProfileFilter] = useState<"all" | "active" | "inactive">("all");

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
        setActivity(a.slice(0, 6));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [days]);

  const insights = useMemo(() => {
    const activeCount = metrics?.active_profiles ?? profiles.filter((p) => p.status === "active").length;
    const totalCount = metrics?.total_profiles ?? profiles.length;
    const gmailCount = metrics?.connected_gmail_accounts ?? 0;
    const waCount = metrics?.connected_whatsapp_accounts ?? 0;
    const workflows = metrics?.active_workflows ?? 0;
    const pending = metrics?.pending_jobs ?? 0;

    return [
      {
        pill: "Tenant Isolation",
        tag: "RLS ACTIVE",
        headline: `${activeCount} of ${totalCount} isolated profile workspaces active with scoped credentials`,
        href: "/profiles",
      },
      {
        pill: "Connected Channels",
        tag: "OMNICHANNEL",
        headline: `${gmailCount} Gmail account(s) & ${waCount} WhatsApp Business number(s) wired to worker queue`,
        href: "/monitoring",
      },
      {
        pill: "Automation Engine",
        tag: "PERSISTENT",
        headline: `${workflows} workflow(s) live with ${pending} pending background job(s) in PostgreSQL queue`,
        href: "/monitoring",
      },
      {
        pill: "Vault & Keys",
        tag: "AES-256-GCM",
        headline: "Configure Google OAuth & Places API credentials directly inside Global Settings",
        href: "/settings",
      },
    ];
  }, [metrics, profiles]);

  const workspaceTabs: SwipeTabItem[] = useMemo(() => {
    const onSelect = (id: string) => {
      void selectProfile(id);
    };
    return [
      {
        id: "all",
        title: `All (${profiles.length})`,
        content: <ProfileRows list={profiles} onSelect={onSelect} />,
      },
      {
        id: "active",
        title: `Active (${profiles.filter((p) => p.status === "active").length})`,
        content: (
          <ProfileRows
            list={profiles.filter((p) => p.status === "active")}
            onSelect={onSelect}
          />
        ),
      },
      {
        id: "inactive",
        title: `Inactive (${profiles.filter((p) => p.status !== "active").length})`,
        content: (
          <ProfileRows
            list={profiles.filter((p) => p.status !== "active")}
            onSelect={onSelect}
          />
        ),
      },
    ];
  }, [profiles, selectProfile]);

  const activeInsight = insights[insightIndex % insights.length];
  const totalOutbound = (metrics?.total_emails_sent ?? 0) + (metrics?.total_whatsapp_sent ?? 0);
  const totalAttempts = (metrics?.successful_messages ?? 0) + (metrics?.failed_messages ?? 0);
  const successRatePct =
    totalAttempts > 0
      ? ((metrics?.successful_messages ?? 0) / totalAttempts) * 100
      : 100;

  return (
    <AppShell>
      <div className="space-y-4">
        {/* NyayBhakt-style Title + Quick Action Strip */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-1">
          <div>
            <h1 className="font-serif text-2xl sm:text-[26px] font-bold tracking-tight text-foreground">
              Automation Telemetry &amp; Control Center
            </h1>
            <p className="text-xs text-muted-foreground mt-0.5">
              Multi-profile tenant isolation, omnichannel worker queue, CRM contacts, and encrypted API vaults.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="flex items-center rounded-full border border-border bg-secondary/60 p-0.5">
              {[7, 14, 30].map((d) => (
                <button
                  key={d}
                  type="button"
                  onClick={() => setDays(d)}
                  className={`rounded-full px-3 py-1 text-xs font-mono font-semibold transition-colors ${
                    days === d
                      ? "bg-card text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground"
                  }`}
                >
                  {d}d
                </button>
              ))}
            </div>
            <Button
              variant="outline"
              size="sm"
              className="rounded-full gap-1.5 text-xs"
              render={<Link href="/settings" />}
              nativeButton={false}
            >
              <KeyRound className="h-3.5 w-3.5 text-primary" />
              API Keys
            </Button>
            <Button
              variant="outline"
              size="sm"
              className="rounded-full gap-1.5 text-xs"
              render={<Link href="/users" />}
              nativeButton={false}
            >
              <Users className="h-3.5 w-3.5 text-[#10B981]" />
              Users
            </Button>
            <Button
              size="sm"
              className="rounded-full gap-1.5 text-xs"
              render={<Link href="/profiles/new" />}
              nativeButton={false}
            >
              <Plus className="h-3.5 w-3.5" />
              New Profile
            </Button>
          </div>
        </div>

        {/* Row 1: 3-Column Bento Grid */}
        {loading ? (
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            <Skeleton className="h-[296px] rounded-[24px]" />
            <Skeleton className="h-[296px] rounded-[24px]" />
            <Skeleton className="h-[296px] rounded-[24px]" />
          </div>
        ) : (
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            {/* Card 1: Spotlight System Insights */}
            <motion.div
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.28, delay: 0.02 }}
              className="relative overflow-hidden rounded-[24px] border border-[#DBEAFE] dark:border-[#283048] bg-[#F8FAFF] dark:bg-[#161822] p-5 flex flex-col justify-between min-h-[296px] shadow-bento"
            >
              <div className="absolute inset-0 np-grid-bg opacity-75 pointer-events-none" />
              <div
                className="absolute -top-12 -right-12 w-56 h-56 rounded-full pointer-events-none"
                style={{
                  background:
                    "radial-gradient(circle, rgba(37, 99, 235, 0.28) 0%, rgba(37, 99, 235, 0) 70%)",
                }}
              />

              <div className="relative z-10 flex items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 rounded-full border border-[#BFDBFE] dark:border-[#313E63] bg-[#EFF6FF] dark:bg-[#1E2538] px-3 py-1 text-[11px] font-semibold text-[#2563EB] dark:text-[#60A5FA]">
                  <Sparkles className="h-3 w-3" />
                  {activeInsight.pill}
                </span>
                <Badge variant="success" className="font-mono text-[10px]">
                  {activeInsight.tag}
                </Badge>
              </div>

              <div className="relative z-10 mt-8 space-y-3">
                <div className="flex items-center gap-1.5">
                  {insights.map((ins, i) => (
                    <button
                      key={ins.pill}
                      type="button"
                      onClick={() => setInsightIndex(i)}
                      aria-label={`Insight ${i + 1}`}
                      className={`h-1.5 rounded-full transition-all duration-300 ${
                        i === insightIndex
                          ? "w-5 bg-[#2563EB] dark:bg-[#60A5FA]"
                          : "w-1.5 bg-muted-foreground/35 hover:bg-muted-foreground/60"
                      }`}
                    />
                  ))}
                </div>

                <div className="flex items-end justify-between gap-3">
                  <AnimatePresence mode="wait">
                    <motion.p
                      key={activeInsight.headline}
                      initial={{ opacity: 0, y: 6 }}
                      animate={{ opacity: 1, y: 0 }}
                      exit={{ opacity: 0, y: -6 }}
                      transition={{ duration: 0.2 }}
                      className="font-serif text-[19px] font-semibold leading-snug text-foreground"
                    >
                      {activeInsight.headline}
                    </motion.p>
                  </AnimatePresence>
                  <Link
                    href={activeInsight.href}
                    title="Open module"
                    className="shrink-0 h-9 w-9 rounded-xl border border-border bg-card/90 hover:bg-secondary flex items-center justify-center text-foreground transition-all active:scale-95"
                  >
                    <ArrowUpRight className="h-4 w-4" />
                  </Link>
                </div>
              </div>
            </motion.div>

            {/* Card 2: Outbound Velocity (Area Chart) */}
            <motion.div
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.28, delay: 0.06 }}
              className="rounded-[24px] border border-border bg-card p-5 flex flex-col justify-between min-h-[296px] shadow-bento"
            >
              <div className="space-y-2.5">
                <div className="flex items-center justify-between">
                  <span className="text-[15px] font-bold text-foreground flex items-center gap-2">
                    <Mail className="h-4 w-4 text-primary" />
                    Message Velocity ({days}d)
                  </span>
                  <Link
                    href="/monitoring"
                    className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                    title="System Monitoring"
                  >
                    <ArrowUpRight className="h-4 w-4" />
                  </Link>
                </div>

                <div className="flex items-baseline gap-2.5">
                  <span className="text-3xl font-extrabold tracking-tight text-foreground tabular-nums">
                    {totalOutbound.toLocaleString()}
                  </span>
                  <Badge variant="success" className="text-[10.5px] font-mono">
                    {metrics?.total_contacts ?? 0} CRM contacts
                  </Badge>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="rounded-full border border-border bg-secondary px-2.5 py-0.5 font-mono text-[11px] text-secondary-foreground">
                    {metrics?.total_emails_sent ?? 0} emails
                  </span>
                  <span className="rounded-full border border-border bg-secondary px-2.5 py-0.5 font-mono text-[11px] text-secondary-foreground">
                    {metrics?.total_whatsapp_sent ?? 0} WhatsApp
                  </span>
                  <span className="rounded-full border border-[#FECACA] dark:border-[#521E22] bg-[#FEE2E2] dark:bg-[#2B1214] px-2.5 py-0.5 font-mono text-[11px] text-[#7F1D1D] dark:text-[#FCA5A5]">
                    {metrics?.failed_messages ?? 0} failed
                  </span>
                </div>
              </div>

              <div className="mt-2">
                <MessageActivityAreaChart data={metrics?.time_series ?? []} />
              </div>
            </motion.div>

            {/* Card 3: Delivery Health & Gauge */}
            <motion.div
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.28, delay: 0.1 }}
              className="rounded-[24px] border border-border bg-card p-5 flex flex-col justify-between min-h-[296px] shadow-bento"
            >
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-[15px] font-bold text-foreground flex items-center gap-2">
                    <Zap className="h-4 w-4 text-primary" />
                    Delivery &amp; Queue Health
                  </span>
                  <div className="flex items-center gap-2 mt-1">
                    <span className="text-2xl font-extrabold tracking-tight text-foreground tabular-nums">
                      {metrics?.active_workflows ?? 0} Workflows
                    </span>
                    <Badge variant="info" className="font-mono text-[10px]">
                      {metrics?.pending_jobs ?? 0} queued
                    </Badge>
                  </div>
                </div>
                <Link
                  href="/monitoring"
                  className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                  title="Queue Monitoring"
                >
                  <ArrowUpRight className="h-4 w-4" />
                </Link>
              </div>

              <DeliveryGaugeChart value={successRatePct} label="Dispatch Success" />

              <div className="flex items-center justify-center gap-3 pt-1">
                <span className="inline-flex items-center gap-1.5 rounded-full bg-secondary px-2.5 py-1 font-mono text-[10.5px] text-secondary-foreground">
                  <span className="h-2 w-2 rounded-full bg-[#2563EB] dark:bg-[#60A5FA]" />
                  Gmail: {metrics?.connected_gmail_accounts ?? 0}
                </span>
                <span className="inline-flex items-center gap-1.5 rounded-full bg-secondary px-2.5 py-1 font-mono text-[10.5px] text-secondary-foreground">
                  <span className="h-2 w-2 rounded-full bg-[#10B981]" />
                  WhatsApp: {metrics?.connected_whatsapp_accounts ?? 0}
                </span>
              </div>
            </motion.div>
          </div>
        )}

        {/* Row 2: Asymmetric 2:1 (Workspaces Directory | Delivery Outcomes) */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          {/* Card 4: Workspaces List (2 Cols) */}
          <motion.div
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.28, delay: 0.14 }}
            className="lg:col-span-2 rounded-[24px] border border-border bg-card p-5 flex flex-col justify-between shadow-bento"
          >
            <div className="flex flex-wrap items-center justify-between gap-3 pb-3">
              <div>
                <h2 className="text-base font-bold text-foreground flex items-center gap-2">
                  <Briefcase className="h-4 w-4 text-primary" />
                  Profile Workspaces ({profiles.length})
                </h2>
                <p className="text-xs text-muted-foreground mt-0.5">
                  Isolated communication tenants scoped by PostgreSQL Row-Level Security
                </p>
              </div>
              <Link
                href="/profiles"
                className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                title="Manage all profiles"
              >
                <ArrowUpRight className="h-4 w-4" />
              </Link>
            </div>

            <SmoothTab
              items={workspaceTabs}
              value={profileFilter}
              onValueChange={(v) =>
                setProfileFilter(v as "all" | "active" | "inactive")
              }
              label="Filter profile workspaces"
              activeColor="bg-[#2563EB] dark:bg-[#60A5FA]"
              activeTextColor="text-white dark:text-[#0D0E11]"
              className="max-w-none"
            />
          </motion.div>

          {/* Card 5: Outcome Breakdown */}
          <motion.div
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.28, delay: 0.18 }}
            className="rounded-[24px] border border-border bg-card p-5 flex flex-col justify-between shadow-bento"
          >
            <div className="space-y-1">
              <div className="flex items-center justify-between">
                <span className="text-base font-bold text-foreground flex items-center gap-2">
                  <GitBranch className="h-4 w-4 text-primary" />
                  Outcome Breakdown
                </span>
                <Link
                  href="/monitoring"
                  className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                  title="Queue Monitoring"
                >
                  <ArrowUpRight className="h-4 w-4" />
                </Link>
              </div>
              <p className="text-xs text-muted-foreground">
                Successful, failed &amp; pending queued dispatches
              </p>
            </div>

            <div className="my-2">
              <OutcomeDonutChart
                slices={[
                  {
                    label: "Successful",
                    value: metrics?.successful_messages ?? 0,
                    color: "#10B981",
                  },
                  {
                    label: "Failed",
                    value: metrics?.failed_messages ?? 0,
                    color: "#EF4444",
                  },
                  {
                    label: "Pending",
                    value: metrics?.pending_jobs ?? 0,
                    color: "#F59E0B",
                  },
                ]}
              />
            </div>

            <div className="flex flex-wrap items-center gap-1.5 pt-1">
              {["Email", "WhatsApp", "Places CRM", "Workflows"].map((chip) => (
                <span
                  key={chip}
                  className="rounded-lg border border-border bg-secondary/70 px-2 py-0.5 font-mono text-[10px] font-medium text-muted-foreground"
                >
                  {chip}
                </span>
              ))}
            </div>
          </motion.div>
        </div>

        {/* Row 3: Recent Audit Activity & Engine Diagnostics */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <div className="lg:col-span-2 rounded-[24px] border border-border bg-card p-5 shadow-bento">
            <div className="flex items-center justify-between mb-3">
              <div>
                <h3 className="text-sm font-bold text-foreground flex items-center gap-2">
                  <Activity className="h-4 w-4 text-primary" />
                  Recent Security &amp; System Activity
                </h3>
                <p className="text-xs text-muted-foreground">
                  Immutable administrative audit trail across all workspaces
                </p>
              </div>
              <Button
                variant="ghost"
                size="sm"
                className="text-xs rounded-full"
                render={<Link href="/audit-logs" />}
                nativeButton={false}
              >
                Audit Logs →
              </Button>
            </div>
            {activity.length === 0 ? (
              <p className="text-xs text-muted-foreground py-4">No activity recorded yet.</p>
            ) : (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                {activity.map((a) => (
                  <div
                    key={a.id}
                    className="flex items-center justify-between gap-2 rounded-2xl border border-border/70 bg-secondary/45 px-3 py-2 text-xs"
                  >
                    <div className="min-w-0">
                      <div className="font-mono font-semibold text-foreground truncate">
                        {a.action}
                      </div>
                      <div className="text-[11px] text-muted-foreground truncate">
                        {a.resource_type}
                        {a.resource_id ? ` · ${a.resource_id.slice(0, 8)}` : ""}
                      </div>
                    </div>
                    <span className="font-mono text-[10px] text-muted-foreground shrink-0">
                      {new Date(a.created_at).toLocaleTimeString([], {
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="rounded-[24px] border border-border bg-card p-5 shadow-bento space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-sm font-bold text-foreground flex items-center gap-2">
                <Server className="h-4 w-4 text-primary" />
                Engine &amp; Diagnostics
              </span>
              <span className="font-mono text-[10.5px] text-[#10B981] flex items-center gap-1">
                Rust API <ExternalLink className="h-3 w-3" />
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2 text-[11px] font-mono">
              <div className="rounded-xl bg-secondary/60 px-2.5 py-2">
                <div className="text-muted-foreground">Database</div>
                <div className="font-semibold text-foreground mt-0.5">
                  {health?.database_ok ? "PostgreSQL OK" : "Degraded"}
                </div>
              </div>
              <div className="rounded-xl bg-secondary/60 px-2.5 py-2">
                <div className="text-muted-foreground">Uptime</div>
                <div className="font-semibold text-foreground mt-0.5">
                  {formatUptime(health?.uptime_seconds || 0)}
                </div>
              </div>
              <div className="rounded-xl bg-secondary/60 px-2.5 py-2">
                <div className="text-muted-foreground">Workers</div>
                <div className="font-semibold text-foreground mt-0.5">
                  {health?.workers.length ?? 0} active
                </div>
              </div>
              <div className="rounded-xl bg-secondary/60 px-2.5 py-2">
                <div className="text-muted-foreground">Pending Jobs</div>
                <div className="font-semibold text-foreground mt-0.5">
                  {metrics?.pending_jobs ?? 0}
                </div>
              </div>
            </div>
            <div className="flex items-center gap-2 pt-0.5">
              <Button
                variant="outline"
                size="sm"
                className="flex-1 rounded-xl text-xs h-8"
                render={<Link href="/monitoring" />}
                nativeButton={false}
              >
                Monitoring
              </Button>
              <Button
                variant="outline"
                size="sm"
                className="flex-1 rounded-xl text-xs h-8"
                render={<Link href="/settings" />}
                nativeButton={false}
              >
                Global Vault
              </Button>
            </div>
          </div>
        </div>
      </div>
    </AppShell>
  );
}
