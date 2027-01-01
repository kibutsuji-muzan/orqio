"use client";

import React, { use, useEffect, useState } from "react";
import Link from "next/link";
import { AppShell } from "@/components/app-shell";
import { useApp } from "@/components/providers";
import { api, ApiClientError } from "@/lib/api";
import type { Integration, Profile, ProfileMember, ProfileSettings, UserSummary } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
import { KeyRound, Mail, MapPin, MessageSquare, Save } from "lucide-react";

export default function ProfileSettingsPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const { refreshProfiles, user } = useApp();
  const [profile, setProfile] = useState<Profile | null>(null);
  const [settings, setSettings] = useState<ProfileSettings | null>(null);
  const [members, setMembers] = useState<ProfileMember[]>([]);
  const [allUsers, setAllUsers] = useState<UserSummary[]>([]);
  const [mapsInteg, setMapsInteg] = useState<Integration | null>(null);
  const [placesApiKey, setPlacesApiKey] = useState("");
  const [mapsJsApiKey, setMapsJsApiKey] = useState("");
  const [savingKeys, setSavingKeys] = useState(false);

  const [newMemberUserId, setNewMemberUserId] = useState("");
  const [newMemberRole, setNewMemberRole] = useState("operator");

  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = async () => {
    const [p, s, m, mapsList] = await Promise.all([
      api.getProfile(profileId).catch(() => null),
      api.getProfileSettings(profileId).catch(() => null),
      api.listMembers(profileId).catch(() => []),
      api.getMapsIntegration(profileId).catch(() => []),
    ]);
    setProfile(p);
    setSettings(s);
    setMembers(m);
    const gm = mapsList.find((i) => i.provider === "google_maps") ?? null;
    setMapsInteg(gm);
    if (gm && typeof gm.config_json?.maps_js_api_key === "string") {
      setMapsJsApiKey(gm.config_json.maps_js_api_key);
    }
    if (user?.global_role === "super_admin" || user?.global_role === "admin") {
      api.listUsers().then(setAllUsers).catch(() => []);
    }
  };

  useEffect(() => {
    let active = true;
    Promise.all([
      api.getProfile(profileId).catch(() => null),
      api.getProfileSettings(profileId).catch(() => null),
      api.listMembers(profileId).catch(() => []),
      api.getMapsIntegration(profileId).catch(() => []),
    ]).then(([p, s, m, mapsList]) => {
      if (!active) return;
      setProfile(p);
      setSettings(s);
      setMembers(m);
      const gm = mapsList.find((i) => i.provider === "google_maps") ?? null;
      setMapsInteg(gm);
      if (gm && typeof gm.config_json?.maps_js_api_key === "string") {
        setMapsJsApiKey(gm.config_json.maps_js_api_key);
      }
    });
    if (user?.global_role === "super_admin" || user?.global_role === "admin") {
      api
        .listUsers()
        .then((u) => {
          if (active) setAllUsers(u);
        })
        .catch(() => {
          if (active) setAllUsers([]);
        });
    }
    return () => {
      active = false;
    };
  }, [profileId, user?.global_role]);

  const saveAll = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!profile || !settings) return;
    setMsg(null);
    setErr(null);
    if (
      settings.email_cooldown_min_seconds < 0 ||
      settings.email_cooldown_max_seconds < settings.email_cooldown_min_seconds ||
      settings.email_cooldown_max_seconds > 86400
    ) {
      setErr("Cooldown must satisfy 0 <= Min <= Max <= 86400 seconds.");
      return;
    }
    if (
      settings.email_batch_size < 0 ||
      settings.email_batch_size > 10000 ||
      settings.email_batch_pause_minutes < 0 ||
      settings.email_batch_pause_minutes > 1440
    ) {
      setErr("Batch size must be 0–10000 and batch pause must be 0–1440 minutes.");
      return;
    }
    if (settings.max_concurrent_jobs < 1 || settings.daily_email_limit < 1 || settings.daily_whatsapp_limit < 1) {
      setErr("Daily limits and max concurrent jobs must be at least 1.");
      return;
    }
    try {
      await api.updateProfile(profileId, {
        name: profile.name,
        description: profile.description,
        timezone: profile.timezone,
        status: profile.status,
      });
      await api.updateProfileSettings(profileId, {
        default_channel: settings.default_channel,
        default_email_provider: settings.default_email_provider,
        daily_email_limit: Number(settings.daily_email_limit),
        daily_whatsapp_limit: Number(settings.daily_whatsapp_limit),
        max_concurrent_jobs: Number(settings.max_concurrent_jobs),
        email_cooldown_min_seconds: Number(settings.email_cooldown_min_seconds),
        email_cooldown_max_seconds: Number(settings.email_cooldown_max_seconds),
        email_batch_size: Number(settings.email_batch_size),
        email_batch_pause_minutes: Number(settings.email_batch_pause_minutes),
      });
      await refreshProfiles();
      setMsg("Profile settings saved.");
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to update settings");
    }
  };

  const addMember = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newMemberUserId) return;
    await api.upsertMember(profileId, { user_id: newMemberUserId, role_name: newMemberRole });
    await load();
  };

  const saveMapsKeys = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingKeys(true);
    setMsg(null);
    setErr(null);
    try {
      const updated = await api.connectMapsIntegration(profileId, {
        places_api_key: placesApiKey.trim() || undefined,
        maps_js_api_key: mapsJsApiKey.trim(),
        is_enabled: true,
      });
      setMapsInteg(updated);
      setPlacesApiKey("");
      setMsg("Profile Maps & Places credentials saved encrypted.");
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to save Maps keys");
    } finally {
      setSavingKeys(false);
    }
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6 max-w-4xl">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Profile Settings</h1>
          <p className="text-sm text-muted-foreground">
            Configure profile identity, channel defaults, daily limits, and member permissions.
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

        {profile && settings && (
          <form onSubmit={saveAll} className="space-y-6">
            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Workspace Identity & Limits</CardTitle>
              </CardHeader>
              <CardContent className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="space-y-1.5">
                  <Label>Profile Name</Label>
                  <Input
                    value={profile.name}
                    onChange={(e) => setProfile({ ...profile, name: e.target.value })}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Timezone</Label>
                  <Input
                    value={profile.timezone}
                    onChange={(e) => setProfile({ ...profile, timezone: e.target.value })}
                  />
                </div>
                <div className="space-y-1.5 md:col-span-2">
                  <Label>Description</Label>
                  <Textarea
                    rows={2}
                    value={profile.description}
                    onChange={(e) => setProfile({ ...profile, description: e.target.value })}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Default Channel</Label>
                  <select
                    className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                    value={settings.default_channel}
                    onChange={(e) => setSettings({ ...settings, default_channel: e.target.value })}
                  >
                    <option value="email">Email</option>
                    <option value="whatsapp">WhatsApp</option>
                  </select>
                </div>
                <div className="space-y-1.5">
                  <Label>Default Email Provider</Label>
                  <select
                    className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                    value={settings.default_email_provider}
                    onChange={(e) =>
                      setSettings({ ...settings, default_email_provider: e.target.value })
                    }
                  >
                    <option value="gmail">Google Gmail API</option>
                    <option value="smtp">Generic SMTP</option>
                  </select>
                </div>
                <div className="space-y-1.5">
                  <Label>Daily Email Limit</Label>
                  <Input
                    type="number"
                    value={settings.daily_email_limit}
                    onChange={(e) =>
                      setSettings({ ...settings, daily_email_limit: Number(e.target.value) })
                    }
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Daily WhatsApp Limit</Label>
                  <Input
                    type="number"
                    value={settings.daily_whatsapp_limit}
                    onChange={(e) =>
                      setSettings({ ...settings, daily_whatsapp_limit: Number(e.target.value) })
                    }
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Max Concurrent Worker Jobs</Label>
                  <Input
                    type="number"
                    min={1}
                    value={settings.max_concurrent_jobs}
                    onChange={(e) =>
                      setSettings({ ...settings, max_concurrent_jobs: Number(e.target.value) })
                    }
                  />
                </div>
              </CardContent>
            </Card>

            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Email Cooldown &amp; Batch Pacing</CardTitle>
                <CardDescription>
                  Staggers campaign emails with randomized cooldown gaps and breaks between batches to protect sender reputation.
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                  <div className="space-y-1.5">
                    <Label>Min Cooldown Between Emails (sec)</Label>
                    <Input
                      type="number"
                      min={0}
                      max={86400}
                      value={settings.email_cooldown_min_seconds}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          email_cooldown_min_seconds: Math.max(0, Math.floor(Number(e.target.value) || 0)),
                        })
                      }
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Max Cooldown Between Emails (sec)</Label>
                    <Input
                      type="number"
                      min={0}
                      max={86400}
                      value={settings.email_cooldown_max_seconds}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          email_cooldown_max_seconds: Math.max(0, Math.floor(Number(e.target.value) || 0)),
                        })
                      }
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Batch Size (emails per batch, 0 = off)</Label>
                    <Input
                      type="number"
                      min={0}
                      max={10000}
                      value={settings.email_batch_size}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          email_batch_size: Math.max(0, Math.floor(Number(e.target.value) || 0)),
                        })
                      }
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Pause Between Batches (minutes)</Label>
                    <Input
                      type="number"
                      min={0}
                      max={1440}
                      value={settings.email_batch_pause_minutes}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          email_batch_pause_minutes: Math.max(0, Math.floor(Number(e.target.value) || 0)),
                        })
                      }
                    />
                  </div>
                </div>
                {(() => {
                  const minS = Math.max(0, Number(settings.email_cooldown_min_seconds) || 0);
                  const maxS = Math.max(minS, Number(settings.email_cooldown_max_seconds) || 0);
                  const avgS = (minS + maxS) / 2;
                  const batchN = Math.max(0, Number(settings.email_batch_size) || 0);
                  const pauseM = Math.max(0, Number(settings.email_batch_pause_minutes) || 0);
                  const sampleN = 100;
                  const breaks = batchN > 0 ? Math.floor((sampleN - 1) / batchN) : 0;
                  const estMins = Math.round(((sampleN - 1) * avgS + breaks * pauseM * 60) / 60);
                  return (
                    <div className="rounded-lg border border-border bg-muted/40 px-3 py-2 text-xs text-muted-foreground font-mono">
                      1 email every {minS}–{maxS}s
                      {batchN > 0 && pauseM > 0
                        ? ` · ${batchN}/batch with ${pauseM}m break`
                        : " · continuous (no batch break)"}
                      {` · 100 emails ≈ ${estMins >= 60 ? `${(estMins / 60).toFixed(1)}h` : `${estMins}m`}`}
                    </div>
                  );
                })()}
              </CardContent>
            </Card>

            <Button type="submit">
              <Save className="mr-1.5 h-4 w-4" />
              Save Profile Settings
            </Button>
          </form>
        )}

        <Card className="border-border">
          <CardHeader>
            <CardTitle className="text-base flex items-center gap-2">
              <KeyRound className="h-4 w-4 text-emerald-500" />
              Profile API Keys &amp; Channel Credentials
            </CardTitle>
            <CardDescription>
              Configure isolated API keys for this profile, or leave blank to inherit Global Settings defaults.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-5">
            <form onSubmit={saveMapsKeys} className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <Label>Google Places API Key (Profile Override)</Label>
                    {Boolean(mapsInteg?.config_json?.has_places_api_key) && (
                      <Badge variant="secondary" className="text-[10px]">
                        Encrypted Key Stored
                      </Badge>
                    )}
                  </div>
                  <Input
                    type="password"
                    value={placesApiKey}
                    onChange={(e) => setPlacesApiKey(e.target.value)}
                    placeholder={
                      mapsInteg?.config_json?.has_places_api_key
                        ? "Leave blank to keep existing encrypted key"
                        : "AIza... (or leave blank to use Global Settings)"
                    }
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Maps JS API Key (Optional Map Tiles)</Label>
                  <Input
                    value={mapsJsApiKey}
                    onChange={(e) => setMapsJsApiKey(e.target.value)}
                    placeholder="Optional HTTP-referrer restricted browser key"
                  />
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <Button type="submit" size="sm" disabled={savingKeys}>
                  <Save className="mr-1.5 h-3.5 w-3.5" />
                  {savingKeys ? "Saving…" : "Save Maps API Keys"}
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={async () => {
                    setMsg(null);
                    setErr(null);
                    try {
                      const res = await api.testMapsIntegration(profileId);
                      setMsg(res.message);
                    } catch (e) {
                      setErr(e instanceof ApiClientError ? e.message : "Test failed");
                    }
                  }}
                >
                  Test Places Connection
                </Button>
              </div>
            </form>

            <div className="flex flex-wrap items-center gap-2 border-t border-border pt-4">
              <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/integrations/email`} />} nativeButton={false}>
                <Mail className="mr-1.5 h-3.5 w-3.5" />
                Email OAuth &amp; SMTP Secrets
              </Button>
              <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/integrations/whatsapp`} />} nativeButton={false}>
                <MessageSquare className="mr-1.5 h-3.5 w-3.5" />
                WhatsApp App Secret &amp; Access Token
              </Button>
              <Button variant="outline" size="sm" render={<Link href={`/p/${profileId}/places`} />} nativeButton={false}>
                <MapPin className="mr-1.5 h-3.5 w-3.5" />
                Places &amp; Maps Workspace
              </Button>
            </div>
          </CardContent>
        </Card>

        <Card className="border-border">
          <CardHeader>
            <CardTitle className="text-base">Profile Members & Permissions</CardTitle>
            <CardDescription>
              Grant workspace-scoped roles (owner, admin, operator, viewer) to users.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            {allUsers.length > 0 && (
              <form onSubmit={addMember} className="flex flex-wrap gap-2">
                <select
                  className="h-9 rounded-md border border-input bg-background px-3 text-sm"
                  value={newMemberUserId}
                  onChange={(e) => setNewMemberUserId(e.target.value)}
                >
                  <option value="">Select user…</option>
                  {allUsers.map((u) => (
                    <option key={u.id} value={u.id}>
                      {u.full_name} ({u.email})
                    </option>
                  ))}
                </select>
                <select
                  className="h-9 rounded-md border border-input bg-background px-3 text-sm"
                  value={newMemberRole}
                  onChange={(e) => setNewMemberRole(e.target.value)}
                >
                  <option value="owner">Owner</option>
                  <option value="admin">Admin</option>
                  <option value="operator">Operator</option>
                  <option value="viewer">Viewer</option>
                </select>
                <Button type="submit" size="sm">Assign Member</Button>
              </form>
            )}
            <div className="divide-y divide-border">
              {members.map((m) => (
                <div key={m.id} className="py-2.5 flex items-center justify-between text-sm">
                  <div>
                    <p className="font-medium">{m.user_name}</p>
                    <p className="text-xs text-muted-foreground font-mono">{m.user_email}</p>
                  </div>
                  <div className="flex items-center gap-2">
                    <Badge variant="outline">{m.role_name}</Badge>
                    <Button
                      size="sm"
                      variant="ghost"
                      className="text-rose-600"
                      onClick={() => void api.removeMember(profileId, m.user_id).then(load)}
                    >
                      Remove
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </div>
    </AppShell>
  );
}
