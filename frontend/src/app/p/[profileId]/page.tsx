"use client";

import React, { use, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { AnimatePresence, motion } from "motion/react";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type {
  Campaign,
  Integration,
  MessageRecord,
  Profile,
  ProfileMetrics,
} from "@/lib/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import SmoothTab, { type SwipeTabItem } from "@/components/kokonutui/smooth-tab";
import {
  DeliveryFunnelChart,
  DeliveryGaugeChart,
  MessageActivityAreaChart,
} from "@/components/analytics-charts";
import {
  ArrowUpRight,
  GitBranch,
  Mail,
  MapPin,
  MessageSquare,
  Send,
  Settings,
  Sparkles,
  Users,
  Zap,
} from "lucide-react";

function DispatchRows({ list }: { list: MessageRecord[] }) {
  const slice = list.slice(0, 6);
  if (slice.length === 0) {
    return (
      <div className="rounded-2xl bg-secondary/50 p-6 text-center text-xs text-muted-foreground">
        No messages sent for this channel yet.
      </div>
    );
  }

  return (
    <div className="space-y-2">
      {slice.map((m) => (
        <div
          key={m.id}
          className="flex flex-wrap sm:flex-nowrap items-center justify-between gap-3 rounded-2xl bg-secondary/55 hover:bg-secondary/90 px-3.5 py-2.5 transition-colors"
        >
          <div className="flex items-center gap-3 min-w-0 flex-1">
            <div className="h-8 w-8 shrink-0 rounded-full border border-border bg-card flex items-center justify-center text-primary">
              {m.channel === "email" ? (
                <Mail className="h-3.5 w-3.5" />
              ) : (
                <MessageSquare className="h-3.5 w-3.5" />
              )}
            </div>
            <div className="min-w-0">
              <div className="text-[13px] font-mono font-semibold text-foreground truncate">
                {m.to_address}
              </div>
              <div className="text-[11px] text-muted-foreground truncate">
                {m.subject || m.body_preview || m.provider}
              </div>
            </div>
          </div>
          <Badge
            variant={
              m.status === "failed"
                ? "risk"
                : m.status === "delivered" || m.status === "read"
                ? "success"
                : "info"
            }
            className="text-[10.5px] capitalize"
          >
            {m.status}
          </Badge>
        </div>
      ))}
    </div>
  );
}

export default function ProfileOverviewPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [metrics, setMetrics] = useState<ProfileMetrics | null>(null);
  const [integrations, setIntegrations] = useState<Integration[]>([]);
  const [messages, setMessages] = useState<MessageRecord[]>([]);
  const [campaigns, setCampaigns] = useState<Campaign[]>([]);
  const [msgFilter, setMsgFilter] = useState<"all" | "email" | "whatsapp">("all");
  const [insightIndex, setInsightIndex] = useState(0);

  useEffect(() => {
    let active = true;
    Promise.all([
      api.getProfile(profileId).catch(() => null),
      api.profileMetrics(profileId, 14).catch(() => null),
      api.getEmailIntegrations(profileId).catch(() => []),
      api.getWhatsAppIntegration(profileId).catch(() => []),
      api.getMapsIntegration(profileId).catch(() => []),
      api.profileMessages(profileId).catch(() => []),
      api.listCampaigns(profileId).catch(() => []),
    ]).then(([p, m, emailI, waI, mapsI, msgs, camps]) => {
      if (!active) return;
      setProfile(p);
      setMetrics(m);
      setIntegrations([...emailI, ...waI, ...mapsI]);
      setMessages(msgs.slice(0, 12));
      setCampaigns(
        camps.filter((c) => c.status === "scheduled" || c.status === "running")
      );
    });
    return () => {
      active = false;
    };
  }, [profileId]);

  const emailConnected = integrations.some(
    (i) => i.channel === "email" && i.is_enabled && i.connection_status === "connected"
  );
  const waConnected = integrations.some(
    (i) => i.channel === "whatsapp" && i.is_enabled && i.connection_status === "connected"
  );
  const mapsConfigured = integrations.some(
    (i) => i.channel === "maps" && i.is_enabled
  );

  const insights = useMemo(() => {
    const contacts = metrics?.total_contacts ?? 0;
    const workflows = metrics?.active_workflows ?? 0;
    const runs = metrics?.workflow_runs ?? 0;
    return [
      {
        pill: "Profile CRM",
        tag: "ISOLATED",
        headline: `${contacts.toLocaleString()} workspace-isolated contact(s) ready for segmented outreach`,
        href: `/p/${profileId}/contacts`,
      },
      {
        pill: "Places Radar",
        tag: "LEAD GEN",
        headline: "Discover categorized local businesses with address, phone, website & map pins",
        href: `/p/${profileId}/places`,
      },
      {
        pill: "Workflow Engine",
        tag: "STATEFUL",
        headline: `${workflows} active automation(s) with ${runs} total persistent execution run(s)`,
        href: `/p/${profileId}/automations`,
      },
    ];
  }, [metrics, profileId]);

  const dispatchTabs: SwipeTabItem[] = useMemo(
    () => [
      {
        id: "all",
        title: `All (${messages.length})`,
        content: <DispatchRows list={messages} />,
      },
      {
        id: "email",
        title: "Email",
        icon: Mail,
        content: (
          <DispatchRows list={messages.filter((m) => m.channel === "email")} />
        ),
      },
      {
        id: "whatsapp",
        title: "WhatsApp",
        icon: MessageSquare,
        content: (
          <DispatchRows
            list={messages.filter((m) => m.channel === "whatsapp")}
          />
        ),
      },
    ],
    [messages]
  );

  const activeInsight = insights[insightIndex % insights.length];
  const totalSent = (metrics?.emails_sent ?? 0) + (metrics?.whatsapp_sent ?? 0);
  const totalAttempts = (metrics?.successful_messages ?? 0) + (metrics?.failed_messages ?? 0);
  const deliveryRatePct =
    totalAttempts > 0
      ? ((metrics?.successful_messages ?? 0) / totalAttempts) * 100
      : 100;

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-4">
        {/* Header Strip */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-1">
          <div>
            <div className="flex items-center gap-2.5">
              <h1 className="font-serif text-2xl sm:text-[26px] font-bold tracking-tight text-foreground">
                {profile?.name || "Profile Workspace"}
              </h1>
              {profile && (
                <Badge
                  variant={
                    profile.status === "active"
                      ? "success"
                      : profile.status === "archived"
                      ? "risk"
                      : "warning"
                  }
                  className="capitalize text-[10.5px]"
                >
                  {profile.status}
                </Badge>
              )}
            </div>
            <p className="text-xs text-muted-foreground mt-0.5">
              {profile?.description ||
                "Isolated multi-channel workspace for email, WhatsApp, CRM, and workflows."}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              className="rounded-full gap-1.5 text-xs"
              render={<Link href={`/p/${profileId}/contacts`} />}
              nativeButton={false}
            >
              <Users className="h-3.5 w-3.5 text-primary" />
              Contacts
            </Button>
            <Button
              variant="outline"
              size="sm"
              className="rounded-full gap-1.5 text-xs"
              render={<Link href={`/p/${profileId}/places`} />}
              nativeButton={false}
            >
              <MapPin className="h-3.5 w-3.5 text-[#10B981]" />
              Places &amp; Maps
            </Button>
            <Button
              variant="outline"
              size="sm"
              className="rounded-full gap-1.5 text-xs"
              render={<Link href={`/p/${profileId}/automations`} />}
              nativeButton={false}
            >
              <GitBranch className="h-3.5 w-3.5 text-[#B45309] dark:text-[#FBBF24]" />
              Workflows
            </Button>
            <Button
              size="sm"
              className="rounded-full gap-1.5 text-xs"
              render={<Link href={`/p/${profileId}/campaigns`} />}
              nativeButton={false}
            >
              <Send className="h-3.5 w-3.5" />
              New Campaign
            </Button>
          </div>
        </div>

        {/* Row 1: 3-Column Bento Grid */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          {/* Card 1: Spotlight Workspace Insights */}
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
              <Badge variant="info" className="font-mono text-[10px]">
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

          {/* Card 2: Profile Message Velocity */}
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
                  Outbound Activity (14d)
                </span>
                <Link
                  href={`/p/${profileId}/analytics`}
                  className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                  title="Full Analytics"
                >
                  <ArrowUpRight className="h-4 w-4" />
                </Link>
              </div>

              <div className="flex items-baseline gap-2.5">
                <span className="text-3xl font-extrabold tracking-tight text-foreground tabular-nums">
                  {totalSent.toLocaleString()}
                </span>
                <Badge variant="success" className="text-[10.5px] font-mono">
                  {metrics?.campaigns_total ?? 0} campaigns
                </Badge>
              </div>

              <div className="flex flex-wrap items-center gap-1.5">
                <span className="rounded-full border border-border bg-secondary px-2.5 py-0.5 font-mono text-[11px] text-secondary-foreground">
                  {metrics?.emails_sent ?? 0} email
                </span>
                <span className="rounded-full border border-border bg-secondary px-2.5 py-0.5 font-mono text-[11px] text-secondary-foreground">
                  {metrics?.whatsapp_sent ?? 0} WhatsApp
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

          {/* Card 3: Delivery Ratio Gauge */}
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
                  Delivery &amp; Read Rate
                </span>
                <div className="flex items-center gap-2 mt-1">
                  <span className="text-2xl font-extrabold tracking-tight text-foreground tabular-nums">
                    {metrics?.workflow_runs ?? 0} Runs
                  </span>
                  <Badge variant="info" className="font-mono text-[10px]">
                    {metrics?.pending_jobs ?? 0} pending
                  </Badge>
                </div>
              </div>
              <Link
                href={`/p/${profileId}/jobs`}
                className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                title="View Jobs"
              >
                <ArrowUpRight className="h-4 w-4" />
              </Link>
            </div>

            <DeliveryGaugeChart value={deliveryRatePct} label="Dispatch Health" />

            <div className="flex items-center justify-center gap-3 pt-1">
              <span className="inline-flex items-center gap-1.5 rounded-full bg-secondary px-2.5 py-1 font-mono text-[10.5px] text-secondary-foreground">
                <span className="h-2 w-2 rounded-full bg-[#2563EB] dark:bg-[#60A5FA]" />
                Delivered: {metrics?.delivered_messages ?? 0}
              </span>
              <span className="inline-flex items-center gap-1.5 rounded-full bg-secondary px-2.5 py-1 font-mono text-[10.5px] text-secondary-foreground">
                <span className="h-2 w-2 rounded-full bg-[#10B981]" />
                Read: {metrics?.read_messages ?? 0}
              </span>
            </div>
          </motion.div>
        </div>

        {/* Row 2: Recent Messages (2 Cols) + Delivery Funnel (1 Col) */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <div className="lg:col-span-2 rounded-[24px] border border-border bg-card p-5 flex flex-col justify-between shadow-bento">
            <div className="flex flex-wrap items-center justify-between gap-3 pb-3">
              <div>
                <h2 className="text-base font-bold text-foreground">
                  Recent Dispatches
                </h2>
                <p className="text-xs text-muted-foreground mt-0.5">
                  Latest outbound and inbound communication for this profile
                </p>
              </div>
              <Link
                href={`/p/${profileId}/messages`}
                className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                title="Message History"
              >
                <ArrowUpRight className="h-4 w-4" />
              </Link>
            </div>

            <SmoothTab
              items={dispatchTabs}
              value={msgFilter}
              onValueChange={(v) =>
                setMsgFilter(v as "all" | "email" | "whatsapp")
              }
              label="Filter recent dispatches by channel"
              activeColor="bg-[#2563EB] dark:bg-[#60A5FA]"
              activeTextColor="text-white dark:text-[#0D0E11]"
              className="max-w-none"
            />
          </div>

          <div className="rounded-[24px] border border-border bg-card p-5 flex flex-col justify-between shadow-bento">
            <div>
              <div className="flex items-center justify-between">
                <span className="text-base font-bold text-foreground">Delivery Funnel</span>
                <Link
                  href={`/p/${profileId}/analytics`}
                  className="h-8 w-8 rounded-xl border border-border bg-secondary/70 hover:bg-secondary flex items-center justify-center text-muted-foreground hover:text-foreground transition-all active:scale-95"
                >
                  <ArrowUpRight className="h-4 w-4" />
                </Link>
              </div>
              <p className="text-xs text-muted-foreground mt-0.5">
                Provider-reported sent → delivered → read
              </p>
            </div>

            <div className="my-2">
              <DeliveryFunnelChart
                stages={[
                  {
                    label: "Sent / Accepted",
                    value: metrics?.successful_messages ?? 0,
                    displayValue: String(metrics?.successful_messages ?? 0),
                  },
                  {
                    label: "Delivered",
                    value: metrics?.delivered_messages ?? 0,
                    displayValue: String(metrics?.delivered_messages ?? 0),
                  },
                  {
                    label: "Read",
                    value: metrics?.read_messages ?? 0,
                    displayValue: String(metrics?.read_messages ?? 0),
                  },
                ]}
              />
            </div>
          </div>
        </div>

        {/* Row 3: Channel Connections & Workspace Telemetry */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <div className="lg:col-span-2 rounded-[24px] border border-border bg-card p-5 shadow-bento space-y-3">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-sm font-bold text-foreground">
                  Channel Integrations &amp; Active Campaigns
                </h3>
                <p className="text-xs text-muted-foreground">
                  Isolated credentials and live campaign dispatches
                </p>
              </div>
              <Button
                variant="ghost"
                size="sm"
                className="text-xs rounded-full"
                render={<Link href={`/p/${profileId}/campaigns`} />}
                nativeButton={false}
              >
                Campaigns →
              </Button>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              <Link
                href={`/p/${profileId}/integrations/email`}
                className="rounded-2xl border border-border bg-secondary/50 hover:bg-secondary/85 p-3.5 transition-colors flex items-center justify-between gap-2"
              >
                <div className="min-w-0">
                  <div className="text-xs font-semibold flex items-center gap-1.5">
                    <Mail className="h-3.5 w-3.5 text-primary" />
                    Email
                  </div>
                  <div className="text-[11px] font-mono text-muted-foreground mt-0.5">
                    {emailConnected ? "Connected" : "Setup needed"}
                  </div>
                </div>
                <Badge variant={emailConnected ? "success" : "secondary"} className="text-[10px]">
                  {emailConnected ? "ON" : "OFF"}
                </Badge>
              </Link>

              <Link
                href={`/p/${profileId}/integrations/whatsapp`}
                className="rounded-2xl border border-border bg-secondary/50 hover:bg-secondary/85 p-3.5 transition-colors flex items-center justify-between gap-2"
              >
                <div className="min-w-0">
                  <div className="text-xs font-semibold flex items-center gap-1.5">
                    <MessageSquare className="h-3.5 w-3.5 text-[#10B981]" />
                    WhatsApp
                  </div>
                  <div className="text-[11px] font-mono text-muted-foreground mt-0.5">
                    {waConnected ? "Connected" : "Setup needed"}
                  </div>
                </div>
                <Badge variant={waConnected ? "success" : "secondary"} className="text-[10px]">
                  {waConnected ? "ON" : "OFF"}
                </Badge>
              </Link>

              <Link
                href={`/p/${profileId}/places`}
                className="rounded-2xl border border-border bg-secondary/50 hover:bg-secondary/85 p-3.5 transition-colors flex items-center justify-between gap-2"
              >
                <div className="min-w-0">
                  <div className="text-xs font-semibold flex items-center gap-1.5">
                    <MapPin className="h-3.5 w-3.5 text-[#B45309] dark:text-[#FBBF24]" />
                    Maps &amp; Places
                  </div>
                  <div className="text-[11px] font-mono text-muted-foreground mt-0.5">
                    {mapsConfigured ? "Key Configured" : "OSM + Radar Ready"}
                  </div>
                </div>
                <Badge variant="info" className="text-[10px]">
                  OPEN
                </Badge>
              </Link>
            </div>

            {campaigns.length > 0 && (
              <div className="divide-y divide-border pt-1">
                {campaigns.slice(0, 3).map((c) => (
                  <div
                    key={c.id}
                    className="py-2 flex items-center justify-between text-xs"
                  >
                    <div>
                      <span className="font-semibold text-foreground">{c.name}</span>
                      <span className="ml-2 font-mono text-muted-foreground capitalize">
                        {c.channel} · {c.sent_count}/{c.total_recipients}
                      </span>
                    </div>
                    <Badge variant="info" className="capitalize text-[10px]">
                      {c.status}
                    </Badge>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="rounded-[24px] border border-border bg-card p-5 shadow-bento space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-sm font-bold text-foreground flex items-center gap-2">
                <Settings className="h-4 w-4 text-primary" />
                Workspace Telemetry
              </span>
              <span className="font-mono text-[10.5px] text-muted-foreground">
                {profile?.timezone || "UTC"}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2 text-[11px] font-mono">
              <div className="rounded-xl bg-secondary/60 px-2.5 py-2">
                <div className="text-muted-foreground">Contacts</div>
                <div className="font-semibold text-foreground mt-0.5">
                  {metrics?.total_contacts ?? 0}
                </div>
              </div>
              <div className="rounded-xl bg-secondary/60 px-2.5 py-2">
                <div className="text-muted-foreground">Campaigns</div>
                <div className="font-semibold text-foreground mt-0.5">
                  {metrics?.campaigns_total ?? 0}
                </div>
              </div>
              <div className="rounded-xl bg-secondary/60 px-2.5 py-2">
                <div className="text-muted-foreground">Workflows</div>
                <div className="font-semibold text-foreground mt-0.5">
                  {metrics?.active_workflows ?? 0} active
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
                render={<Link href={`/p/${profileId}/places`} />}
                nativeButton={false}
              >
                Places Discovery
              </Button>
              <Button
                variant="outline"
                size="sm"
                className="flex-1 rounded-xl text-xs h-8"
                render={<Link href={`/p/${profileId}/settings`} />}
                nativeButton={false}
              >
                Profile Keys
              </Button>
            </div>
          </div>
        </div>
      </div>
    </AppShell>
  );
}
