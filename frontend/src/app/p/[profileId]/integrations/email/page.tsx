"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api, ApiClientError } from "@/lib/api";
import type { Integration } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { CheckCircle2, Mail, Send, Unplug } from "lucide-react";

export default function EmailIntegrationPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [integrations, setIntegrations] = useState<Integration[]>([]);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  // Gmail form
  const [gSenderName, setGSenderName] = useState("");
  const [gSenderEmail, setGSenderEmail] = useState("");
  const [gReplyTo, setGReplyTo] = useState("");
  const [gSignature, setGSignature] = useState("");
  const [gOAuthClientId, setGOAuthClientId] = useState("");
  const [gOAuthClientSecret, setGOAuthClientSecret] = useState("");
  const [gOAuthRedirectUri, setGOAuthRedirectUri] = useState("");
  const [testTo, setTestTo] = useState("");

  // SMTP form
  const [smtpEnabled, setSmtpEnabled] = useState(true);
  const [smtpHost, setSmtpHost] = useState("");
  const [smtpPort, setSmtpPort] = useState(587);
  const [smtpUser, setSmtpUser] = useState("");
  const [smtpPass, setSmtpPass] = useState("");
  const [smtpTls, setSmtpTls] = useState(true);
  const [smtpSenderName, setSmtpSenderName] = useState("");
  const [smtpSenderEmail, setSmtpSenderEmail] = useState("");
  const [smtpReplyTo, setSmtpReplyTo] = useState("");
  const [smtpSignature, setSmtpSignature] = useState("");

  // Quick individual email composer
  const [quickTo, setQuickTo] = useState("");
  const [quickSubject, setQuickSubject] = useState("");
  const [quickHtml, setQuickHtml] = useState("");
  const [quickText, setQuickText] = useState("");
  const [quickScheduledAt, setQuickScheduledAt] = useState("");

  const load = async () => {
    try {
      const list = await api.getEmailIntegrations(profileId);
      setIntegrations(list);
      const gmail = list.find((i) => i.provider === "gmail");
      if (gmail) {
        setGSenderName(String(gmail.config_json.sender_name || ""));
        setGSenderEmail(String(gmail.config_json.sender_email || gmail.account_identifier || ""));
        setGReplyTo(String(gmail.config_json.reply_to_email || ""));
        setGSignature(String(gmail.config_json.signature || ""));
        setGOAuthClientId(String(gmail.config_json.oauth_client_id || ""));
        setGOAuthRedirectUri(String(gmail.config_json.oauth_redirect_uri || ""));
      }
      const smtp = list.find((i) => i.provider === "smtp");
      if (smtp) {
        setSmtpEnabled(smtp.is_enabled);
        setSmtpHost(String(smtp.config_json.host || ""));
        setSmtpPort(Number(smtp.config_json.port || 587));
        setSmtpUser(String(smtp.config_json.username || ""));
        setSmtpTls(Boolean(smtp.config_json.use_tls ?? true));
        setSmtpSenderName(String(smtp.config_json.sender_name || ""));
        setSmtpSenderEmail(String(smtp.config_json.sender_email || smtp.account_identifier || ""));
        setSmtpReplyTo(String(smtp.config_json.reply_to_email || ""));
        setSmtpSignature(String(smtp.config_json.signature || ""));
      }
    } catch {
      setIntegrations([]);
    }
  };

  useEffect(() => {
    let active = true;
    api
      .getEmailIntegrations(profileId)
      .then((list) => {
        if (!active) return;
        setIntegrations(list);
        const g = list.find((i) => i.provider === "gmail");
        if (g) {
          setGSenderName(String(g.config_json.sender_name || ""));
          setGSenderEmail(String(g.config_json.sender_email || g.account_identifier || ""));
          setGReplyTo(String(g.config_json.reply_to_email || ""));
          setGSignature(String(g.config_json.signature || ""));
          setGOAuthClientId(String(g.config_json.oauth_client_id || ""));
          setGOAuthRedirectUri(String(g.config_json.oauth_redirect_uri || ""));
        }
        const s = list.find((i) => i.provider === "smtp");
        if (s) {
          setSmtpEnabled(s.is_enabled);
          setSmtpHost(String(s.config_json.host || ""));
          setSmtpPort(Number(s.config_json.port || 587));
          setSmtpUser(String(s.config_json.username || ""));
          setSmtpTls(Boolean(s.config_json.use_tls ?? true));
          setSmtpSenderName(String(s.config_json.sender_name || ""));
          setSmtpSenderEmail(String(s.config_json.sender_email || s.account_identifier || ""));
          setSmtpReplyTo(String(s.config_json.reply_to_email || ""));
          setSmtpSignature(String(s.config_json.signature || ""));
        }
      })
      .catch(() => {
        if (active) setIntegrations([]);
      });
    return () => {
      active = false;
    };
  }, [profileId]);

  const gmail = integrations.find((i) => i.provider === "gmail");
  const smtp = integrations.find((i) => i.provider === "smtp");

  const connectGoogle = async () => {
    setMsg(null);
    setErr(null);
    try {
      const res = await api.connectGoogleEmail(profileId, {
        sender_name: gSenderName || undefined,
        sender_email: gSenderEmail || undefined,
        reply_to_email: gReplyTo || undefined,
        signature: gSignature || undefined,
        oauth_client_id: gOAuthClientId.trim() || undefined,
        oauth_client_secret: gOAuthClientSecret.trim() || undefined,
        oauth_redirect_uri: gOAuthRedirectUri.trim() || undefined,
        simulated_email: gSenderEmail || undefined,
        redirect_after: window.location.href,
      });
      if (res.authorization_url) {
        window.location.href = res.authorization_url;
        return;
      }
      if (res.simulated_connected) {
        setMsg("Connected Google account (simulation mode).");
        await load();
      }
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Google connection failed");
    }
  };

  const saveGmailIdentity = async () => {
    setMsg(null);
    setErr(null);
    try {
      await api.updateEmailIdentity(profileId, {
        provider: "gmail",
        sender_name: gSenderName,
        sender_email: gSenderEmail,
        reply_to_email: gReplyTo,
        signature: gSignature,
      });
      setMsg("Gmail sender identity saved.");
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to save identity");
    }
  };

  const testProvider = async (provider: string) => {
    setMsg(null);
    setErr(null);
    try {
      const res = await api.testEmail(profileId, { provider, to: testTo || undefined });
      setMsg(res.message);
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Test failed");
    }
  };

  const disconnect = async (provider: string) => {
    setMsg(null);
    setErr(null);
    try {
      await api.disconnectEmail(profileId, provider);
      setMsg(`Disconnected ${provider}.`);
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Disconnect failed");
    }
  };

  const saveSmtp = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      await api.configureSmtp(profileId, {
        is_enabled: smtpEnabled,
        host: smtpHost,
        port: Number(smtpPort),
        username: smtpUser,
        password: smtpPass || undefined,
        use_tls: smtpTls,
        sender_name: smtpSenderName || undefined,
        sender_email: smtpSenderEmail,
        reply_to_email: smtpReplyTo || undefined,
        signature: smtpSignature || undefined,
      });
      setSmtpPass("");
      setMsg("SMTP configuration saved.");
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "SMTP save failed");
    }
  };

  const sendIndividual = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      const job = await api.sendEmail(profileId, {
        to: quickTo,
        subject: quickSubject,
        html_body: quickHtml || undefined,
        text_body: quickText || undefined,
        scheduled_at: quickScheduledAt ? new Date(quickScheduledAt).toISOString() : undefined,
      });
      setMsg(`Email job queued (${job.id}).`);
      setQuickTo("");
      setQuickSubject("");
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to queue email");
    }
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6 max-w-4xl">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Email Integration</h1>
          <p className="text-sm text-muted-foreground">
            Connect Google Gmail OAuth 2.0 (default) or configure an isolated SMTP relay for this profile.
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

        <Tabs defaultValue="gmail" className="space-y-4">
          <TabsList>
            <TabsTrigger value="gmail">Google Gmail API</TabsTrigger>
            <TabsTrigger value="smtp">Generic SMTP</TabsTrigger>
            <TabsTrigger value="compose">Quick Send / Schedule</TabsTrigger>
          </TabsList>

          <TabsContent value="gmail" className="space-y-4">
            <Card className="border-border">
              <CardHeader className="flex flex-row items-start justify-between gap-4">
                <div>
                  <CardTitle className="text-base flex items-center gap-2">
                    <Mail className="h-4 w-4 text-primary" />
                    Google OAuth 2.0
                  </CardTitle>
                  <CardDescription>
                    Uses minimal sending scopes (<code>gmail.send</code> & <code>userinfo.email</code>). Tokens are encrypted at rest with AES-256-GCM.
                  </CardDescription>
                </div>
                <Badge variant={gmail?.connection_status === "connected" ? "default" : "secondary"}>
                  {gmail?.connection_status || "disconnected"}
                </Badge>
              </CardHeader>
              <CardContent className="space-y-4">
                {gmail?.account_identifier && (
                  <div className="rounded-lg border border-border bg-muted/40 p-3 flex items-center justify-between text-sm">
                    <div>
                      <span className="text-muted-foreground">Connected Account: </span>
                      <span className="font-mono font-medium">{gmail.account_identifier}</span>
                    </div>
                    <Button variant="ghost" size="sm" onClick={() => void disconnect("gmail")}>
                      <Unplug className="mr-1.5 h-3.5 w-3.5" />
                      Disconnect
                    </Button>
                  </div>
                )}

                <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                  <div className="space-y-1.5">
                    <Label>Sender Name</Label>
                    <Input
                      placeholder="Business One Support"
                      value={gSenderName}
                      onChange={(e) => setGSenderName(e.target.value)}
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Sender Email</Label>
                    <Input
                      placeholder="hello@businessone.com"
                      value={gSenderEmail}
                      onChange={(e) => setGSenderEmail(e.target.value)}
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Reply-To Email</Label>
                    <Input
                      placeholder="reply@businessone.com"
                      value={gReplyTo}
                      onChange={(e) => setGReplyTo(e.target.value)}
                    />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Test Recipient (optional)</Label>
                    <Input
                      placeholder="verify@example.com"
                      value={testTo}
                      onChange={(e) => setTestTo(e.target.value)}
                    />
                  </div>
                </div>
                <div className="space-y-1.5">
                  <Label>Default Signature</Label>
                  <Textarea
                    rows={3}
                    placeholder="Best regards,\nBusiness One Team"
                    value={gSignature}
                    onChange={(e) => setGSignature(e.target.value)}
                  />
                </div>

                <div className="rounded-lg border border-border/80 bg-muted/20 p-3.5 space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <p className="text-xs font-semibold">
                        Per-Profile OAuth Client Override (Optional)
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        Leave blank to use the Google OAuth credentials saved in Global Settings.
                      </p>
                    </div>
                    {Boolean(gmail?.config_json?.has_oauth_client_secret) && (
                      <Badge variant="secondary" className="text-[10px]">
                        Encrypted Secret Stored
                      </Badge>
                    )}
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                    <div className="space-y-1">
                      <Label className="text-xs">OAuth Client ID</Label>
                      <Input
                        placeholder="Optional profile-specific Google Client ID"
                        value={gOAuthClientId}
                        onChange={(e) => setGOAuthClientId(e.target.value)}
                      />
                    </div>
                    <div className="space-y-1">
                      <Label className="text-xs">OAuth Client Secret</Label>
                      <Input
                        type="password"
                        placeholder={
                          gmail?.config_json?.has_oauth_client_secret
                            ? "Leave blank to keep stored secret"
                            : "Optional profile-specific Client Secret"
                        }
                        value={gOAuthClientSecret}
                        onChange={(e) => setGOAuthClientSecret(e.target.value)}
                      />
                    </div>
                    <div className="space-y-1 md:col-span-2">
                      <Label className="text-xs">Custom Redirect URI (optional)</Label>
                      <Input
                        placeholder="Defaults to Global Settings redirect URI"
                        value={gOAuthRedirectUri}
                        onChange={(e) => setGOAuthRedirectUri(e.target.value)}
                      />
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap gap-2">
                  <Button onClick={() => void connectGoogle()}>
                    {gmail?.connection_status === "connected"
                      ? "Reauthorize Google Account"
                      : "Connect Google Account"}
                  </Button>
                  {gmail && (
                    <>
                      <Button variant="outline" onClick={() => void saveGmailIdentity()}>
                        Save Sender Identity
                      </Button>
                      <Button variant="outline" onClick={() => void testProvider("gmail")}>
                        <CheckCircle2 className="mr-1.5 h-4 w-4" />
                        Test Connection
                      </Button>
                    </>
                  )}
                </div>
              </CardContent>
            </Card>
          </TabsContent>

          <TabsContent value="smtp">
            <Card className="border-border">
              <CardHeader className="flex flex-row items-center justify-between">
                <div>
                  <CardTitle className="text-base">SMTP Relay Configuration</CardTitle>
                  <CardDescription>Optional profile-specific SMTP server.</CardDescription>
                </div>
                <Badge variant={smtp?.connection_status === "connected" ? "default" : "secondary"}>
                  {smtp?.connection_status || "disconnected"}
                </Badge>
              </CardHeader>
              <CardContent>
                <form onSubmit={saveSmtp} className="space-y-4">
                  <div className="flex items-center justify-between rounded-lg border border-border p-3">
                    <span className="text-sm font-medium">Enable SMTP Provider</span>
                    <Switch checked={smtpEnabled} onCheckedChange={setSmtpEnabled} />
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                    <div className="space-y-1.5">
                      <Label>SMTP Host</Label>
                      <Input value={smtpHost} onChange={(e) => setSmtpHost(e.target.value)} placeholder="smtp.postmarkapp.com" required />
                    </div>
                    <div className="space-y-1.5">
                      <Label>SMTP Port</Label>
                      <Input type="number" value={smtpPort} onChange={(e) => setSmtpPort(Number(e.target.value))} required />
                    </div>
                    <div className="space-y-1.5">
                      <Label>Username</Label>
                      <Input value={smtpUser} onChange={(e) => setSmtpUser(e.target.value)} required />
                    </div>
                    <div className="space-y-1.5">
                      <Label>Password (leave blank to keep existing)</Label>
                      <Input type="password" value={smtpPass} onChange={(e) => setSmtpPass(e.target.value)} />
                    </div>
                    <div className="space-y-1.5">
                      <Label>Sender Name</Label>
                      <Input value={smtpSenderName} onChange={(e) => setSmtpSenderName(e.target.value)} />
                    </div>
                    <div className="space-y-1.5">
                      <Label>Sender Email</Label>
                      <Input type="email" value={smtpSenderEmail} onChange={(e) => setSmtpSenderEmail(e.target.value)} required />
                    </div>
                    <div className="space-y-1.5">
                      <Label>Reply-To Email</Label>
                      <Input type="email" value={smtpReplyTo} onChange={(e) => setSmtpReplyTo(e.target.value)} />
                    </div>
                    <div className="flex items-center justify-between rounded-lg border border-border px-3 py-2">
                      <Label>Use TLS / STARTTLS</Label>
                      <Switch checked={smtpTls} onCheckedChange={setSmtpTls} />
                    </div>
                  </div>
                  <div className="space-y-1.5">
                    <Label>Default Signature</Label>
                    <Textarea value={smtpSignature} onChange={(e) => setSmtpSignature(e.target.value)} rows={2} />
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <Button type="submit">Save SMTP Configuration</Button>
                    {smtp && (
                      <>
                        <Button type="button" variant="outline" onClick={() => void testProvider("smtp")}>
                          Test SMTP Connection
                        </Button>
                        <Button type="button" variant="ghost" onClick={() => void disconnect("smtp")}>
                          Disconnect
                        </Button>
                      </>
                    )}
                  </div>
                </form>
              </CardContent>
            </Card>
          </TabsContent>

          <TabsContent value="compose">
            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Send or Schedule Individual Email</CardTitle>
                <CardDescription>
                  Dispatched asynchronously via the persistent PostgreSQL queue using this profile&apos;s active email provider.
                </CardDescription>
              </CardHeader>
              <CardContent>
                <form onSubmit={sendIndividual} className="space-y-4">
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                    <div className="space-y-1.5">
                      <Label>Recipient Email</Label>
                      <Input type="email" value={quickTo} onChange={(e) => setQuickTo(e.target.value)} required />
                    </div>
                    <div className="space-y-1.5">
                      <Label>Schedule At (optional)</Label>
                      <Input type="datetime-local" value={quickScheduledAt} onChange={(e) => setQuickScheduledAt(e.target.value)} />
                    </div>
                  </div>
                  <div className="space-y-1.5">
                    <Label>Subject</Label>
                    <Input value={quickSubject} onChange={(e) => setQuickSubject(e.target.value)} required />
                  </div>
                  <div className="space-y-1.5">
                    <Label>HTML Body</Label>
                    <Textarea rows={4} value={quickHtml} onChange={(e) => setQuickHtml(e.target.value)} placeholder="<p>Hello!</p>" />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Plain-Text Body</Label>
                    <Textarea rows={3} value={quickText} onChange={(e) => setQuickText(e.target.value)} placeholder="Hello!" />
                  </div>
                  <Button type="submit">
                    <Send className="mr-1.5 h-4 w-4" />
                    Queue Email
                  </Button>
                </form>
              </CardContent>
            </Card>
          </TabsContent>
        </Tabs>
      </div>
    </AppShell>
  );
}
