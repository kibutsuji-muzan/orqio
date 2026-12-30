"use client";

import React, { useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api, ApiClientError } from "@/lib/api";
import type { BackupFile, SystemSettings } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Database, KeyRound, Save, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";

export default function GlobalSettingsPage() {
  const [settings, setSettings] = useState<SystemSettings | null>(null);
  const [backups, setBackups] = useState<BackupFile[]>([]);
  const [googleOAuthClientSecret, setGoogleOAuthClientSecret] = useState("");
  const [googlePlacesApiKey, setGooglePlacesApiKey] = useState("");
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const load = async () => {
    const [s, b] = await Promise.all([
      api.getSystemSettings().catch(() => null),
      api.listBackups().catch(() => []),
    ]);
    setSettings(s);
    setBackups(b);
  };

  useEffect(() => {
    let active = true;
    Promise.all([
      api.getSystemSettings().catch(() => null),
      api.listBackups().catch(() => []),
    ]).then(([s, b]) => {
      if (!active) return;
      setSettings(s);
      setBackups(b);
    });
    return () => {
      active = false;
    };
  }, []);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!settings) return;
    setSaving(true);
    setMsg(null);
    setErr(null);
    try {
      const providerSecrets: Record<string, string> = {};
      if (googleOAuthClientSecret.trim()) {
        providerSecrets.google_oauth_client_secret = googleOAuthClientSecret.trim();
      }
      if (googlePlacesApiKey.trim()) {
        providerSecrets.google_places_api_key = googlePlacesApiKey.trim();
      }

      const updated = await api.updateSystemSettings({
        app_name: settings.app_name,
        public_url: settings.public_url,
        default_timezone: settings.default_timezone,
        default_locale: settings.default_locale,
        default_email_provider: settings.default_email_provider,
        data_retention_days: Number(settings.data_retention_days),
        maintenance_mode: settings.maintenance_mode,
        auth_settings_json: settings.auth_settings_json,
        provider_config_json: settings.provider_config_json ?? {},
        provider_secrets: Object.keys(providerSecrets).length > 0 ? providerSecrets : undefined,
      });
      setSettings(updated);
      setGoogleOAuthClientSecret("");
      setGooglePlacesApiKey("");
      setMsg("Global settings and encrypted provider credentials saved.");
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to save settings");
    } finally {
      setSaving(false);
    }
  };

  const handleBackup = async () => {
    setMsg(null);
    setErr(null);
    try {
      const created = await api.triggerBackup();
      setMsg(`Database backup created: ${created.filename}`);
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Backup failed");
    }
  };

  return (
    <AppShell>
      <div className="space-y-6 max-w-4xl">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Global Settings</h1>
          <p className="text-sm text-muted-foreground">
            Server-wide defaults, authentication policy, retention, and PostgreSQL backups.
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

        {settings && (
          <form onSubmit={handleSave} className="space-y-6">
            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Instance Configuration</CardTitle>
                <CardDescription>
                  Global defaults never silently overwrite profile-specific configurations.
                </CardDescription>
              </CardHeader>
              <CardContent className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="space-y-1.5">
                  <Label>Application Name</Label>
                  <Input
                    value={settings.app_name}
                    onChange={(e) => setSettings({ ...settings, app_name: e.target.value })}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Public Application URL</Label>
                  <Input
                    value={settings.public_url}
                    onChange={(e) => setSettings({ ...settings, public_url: e.target.value })}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Default Timezone</Label>
                  <Input
                    value={settings.default_timezone}
                    onChange={(e) => setSettings({ ...settings, default_timezone: e.target.value })}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Default Locale</Label>
                  <Input
                    value={settings.default_locale}
                    onChange={(e) => setSettings({ ...settings, default_locale: e.target.value })}
                  />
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
                  <Label>Data Retention (Days)</Label>
                  <Input
                    type="number"
                    value={settings.data_retention_days}
                    onChange={(e) =>
                      setSettings({ ...settings, data_retention_days: Number(e.target.value) })
                    }
                  />
                </div>

                <div className="flex items-center justify-between rounded-lg border border-border p-3">
                  <div>
                    <p className="text-sm font-medium">Allow Self-Registration</p>
                    <p className="text-xs text-muted-foreground">
                      Allow new users to sign up after initial admin setup.
                    </p>
                  </div>
                  <Switch
                    checked={Boolean(settings.auth_settings_json?.allow_registration)}
                    onCheckedChange={(v) =>
                      setSettings({
                        ...settings,
                        auth_settings_json: {
                          ...settings.auth_settings_json,
                          allow_registration: v,
                        },
                      })
                    }
                  />
                </div>

                <div className="flex items-center justify-between rounded-lg border border-border p-3">
                  <div>
                    <p className="text-sm font-medium">Maintenance Mode</p>
                    <p className="text-xs text-muted-foreground">
                      Pause non-admin interactions during upgrades.
                    </p>
                  </div>
                  <Switch
                    checked={settings.maintenance_mode}
                    onCheckedChange={(v) => setSettings({ ...settings, maintenance_mode: v })}
                  />
                </div>
              </CardContent>
            </Card>

            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base flex items-center gap-2">
                  <KeyRound className="h-4 w-4 text-emerald-500" />
                  Provider API Keys &amp; OAuth Secrets
                </CardTitle>
                <CardDescription>
                  Enter API keys and OAuth secrets here instead of <code>.env</code>. Secrets are encrypted at rest with AES-256-GCM and never returned to the browser. Individual profiles can override these defaults.
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-5">
                <div className="space-y-3">
                  <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                    Google OAuth 2.0 (Gmail Default Credentials)
                  </p>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                    <div className="space-y-1.5">
                      <Label>Google OAuth Client ID</Label>
                      <Input
                        placeholder="1234567890-xxxx.apps.googleusercontent.com"
                        value={String(settings.provider_config_json?.google_oauth_client_id || "")}
                        onChange={(e) =>
                          setSettings({
                            ...settings,
                            provider_config_json: {
                              ...(settings.provider_config_json ?? {}),
                              google_oauth_client_id: e.target.value,
                            },
                          })
                        }
                      />
                    </div>
                    <div className="space-y-1.5">
                      <div className="flex items-center justify-between gap-2">
                        <Label>Google OAuth Client Secret</Label>
                        {settings.configured_secrets?.includes("google_oauth_client_secret") && (
                          <div className="flex items-center gap-1.5">
                            <Badge variant="secondary" className="text-[10px]">
                              Encrypted Secret Stored
                            </Badge>
                            <button
                              type="button"
                              onClick={async () => {
                                const updated = await api.updateSystemSettings({
                                  clear_secrets: ["google_oauth_client_secret"],
                                });
                                setSettings(updated);
                                setMsg("Cleared stored Google OAuth Client Secret.");
                              }}
                              className="text-[11px] text-rose-500 hover:underline inline-flex items-center gap-0.5"
                            >
                              <Trash2 className="h-3 w-3" />
                              Clear
                            </button>
                          </div>
                        )}
                      </div>
                      <Input
                        type="password"
                        value={googleOAuthClientSecret}
                        onChange={(e) => setGoogleOAuthClientSecret(e.target.value)}
                        placeholder={
                          settings.configured_secrets?.includes("google_oauth_client_secret")
                            ? "Leave blank to keep existing encrypted secret"
                            : "GOCSPX-..."
                        }
                      />
                    </div>
                    <div className="space-y-1.5 md:col-span-2">
                      <Label>Google OAuth Redirect URI</Label>
                      <Input
                        placeholder={
                          settings.default_google_oauth_redirect_uri ||
                          "http://localhost:8080/api/v1/integrations/email/google/callback"
                        }
                        value={String(settings.provider_config_json?.google_oauth_redirect_uri || "")}
                        onChange={(e) =>
                          setSettings({
                            ...settings,
                            provider_config_json: {
                              ...(settings.provider_config_json ?? {}),
                              google_oauth_redirect_uri: e.target.value,
                            },
                          })
                        }
                      />
                    </div>
                  </div>
                </div>

                <div className="space-y-3 border-t border-border pt-4">
                  <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                    Google Maps &amp; Places API (Default Credentials)
                  </p>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                    <div className="space-y-1.5">
                      <div className="flex items-center justify-between gap-2">
                        <Label>Google Places API Key (Server-side)</Label>
                        {settings.configured_secrets?.includes("google_places_api_key") && (
                          <div className="flex items-center gap-1.5">
                            <Badge variant="secondary" className="text-[10px]">
                              Encrypted Key Stored
                            </Badge>
                            <button
                              type="button"
                              onClick={async () => {
                                const updated = await api.updateSystemSettings({
                                  clear_secrets: ["google_places_api_key"],
                                });
                                setSettings(updated);
                                setMsg("Cleared stored Google Places API Key.");
                              }}
                              className="text-[11px] text-rose-500 hover:underline inline-flex items-center gap-0.5"
                            >
                              <Trash2 className="h-3 w-3" />
                              Clear
                            </button>
                          </div>
                        )}
                      </div>
                      <Input
                        type="password"
                        value={googlePlacesApiKey}
                        onChange={(e) => setGooglePlacesApiKey(e.target.value)}
                        placeholder={
                          settings.configured_secrets?.includes("google_places_api_key")
                            ? "Leave blank to keep existing encrypted key"
                            : "AIza... (Places API New)"
                        }
                      />
                    </div>
                    <div className="space-y-1.5">
                      <Label>Maps JavaScript API Key (Optional Map Tiles)</Label>
                      <Input
                        value={String(settings.provider_config_json?.google_maps_js_api_key || "")}
                        onChange={(e) =>
                          setSettings({
                            ...settings,
                            provider_config_json: {
                              ...(settings.provider_config_json ?? {}),
                              google_maps_js_api_key: e.target.value,
                            },
                          })
                        }
                        placeholder="Optional HTTP-referrer restricted Maps JS key"
                      />
                    </div>
                  </div>
                </div>
              </CardContent>
            </Card>

            <Button type="submit" disabled={saving}>
              <Save className="mr-1.5 h-4 w-4" />
              {saving ? "Saving…" : "Save Global Settings"}
            </Button>
          </form>
        )}

        <Card className="border-border">
          <CardHeader className="flex flex-row items-center justify-between">
            <div>
              <CardTitle className="text-base">Database Backups</CardTitle>
              <CardDescription>
                Create on-demand PostgreSQL snapshots stored in <code>infra/backups/</code>.
              </CardDescription>
            </div>
            <Button variant="outline" size="sm" onClick={() => void handleBackup()}>
              <Database className="mr-1.5 h-4 w-4" />
              Run Backup Now
            </Button>
          </CardHeader>
          <CardContent className="divide-y divide-border">
            {backups.length === 0 ? (
              <p className="text-sm text-muted-foreground py-4">
                No backup files found yet.
              </p>
            ) : (
              backups.map((b) => (
                <div key={b.filename} className="py-2 flex items-center justify-between text-xs">
                  <span className="font-mono">{b.filename}</span>
                  <span className="text-muted-foreground font-mono">
                    {(b.size_bytes / 1024).toFixed(1)} KB · {new Date(b.created_at).toLocaleString()}
                  </span>
                </div>
              ))
            )}
          </CardContent>
        </Card>
      </div>
    </AppShell>
  );
}
