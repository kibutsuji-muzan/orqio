"use client";

import React, { use, useEffect, useState, useSyncExternalStore } from "react";
import { AppShell } from "@/components/app-shell";
import { api, ApiClientError, getApiBase } from "@/lib/api";
import type { Integration } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Badge } from "@/components/ui/badge";
import { Switch } from "@/components/ui/switch";
import { CheckCircle2, Copy, MessageSquare, RefreshCw, Send, Unplug } from "lucide-react";

export default function WhatsAppIntegrationPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [integ, setInteg] = useState<Integration | null>(null);
  const [isEnabled, setIsEnabled] = useState(true);
  const [appId, setAppId] = useState("");
  const [appSecret, setAppSecret] = useState("");
  const [wabaId, setWabaId] = useState("");
  const [phoneNumberId, setPhoneNumberId] = useState("");
  const [accessToken, setAccessToken] = useState("");
  const [graphVersion, setGraphVersion] = useState("v21.0");
  const [verifyToken, setVerifyToken] = useState("");
  const [displayLabel, setDisplayLabel] = useState("");

  const [testToPhone, setTestToPhone] = useState("");
  const [testTplName, setTestTplName] = useState("welcome_onboarding");
  const [testTplLang, setTestTplLang] = useState("en_US");
  const [testParam, setTestParam] = useState("");

  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = async () => {
    try {
      const list = await api.getWhatsAppIntegration(profileId);
      const wa = list[0] ?? null;
      setInteg(wa);
      if (wa) {
        setIsEnabled(wa.is_enabled);
        setAppId(String(wa.config_json.app_id || ""));
        setWabaId(String(wa.config_json.waba_id || ""));
        setPhoneNumberId(String(wa.config_json.phone_number_id || ""));
        setGraphVersion(String(wa.config_json.graph_api_version || "v21.0"));
        setVerifyToken(String(wa.config_json.webhook_verify_token || ""));
        setDisplayLabel(wa.display_label || "");
      }
    } catch {
      setInteg(null);
    }
  };

  useEffect(() => {
    let active = true;
    api
      .getWhatsAppIntegration(profileId)
      .then((list) => {
        if (!active) return;
        const wa = list[0] ?? null;
        setInteg(wa);
        if (wa) {
          setIsEnabled(wa.is_enabled);
          setAppId(String(wa.config_json.app_id || ""));
          setWabaId(String(wa.config_json.waba_id || ""));
          setPhoneNumberId(String(wa.config_json.phone_number_id || ""));
          setGraphVersion(String(wa.config_json.graph_api_version || "v21.0"));
          setVerifyToken(String(wa.config_json.webhook_verify_token || ""));
          setDisplayLabel(wa.display_label || "");
        }
      })
      .catch(() => {
        if (active) setInteg(null);
      });
    return () => {
      active = false;
    };
  }, [profileId]);

  const fallbackApiBase = useSyncExternalStore(
    () => () => {},
    () => getApiBase(),
    () => process.env.NEXT_PUBLIC_API_URL?.trim().replace(/\/$/, "") || "/api/v1"
  );
  const callbackUrl =
    String(integ?.config_json?.webhook_callback_url || "") ||
    `${fallbackApiBase}/webhooks/whatsapp`;

  const saveConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      const saved = await api.connectWhatsApp(profileId, {
        is_enabled: isEnabled,
        app_id: appId,
        app_secret: appSecret || undefined,
        waba_id: wabaId,
        phone_number_id: phoneNumberId,
        access_token: accessToken || undefined,
        graph_api_version: graphVersion,
        webhook_verify_token: verifyToken,
        display_label: displayLabel || undefined,
      });
      setInteg(saved);
      setAppSecret("");
      setAccessToken("");
      setMsg("Meta WhatsApp Cloud API settings saved & secrets encrypted.");
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to save WhatsApp settings");
    }
  };

  const testConn = async () => {
    setMsg(null);
    setErr(null);
    try {
      const res = await api.testWhatsApp(profileId);
      setMsg(res.message);
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Connection test failed");
      await load();
    }
  };

  const syncTemplates = async () => {
    setMsg(null);
    setErr(null);
    try {
      const tpls = await api.syncWhatsAppTemplates(profileId);
      setMsg(`Synced ${tpls.length} template(s) from Meta.`);
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Template sync failed");
    }
  };

  const sendTemplateTest = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      const job = await api.sendWhatsApp(profileId, {
        to_phone: testToPhone,
        message: {
          type: "template",
          template_name: testTplName,
          language_code: testTplLang,
          body_parameters: testParam ? [testParam] : [],
        },
        customer_service_window_open: false,
      });
      setMsg(`WhatsApp template job queued (${job.id}).`);
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Send failed");
    }
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6 max-w-4xl">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">WhatsApp Integration</h1>
            <p className="text-sm text-muted-foreground">
              Official Meta WhatsApp Cloud API via Graph API. Secrets are encrypted with AES-256-GCM and never exposed to client JavaScript.
            </p>
          </div>
          <Badge variant={integ?.connection_status === "connected" ? "default" : "secondary"}>
            {integ?.connection_status || "disconnected"}
          </Badge>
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

        {/* Diagnostics */}
        {integ && (
          <Card className="border-border">
            <CardContent className="p-4 grid grid-cols-1 md:grid-cols-3 gap-4 text-xs">
              <div>
                <p className="text-muted-foreground">Last API Success</p>
                <p className="font-mono mt-1">
                  {integ.last_success_at ? new Date(integ.last_success_at).toLocaleString() : "Never"}
                </p>
              </div>
              <div>
                <p className="text-muted-foreground">Last Webhook Event</p>
                <p className="font-mono mt-1">
                  {integ.last_webhook_at ? new Date(integ.last_webhook_at).toLocaleString() : "Never"}
                </p>
              </div>
              <div>
                <p className="text-muted-foreground">Last Error</p>
                <p className="font-mono mt-1 text-rose-600 truncate">
                  {integ.last_error || "None"}
                </p>
              </div>
            </CardContent>
          </Card>
        )}

        {/* Configuration Form */}
        <Card className="border-border">
          <CardHeader>
            <CardTitle className="text-base flex items-center gap-2">
              <MessageSquare className="h-4 w-4 text-primary" />
              Meta Graph API Configuration
            </CardTitle>
            <CardDescription>
              Configure your WhatsApp Business Account credentials and webhook verification token.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={saveConfig} className="space-y-4">
              <div className="flex items-center justify-between rounded-lg border border-border p-3">
                <div>
                  <p className="text-sm font-medium">Enable WhatsApp Channel</p>
                  <p className="text-xs text-muted-foreground">Allow campaigns and automations to send WhatsApp messages.</p>
                </div>
                <Switch checked={isEnabled} onCheckedChange={setIsEnabled} />
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div className="space-y-1.5">
                  <Label>Display Label</Label>
                  <Input value={displayLabel} onChange={(e) => setDisplayLabel(e.target.value)} placeholder="Business One WA" />
                </div>
                <div className="space-y-1.5">
                  <Label>Graph API Version</Label>
                  <Input value={graphVersion} onChange={(e) => setGraphVersion(e.target.value)} placeholder="v21.0" required />
                </div>
                <div className="space-y-1.5">
                  <Label>Meta App ID</Label>
                  <Input value={appId} onChange={(e) => setAppId(e.target.value)} required />
                </div>
                <div className="space-y-1.5">
                  <Label>Meta App Secret {integ?.config_json?.has_app_secret ? "(saved — leave blank to keep)" : ""}</Label>
                  <Input type="password" value={appSecret} onChange={(e) => setAppSecret(e.target.value)} />
                </div>
                <div className="space-y-1.5">
                  <Label>WhatsApp Business Account ID (WABA ID)</Label>
                  <Input value={wabaId} onChange={(e) => setWabaId(e.target.value)} required />
                </div>
                <div className="space-y-1.5">
                  <Label>Phone Number ID</Label>
                  <Input value={phoneNumberId} onChange={(e) => setPhoneNumberId(e.target.value)} required />
                </div>
                <div className="space-y-1.5 md:col-span-2">
                  <Label>Permanent Access Token {integ?.config_json?.has_access_token ? "(saved — leave blank to keep)" : ""}</Label>
                  <Input type="password" value={accessToken} onChange={(e) => setAccessToken(e.target.value)} />
                </div>
                <div className="space-y-1.5">
                  <Label>Webhook Verify Token</Label>
                  <Input value={verifyToken} onChange={(e) => setVerifyToken(e.target.value)} required />
                </div>
                <div className="space-y-1.5">
                  <Label>Webhook Callback URL</Label>
                  <div className="flex gap-2">
                    <Input value={callbackUrl} readOnly className="font-mono text-xs" />
                    <Button
                      type="button"
                      variant="outline"
                      size="icon"
                      onClick={() => {
                        const absoluteUrl =
                          callbackUrl.startsWith("/") && typeof window !== "undefined"
                            ? `${window.location.origin}${callbackUrl}`
                            : callbackUrl;
                        navigator.clipboard.writeText(absoluteUrl);
                      }}
                    >
                      <Copy className="h-4 w-4" />
                    </Button>
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap gap-2">
                <Button type="submit">Save & Activate</Button>
                {integ && (
                  <>
                    <Button type="button" variant="outline" onClick={() => void testConn()}>
                      <CheckCircle2 className="mr-1.5 h-4 w-4" />
                      Test Connection
                    </Button>
                    <Button type="button" variant="outline" onClick={() => void syncTemplates()}>
                      <RefreshCw className="mr-1.5 h-4 w-4" />
                      Sync Meta Templates
                    </Button>
                    <Button
                      type="button"
                      variant="ghost"
                      onClick={() => void api.disconnectWhatsApp(profileId).then(load)}
                    >
                      <Unplug className="mr-1.5 h-4 w-4" />
                      Disconnect
                    </Button>
                  </>
                )}
              </div>
            </form>
          </CardContent>
        </Card>

        {/* Send Eligible Template Message */}
        <Card className="border-border">
          <CardHeader>
            <CardTitle className="text-base">Send Approved Template Message</CardTitle>
            <CardDescription>
              Meta policy requires approved templates outside an open 24-hour customer service window.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={sendTemplateTest} className="grid grid-cols-1 md:grid-cols-4 gap-3 items-end">
              <div className="space-y-1.5">
                <Label>Recipient Phone (E.164)</Label>
                <Input placeholder="+15551234567" value={testToPhone} onChange={(e) => setTestToPhone(e.target.value)} required />
              </div>
              <div className="space-y-1.5">
                <Label>Template Name</Label>
                <Input value={testTplName} onChange={(e) => setTestTplName(e.target.value)} required />
              </div>
              <div className="space-y-1.5">
                <Label>Language</Label>
                <Input value={testTplLang} onChange={(e) => setTestTplLang(e.target.value)} required />
              </div>
              <div className="space-y-1.5">
                <Label>Variable {"{{1}}"} (optional)</Label>
                <Input value={testParam} onChange={(e) => setTestParam(e.target.value)} placeholder="Alice" />
              </div>
              <Button type="submit" className="md:col-span-4 w-fit">
                <Send className="mr-1.5 h-4 w-4" />
                Queue Template Message
              </Button>
            </form>
          </CardContent>
        </Card>
      </div>
    </AppShell>
  );
}
