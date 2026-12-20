"use client";

import React, { Suspense, use, useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";
import { AppShell } from "@/components/app-shell";
import { api, ApiClientError } from "@/lib/api";
import type {
  Campaign,
  CampaignPreflight,
  ContactList,
  ContactTag,
  EmailTemplate,
  WhatsAppTemplate,
} from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Pause, Play, Plus, Send, ShieldCheck, XCircle } from "lucide-react";

function CampaignsInner({
  profileId,
  initialChannel,
}: {
  profileId: string;
  initialChannel: "email" | "whatsapp";
}) {
  const [campaigns, setCampaigns] = useState<Campaign[]>([]);
  const [lists, setLists] = useState<ContactList[]>([]);
  const [tags, setTags] = useState<ContactTag[]>([]);
  const [emailTpls, setEmailTpls] = useState<EmailTemplate[]>([]);
  const [waTpls, setWaTpls] = useState<WhatsAppTemplate[]>([]);

  const [name, setName] = useState("");
  const [channel, setChannel] = useState<"email" | "whatsapp">(initialChannel);
  const [listId, setListId] = useState("");
  const [tagId, setTagId] = useState("");
  const [emailTemplateId, setEmailTemplateId] = useState("");
  const [waTemplateId, setWaTemplateId] = useState("");
  const [subjectOverride, setSubjectOverride] = useState("");
  const [textOverride, setTextOverride] = useState("");
  const [scheduledAt, setScheduledAt] = useState("");

  const [preflight, setPreflight] = useState<CampaignPreflight | null>(null);
  const [testTo, setTestTo] = useState("");
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = async () => {
    const [c, l, t, tpl] = await Promise.all([
      api.listCampaigns(profileId).catch(() => []),
      api.listContactLists(profileId).catch(() => []),
      api.listTags(profileId).catch(() => []),
      api.listTemplates(profileId).catch(() => ({ email_templates: [], whatsapp_templates: [] })),
    ]);
    setCampaigns(c);
    setLists(l);
    setTags(t);
    setEmailTpls(tpl.email_templates);
    setWaTpls(tpl.whatsapp_templates);
  };

  useEffect(() => {
    let active = true;
    Promise.all([
      api.listCampaigns(profileId).catch(() => []),
      api.listContactLists(profileId).catch(() => []),
      api.listTags(profileId).catch(() => []),
      api.listTemplates(profileId).catch(() => ({ email_templates: [], whatsapp_templates: [] })),
    ]).then(([c, l, t, tpl]) => {
      if (!active) return;
      setCampaigns(c);
      setLists(l);
      setTags(t);
      setEmailTpls(tpl.email_templates);
      setWaTpls(tpl.whatsapp_templates);
    });
    return () => {
      active = false;
    };
  }, [profileId]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      const created = await api.createCampaign(profileId, {
        name,
        channel,
        list_id: listId || undefined,
        tag_id: tagId || undefined,
        email_template_id: channel === "email" && emailTemplateId ? emailTemplateId : undefined,
        whatsapp_template_id: channel === "whatsapp" && waTemplateId ? waTemplateId : undefined,
        subject_override: subjectOverride || undefined,
        text_body_override: textOverride || undefined,
        scheduled_at: scheduledAt ? new Date(scheduledAt).toISOString() : undefined,
      });
      setName("");
      setMsg(`Campaign "${created.name}" created.`);
      await load();
      const pf = await api.preflightCampaign(profileId, created.id);
      setPreflight(pf);
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to create campaign");
    }
  };

  const openPreflight = async (campaignId: string) => {
    const pf = await api.preflightCampaign(profileId, campaignId);
    setPreflight(pf);
  };

  const confirmStart = async () => {
    if (!preflight) return;
    setMsg(null);
    setErr(null);
    try {
      await api.startCampaign(profileId, preflight.campaign_id);
      setPreflight(null);
      setMsg("Campaign queued into background worker pipeline.");
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to start campaign");
    }
  };

  const sendTestCampaign = async () => {
    if (!preflight || !testTo) return;
    try {
      await api.testCampaign(profileId, preflight.campaign_id, testTo);
      setMsg(`Test campaign message queued to ${testTo}.`);
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Test send failed");
    }
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Campaigns</h1>
          <p className="text-sm text-muted-foreground">
            Create, validate, schedule, and monitor asynchronous email and WhatsApp campaigns.
          </p>
        </div>

        {msg && (
          <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-sm text-emerald-700 dark:text-emerald-300">
            {msg}
          </div>
        )}
        {err && (
          <div className="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-sm text-rose-600">
            {err}
          </div>
        )}

        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">New Campaign</CardTitle>
              <CardDescription>
                Pre-flight checks verify consent, suppression rules, and provider health before dispatch.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form onSubmit={handleCreate} className="space-y-3">
                <div className="space-y-1">
                  <Label>Campaign Name</Label>
                  <Input value={name} onChange={(e) => setName(e.target.value)} required placeholder="Q4 Product Update" />
                </div>
                <div className="grid grid-cols-2 gap-3">
                  <div className="space-y-1">
                    <Label>Channel</Label>
                    <select
                      className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                      value={channel}
                      onChange={(e) => setChannel(e.target.value as "email" | "whatsapp")}
                    >
                      <option value="email">Email</option>
                      <option value="whatsapp">WhatsApp</option>
                    </select>
                  </div>
                  <div className="space-y-1">
                    <Label>Schedule (optional)</Label>
                    <Input type="datetime-local" value={scheduledAt} onChange={(e) => setScheduledAt(e.target.value)} />
                  </div>
                </div>
                <div className="grid grid-cols-2 gap-3">
                  <div className="space-y-1">
                    <Label>Contact List</Label>
                    <select
                      className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                      value={listId}
                      onChange={(e) => setListId(e.target.value)}
                    >
                      <option value="">All Contacts</option>
                      {lists.map((l) => (
                        <option key={l.id} value={l.id}>{l.name}</option>
                      ))}
                    </select>
                  </div>
                  <div className="space-y-1">
                    <Label>Filter Tag</Label>
                    <select
                      className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                      value={tagId}
                      onChange={(e) => setTagId(e.target.value)}
                    >
                      <option value="">Any Tag</option>
                      {tags.map((t) => (
                        <option key={t.id} value={t.id}>{t.name}</option>
                      ))}
                    </select>
                  </div>
                </div>

                {channel === "email" ? (
                  <>
                    <div className="space-y-1">
                      <Label>Email Template</Label>
                      <select
                        className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                        value={emailTemplateId}
                        onChange={(e) => setEmailTemplateId(e.target.value)}
                      >
                        <option value="">Custom Override Below</option>
                        {emailTpls.map((t) => (
                          <option key={t.id} value={t.id}>{t.name}</option>
                        ))}
                      </select>
                    </div>
                    {!emailTemplateId && (
                      <>
                        <div className="space-y-1">
                          <Label>Subject</Label>
                          <Input value={subjectOverride} onChange={(e) => setSubjectOverride(e.target.value)} placeholder="Hello {{name}}" />
                        </div>
                        <div className="space-y-1">
                          <Label>Message Body</Label>
                          <Textarea rows={3} value={textOverride} onChange={(e) => setTextOverride(e.target.value)} />
                        </div>
                      </>
                    )}
                  </>
                ) : (
                  <div className="space-y-1">
                    <Label>Approved WhatsApp Template</Label>
                    <select
                      className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                      value={waTemplateId}
                      onChange={(e) => setWaTemplateId(e.target.value)}
                      required
                    >
                      <option value="">Select template…</option>
                      {waTpls.map((t) => (
                        <option key={t.id} value={t.id}>{t.name} ({t.language})</option>
                      ))}
                    </select>
                  </div>
                )}

                <Button type="submit" className="w-full">
                  <Plus className="mr-1.5 h-4 w-4" />
                  Create & Run Pre-Flight Check
                </Button>
              </form>
            </CardContent>
          </Card>

          <Card className="lg:col-span-2 border-border">
            <CardHeader>
              <CardTitle className="text-base">Campaign History ({campaigns.length})</CardTitle>
            </CardHeader>
            <CardContent className="divide-y divide-border">
              {campaigns.length === 0 ? (
                <p className="text-sm text-muted-foreground py-8 text-center">
                  No campaigns created in this profile yet.
                </p>
              ) : (
                campaigns.map((c) => (
                  <div key={c.id} className="py-3 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="font-medium text-sm">{c.name}</span>
                        <Badge variant="outline" className="uppercase text-[10px]">{c.channel}</Badge>
                        <Badge variant={c.status === "completed" ? "default" : "secondary"}>
                          {c.status}
                        </Badge>
                      </div>
                      <p className="text-xs text-muted-foreground font-mono mt-1">
                        Recipients: {c.total_recipients} · Sent: {c.sent_count} · Delivered: {c.delivered_count} · Failed: {c.failed_count} · Skipped: {c.skipped_count}
                      </p>
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {(c.status === "draft" || c.status === "scheduled") && (
                        <Button size="sm" onClick={() => void openPreflight(c.id)}>
                          <ShieldCheck className="mr-1 h-3.5 w-3.5" />
                          Validate & Launch
                        </Button>
                      )}
                      {c.status === "running" && (
                        <Button size="sm" variant="outline" onClick={() => void api.pauseCampaign(profileId, c.id).then(load)}>
                          <Pause className="mr-1 h-3.5 w-3.5" />
                          Pause
                        </Button>
                      )}
                      {c.status === "paused" && (
                        <Button size="sm" variant="outline" onClick={() => void api.resumeCampaign(profileId, c.id).then(load)}>
                          <Play className="mr-1 h-3.5 w-3.5" />
                          Resume
                        </Button>
                      )}
                      {(c.status === "running" || c.status === "paused" || c.status === "scheduled") && (
                        <Button size="sm" variant="ghost" className="text-rose-600" onClick={() => void api.cancelCampaign(profileId, c.id).then(load)}>
                          <XCircle className="mr-1 h-3.5 w-3.5" />
                          Cancel
                        </Button>
                      )}
                    </div>
                  </div>
                ))
              )}
            </CardContent>
          </Card>
        </div>
      </div>

      {/* Campaign Safety Confirmation Dialog */}
      <Dialog open={Boolean(preflight)} onOpenChange={() => setPreflight(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Campaign Pre-Flight Safety Check</DialogTitle>
            <DialogDescription>
              Review eligible recipients, consent filtering, and provider health before enqueueing jobs.
            </DialogDescription>
          </DialogHeader>
          {preflight && (
            <div className="space-y-4 text-sm">
              <div className="grid grid-cols-3 gap-2 text-center">
                <div className="rounded-lg border border-border p-2.5">
                  <p className="text-xs text-muted-foreground">Matched</p>
                  <p className="text-lg font-mono font-semibold">{preflight.total_matched}</p>
                </div>
                <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/5 p-2.5">
                  <p className="text-xs text-muted-foreground">Eligible</p>
                  <p className="text-lg font-mono font-semibold text-emerald-600">
                    {preflight.eligible_count}
                  </p>
                </div>
                <div className="rounded-lg border border-border p-2.5">
                  <p className="text-xs text-muted-foreground">Skipped</p>
                  <p className="text-lg font-mono font-semibold">{preflight.skipped_count}</p>
                </div>
              </div>

              {preflight.issues.length > 0 && (
                <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 p-3 text-xs text-rose-600 space-y-1">
                  {preflight.issues.map((issue) => (
                    <p key={issue}>• {issue}</p>
                  ))}
                </div>
              )}

              <div className="flex gap-2">
                <Input
                  placeholder="Test recipient (email or +phone)"
                  value={testTo}
                  onChange={(e) => setTestTo(e.target.value)}
                />
                <Button type="button" variant="outline" onClick={() => void sendTestCampaign()}>
                  <Send className="mr-1.5 h-3.5 w-3.5" />
                  Test
                </Button>
              </div>

              <div className="flex justify-end gap-2">
                <Button variant="outline" onClick={() => setPreflight(null)}>
                  Cancel
                </Button>
                <Button
                  disabled={
                    !preflight.provider_connected ||
                    !preflight.template_valid ||
                    preflight.eligible_count === 0
                  }
                  onClick={() => void confirmStart()}
                >
                  Confirm & Enqueue {preflight.eligible_count} Job(s)
                </Button>
              </div>
            </div>
          )}
        </DialogContent>
      </Dialog>
    </AppShell>
  );
}

function CampaignsWithParams({ profileId }: { profileId: string }) {
  const sp = useSearchParams();
  const initialChannel = sp.get("channel") === "whatsapp" ? "whatsapp" : "email";
  return <CampaignsInner key={initialChannel} profileId={profileId} initialChannel={initialChannel} />;
}

export default function CampaignsPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  return (
    <Suspense fallback={<div className="p-6 text-sm text-muted-foreground">Loading campaigns…</div>}>
      <CampaignsWithParams profileId={profileId} />
    </Suspense>
  );
}
