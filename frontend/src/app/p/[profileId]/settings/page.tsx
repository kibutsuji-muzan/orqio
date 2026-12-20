"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { useApp } from "@/components/providers";
import { api, ApiClientError } from "@/lib/api";
import type { Profile, ProfileMember, ProfileSettings, UserSummary } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
import { Save } from "lucide-react";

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

  const [newMemberUserId, setNewMemberUserId] = useState("");
  const [newMemberRole, setNewMemberRole] = useState("operator");

  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = async () => {
    const [p, s, m] = await Promise.all([
      api.getProfile(profileId).catch(() => null),
      api.getProfileSettings(profileId).catch(() => null),
      api.listMembers(profileId).catch(() => []),
    ]);
    setProfile(p);
    setSettings(s);
    setMembers(m);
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
    ]).then(([p, s, m]) => {
      if (!active) return;
      setProfile(p);
      setSettings(s);
      setMembers(m);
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
                    value={settings.max_concurrent_jobs}
                    onChange={(e) =>
                      setSettings({ ...settings, max_concurrent_jobs: Number(e.target.value) })
                    }
                  />
                </div>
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
