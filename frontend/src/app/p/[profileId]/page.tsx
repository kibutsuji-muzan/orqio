"use client";

import React, { use, useEffect, useState } from "react";
import Link from "next/link";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type {
  Campaign,
  Integration,
  MessageRecord,
  Profile,
  ProfileMetrics,
} from "@/lib/types";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DeliveryFunnelChart,
  MessageActivityAreaChart,
} from "@/components/analytics-charts";
import {
  GitBranch,
  Mail,
  MessageSquare,
  Send,
  Users,
} from "lucide-react";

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

  useEffect(() => {
    Promise.all([
      api.getProfile(profileId).catch(() => null),
      api.profileMetrics(profileId, 14).catch(() => null),
      api.getEmailIntegrations(profileId).catch(() => []),
      api.getWhatsAppIntegration(profileId).catch(() => []),
      api.profileMessages(profileId).catch(() => []),
      api.listCampaigns(profileId).catch(() => []),
    ]).then(([p, m, emailI, waI, msgs, camps]) => {
      setProfile(p);
      setMetrics(m);
      setIntegrations([...emailI, ...waI]);
      setMessages(msgs.slice(0, 8));
      setCampaigns(camps.filter((c) => c.status === "scheduled" || c.status === "running"));
    });
  }, [profileId]);

  const emailConnected = integrations.some(
    (i) => i.channel === "email" && i.is_enabled && i.connection_status === "connected"
  );
  const waConnected = integrations.some(
    (i) => i.channel === "whatsapp" && i.is_enabled && i.connection_status === "connected"
  );

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <div className="flex items-center gap-2.5">
              <h1 className="text-2xl font-semibold tracking-tight">
                {profile?.name || "Workspace"}
              </h1>
              {profile && (
                <Badge variant={profile.status === "active" ? "default" : "secondary"}>
                  {profile.status}
                </Badge>
              )}
            </div>
            <p className="text-sm text-muted-foreground">
              {profile?.description || "Isolated communication automation workspace."}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/contacts`} />} nativeButton={false}>
              <Users className="mr-1.5 h-4 w-4" />
              Contacts
            </Button>
            <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/automations`} />} nativeButton={false}>
              <GitBranch className="mr-1.5 h-4 w-4" />
              Workflows
            </Button>
            <Button size="sm" render={<Link href={`/p/${profileId}/campaigns`} />} nativeButton={false}>
              <Send className="mr-1.5 h-4 w-4" />
              New Campaign
            </Button>
          </div>
        </div>

        {/* Integration Health Banner */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <Card className="border-border">
            <CardContent className="p-4 flex items-center justify-between">
              <div className="flex items-center gap-3">
                <div className="h-9 w-9 rounded-lg bg-primary/10 text-primary flex items-center justify-center">
                  <Mail className="h-4 w-4" />
                </div>
                <div>
                  <p className="text-sm font-medium">Email Provider</p>
                  <p className="text-xs text-muted-foreground">
                    {emailConnected ? "Connected and ready to send" : "Not connected yet"}
                  </p>
                </div>
              </div>
              <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/integrations/email`} />} nativeButton={false}>
                {emailConnected ? "Manage" : "Connect"}
              </Button>
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardContent className="p-4 flex items-center justify-between">
              <div className="flex items-center gap-3">
                <div className="h-9 w-9 rounded-lg bg-sky-500/10 text-sky-500 flex items-center justify-center">
                  <MessageSquare className="h-4 w-4" />
                </div>
                <div>
                  <p className="text-sm font-medium">WhatsApp Cloud API</p>
                  <p className="text-xs text-muted-foreground">
                    {waConnected ? "Connected to Meta Graph API" : "Not configured yet"}
                  </p>
                </div>
              </div>
              <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/integrations/whatsapp`} />} nativeButton={false}>
                {waConnected ? "Manage" : "Configure"}
              </Button>
            </CardContent>
          </Card>
        </div>

        {/* Profile Metrics */}
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
          {[
            { label: "Contacts", val: metrics?.total_contacts ?? 0 },
            { label: "Emails Sent", val: metrics?.emails_sent ?? 0 },
            { label: "WhatsApp Sent", val: metrics?.whatsapp_sent ?? 0 },
            { label: "Pending Jobs", val: metrics?.pending_jobs ?? 0 },
            { label: "Delivered", val: metrics?.delivered_messages ?? 0 },
            { label: "Read", val: metrics?.read_messages ?? 0 },
            { label: "Failed", val: metrics?.failed_messages ?? 0 },
            { label: "Workflow Runs", val: metrics?.workflow_runs ?? 0 },
          ].map((k) => (
            <Card key={k.label} className="border-border">
              <CardContent className="p-4">
                <p className="text-xs text-muted-foreground">{k.label}</p>
                <p className="text-2xl font-semibold font-mono tabular-nums mt-1">{k.val}</p>
              </CardContent>
            </Card>
          ))}
        </div>

        {/* Charts */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <Card className="lg:col-span-2 border-border">
            <CardHeader>
              <CardTitle className="text-base">Profile Message Activity (14d)</CardTitle>
              <CardDescription>Email & WhatsApp outbound dispatches for this profile.</CardDescription>
            </CardHeader>
            <CardContent>
              <MessageActivityAreaChart data={metrics?.time_series ?? []} />
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Delivery Funnel</CardTitle>
              <CardDescription>Provider-reported sent → delivered → read.</CardDescription>
            </CardHeader>
            <CardContent>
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
            </CardContent>
          </Card>
        </div>

        {/* Recent Activity & Upcoming Campaigns */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <Card className="border-border">
            <CardHeader className="flex flex-row items-center justify-between">
              <div>
                <CardTitle className="text-base">Recent Messages</CardTitle>
                <CardDescription>Latest outbound and inbound communication.</CardDescription>
              </div>
              <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/messages`} />} nativeButton={false}>
                View All
              </Button>
            </CardHeader>
            <CardContent className="divide-y divide-border">
              {messages.length === 0 ? (
                <p className="text-sm text-muted-foreground py-6 text-center">
                  No messages sent from this profile yet.
                </p>
              ) : (
                messages.map((m) => (
                  <div key={m.id} className="py-2.5 flex items-center justify-between text-xs gap-3">
                    <div className="min-w-0">
                      <span className="font-medium uppercase text-[10px] mr-2 text-muted-foreground">
                        {m.channel}
                      </span>
                      <span className="font-mono">{m.to_address}</span>
                      {m.subject && (
                        <p className="text-muted-foreground truncate mt-0.5">{m.subject}</p>
                      )}
                    </div>
                    <Badge variant={m.status === "failed" ? "destructive" : "outline"}>
                      {m.status}
                    </Badge>
                  </div>
                ))
              )}
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader className="flex flex-row items-center justify-between">
              <div>
                <CardTitle className="text-base">Active & Scheduled Campaigns</CardTitle>
                <CardDescription>Campaigns queued for this profile.</CardDescription>
              </div>
              <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/campaigns`} />} nativeButton={false}>
                Manage
              </Button>
            </CardHeader>
            <CardContent className="divide-y divide-border">
              {campaigns.length === 0 ? (
                <p className="text-sm text-muted-foreground py-6 text-center">
                  No active or scheduled campaigns.
                </p>
              ) : (
                campaigns.map((c) => (
                  <div key={c.id} className="py-2.5 flex items-center justify-between text-xs">
                    <div>
                      <p className="font-medium text-sm">{c.name}</p>
                      <p className="text-muted-foreground capitalize">
                        {c.channel} · {c.sent_count}/{c.total_recipients} sent
                      </p>
                    </div>
                    <Badge>{c.status}</Badge>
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
