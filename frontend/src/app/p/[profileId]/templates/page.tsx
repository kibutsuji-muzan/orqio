"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api, ApiClientError } from "@/lib/api";
import type { EmailTemplate, WhatsAppTemplate } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Copy, Eye, Plus, Send, Trash2 } from "lucide-react";

export default function TemplatesPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [emailTemplates, setEmailTemplates] = useState<EmailTemplate[]>([]);
  const [waTemplates, setWaTemplates] = useState<WhatsAppTemplate[]>([]);

  // Email builder state
  const [editingId, setEditingId] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [subject, setSubject] = useState("Welcome {{name}}!");
  const [htmlBody, setHtmlBody] = useState("<p>Hi {{name}},</p><p>Welcome to {{company}}.</p>");
  const [textBody, setTextBody] = useState("Hi {{name}}, welcome to {{company}}.");
  const [status, setStatus] = useState("published");
  const [sampleVars, setSampleVars] = useState('{"name":"Amina","full_name":"Amina Khan","company":"Orqio","email":"amina@example.com"}');
  const [preview, setPreview] = useState<{
    subject: string;
    html_body: string;
    missing_variables: string[];
  } | null>(null);
  const [testEmailTo, setTestEmailTo] = useState("");

  // WhatsApp template form
  const [waName, setWaName] = useState("");
  const [waLang, setWaLang] = useState("en_US");
  const [waCat, setWaCat] = useState("UTILITY");
  const [waBody, setWaBody] = useState("Hi {{1}}, your account is active.");

  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = async () => {
    const res = await api.listTemplates(profileId).catch(() => ({
      email_templates: [],
      whatsapp_templates: [],
    }));
    setEmailTemplates(res.email_templates);
    setWaTemplates(res.whatsapp_templates);
  };

  useEffect(() => {
    let active = true;
    api
      .listTemplates(profileId)
      .then((res) => {
        if (!active) return;
        setEmailTemplates(res.email_templates);
        setWaTemplates(res.whatsapp_templates);
      })
      .catch(() => {
        if (!active) return;
        setEmailTemplates([]);
        setWaTemplates([]);
      });
    return () => {
      active = false;
    };
  }, [profileId]);

  const saveEmailTemplate = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      if (editingId) {
        await api.updateEmailTemplate(profileId, editingId, {
          name,
          subject,
          html_body: htmlBody,
          text_body: textBody,
          status,
        });
        setMsg("Email template updated.");
      } else {
        await api.createEmailTemplate(profileId, {
          name,
          subject,
          html_body: htmlBody,
          text_body: textBody,
          status,
        });
        setMsg("Email template created.");
      }
      setEditingId(null);
      setName("");
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to save template");
    }
  };

  const runPreview = async () => {
    setErr(null);
    try {
      const vars = JSON.parse(sampleVars || "{}");
      const res = await api.previewEmailTemplate(profileId, {
        subject,
        html_body: htmlBody,
        text_body: textBody,
        variables: vars,
        strict: false,
      });
      setPreview(res);
    } catch (e) {
      setErr(e instanceof Error ? e.message : "Invalid sample variables JSON");
    }
  };

  const sendTest = async (tplId: string) => {
    if (!testEmailTo) {
      setErr("Enter a test recipient email address.");
      return;
    }
    setErr(null);
    setMsg(null);
    try {
      const vars = JSON.parse(sampleVars || "{}");
      await api.testSendTemplate(profileId, tplId, { to_email: testEmailTo, variables: vars });
      setMsg(`Test email queued to ${testEmailTo}.`);
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Test send failed");
    }
  };

  const saveWaTemplate = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    setMsg(null);
    try {
      await api.upsertWhatsAppTemplate(profileId, {
        name: waName,
        language: waLang,
        category: waCat,
        status: "APPROVED",
        components_json: [{ type: "BODY", text: waBody }],
      });
      setWaName("");
      setMsg("WhatsApp template saved.");
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to save WhatsApp template");
    }
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Templates</h1>
          <p className="text-sm text-muted-foreground">
            Profile-scoped Email & WhatsApp templates with dynamic <code>{"{{variable}}"}</code> validation.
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

        <Tabs defaultValue="email" className="space-y-4">
          <TabsList>
            <TabsTrigger value="email">Email Templates ({emailTemplates.length})</TabsTrigger>
            <TabsTrigger value="whatsapp">WhatsApp Templates ({waTemplates.length})</TabsTrigger>
          </TabsList>

          <TabsContent value="email" className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">
                  {editingId ? "Edit Email Template" : "Email Template Builder"}
                </CardTitle>
                <CardDescription>
                  Supports <code>{"{{name}}"}</code>, <code>{"{{email}}"}</code>, <code>{"{{company}}"}</code>, <code>{"{{phone}}"}</code>, and custom contact fields.
                </CardDescription>
              </CardHeader>
              <CardContent>
                <form onSubmit={saveEmailTemplate} className="space-y-3">
                  <div className="grid grid-cols-2 gap-3">
                    <div className="space-y-1">
                      <Label>Template Name</Label>
                      <Input value={name} onChange={(e) => setName(e.target.value)} required />
                    </div>
                    <div className="space-y-1">
                      <Label>State</Label>
                      <select
                        className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                        value={status}
                        onChange={(e) => setStatus(e.target.value)}
                      >
                        <option value="draft">Draft</option>
                        <option value="published">Published</option>
                      </select>
                    </div>
                  </div>
                  <div className="space-y-1">
                    <Label>Subject</Label>
                    <Input value={subject} onChange={(e) => setSubject(e.target.value)} required />
                  </div>
                  <div className="space-y-1">
                    <Label>HTML Body</Label>
                    <Textarea rows={5} className="font-mono text-xs" value={htmlBody} onChange={(e) => setHtmlBody(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <Label>Plain-Text Body</Label>
                    <Textarea rows={3} className="font-mono text-xs" value={textBody} onChange={(e) => setTextBody(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <Label>Preview Variables (JSON)</Label>
                    <Input className="font-mono text-xs" value={sampleVars} onChange={(e) => setSampleVars(e.target.value)} />
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <Button type="submit">
                      <Plus className="mr-1.5 h-4 w-4" />
                      {editingId ? "Update Template" : "Save Template"}
                    </Button>
                    <Button type="button" variant="outline" onClick={() => void runPreview()}>
                      <Eye className="mr-1.5 h-4 w-4" />
                      Preview
                    </Button>
                    {editingId && (
                      <Button type="button" variant="ghost" onClick={() => { setEditingId(null); setName(""); }}>
                        Cancel Edit
                      </Button>
                    )}
                  </div>
                </form>

                {preview && (
                  <div className="mt-4 rounded-lg border border-border p-3 space-y-2 bg-muted/30">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-medium">Rendered Subject: {preview.subject}</span>
                      {preview.missing_variables.length > 0 && (
                        <Badge variant="destructive">
                          Missing: {preview.missing_variables.join(", ")}
                        </Badge>
                      )}
                    </div>
                    <iframe
                      title="Email template preview"
                      sandbox=""
                      srcDoc={preview.html_body}
                      className="w-full min-h-[220px] rounded border border-border bg-white"
                    />
                  </div>
                )}
              </CardContent>
            </Card>

            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Saved Email Templates</CardTitle>
                <div className="flex gap-2 pt-1">
                  <Input
                    placeholder="Test send email address…"
                    value={testEmailTo}
                    onChange={(e) => setTestEmailTo(e.target.value)}
                    className="h-8 text-xs"
                  />
                </div>
              </CardHeader>
              <CardContent className="divide-y divide-border">
                {emailTemplates.length === 0 ? (
                  <p className="text-sm text-muted-foreground py-6 text-center">No email templates yet.</p>
                ) : (
                  emailTemplates.map((t) => (
                    <div key={t.id} className="py-3 space-y-2">
                      <div className="flex items-center justify-between">
                        <div>
                          <p className="font-medium text-sm">{t.name}</p>
                          <p className="text-xs text-muted-foreground">{t.subject}</p>
                        </div>
                        <Badge variant={t.status === "published" ? "default" : "secondary"}>
                          {t.status}
                        </Badge>
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => {
                            setEditingId(t.id);
                            setName(t.name);
                            setSubject(t.subject);
                            setHtmlBody(t.html_body);
                            setTextBody(t.text_body);
                            setStatus(t.status);
                          }}
                        >
                          Edit
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => void sendTest(t.id)}
                        >
                          <Send className="mr-1 h-3 w-3" />
                          Test
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => void api.duplicateEmailTemplate(profileId, t.id).then(load)}
                        >
                          <Copy className="mr-1 h-3 w-3" />
                          Duplicate
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="text-rose-600"
                          onClick={() => void api.deleteEmailTemplate(profileId, t.id).then(load)}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>
          </TabsContent>

          <TabsContent value="whatsapp" className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Register WhatsApp Template</CardTitle>
                <CardDescription>
                  Mirror Meta-approved templates or sync directly from WhatsApp Integration.
                </CardDescription>
              </CardHeader>
              <CardContent>
                <form onSubmit={saveWaTemplate} className="space-y-3">
                  <div className="grid grid-cols-3 gap-3">
                    <div className="space-y-1">
                      <Label>Name</Label>
                      <Input placeholder="welcome_onboarding" value={waName} onChange={(e) => setWaName(e.target.value)} required />
                    </div>
                    <div className="space-y-1">
                      <Label>Language</Label>
                      <Input value={waLang} onChange={(e) => setWaLang(e.target.value)} required />
                    </div>
                    <div className="space-y-1">
                      <Label>Category</Label>
                      <select
                        className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                        value={waCat}
                        onChange={(e) => setWaCat(e.target.value)}
                      >
                        <option value="UTILITY">UTILITY</option>
                        <option value="MARKETING">MARKETING</option>
                        <option value="AUTHENTICATION">AUTHENTICATION</option>
                      </select>
                    </div>
                  </div>
                  <div className="space-y-1">
                    <Label>Body Component Text</Label>
                    <Textarea rows={4} value={waBody} onChange={(e) => setWaBody(e.target.value)} />
                  </div>
                  <Button type="submit">Save WhatsApp Template</Button>
                </form>
              </CardContent>
            </Card>

            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Saved WhatsApp Templates</CardTitle>
              </CardHeader>
              <CardContent className="divide-y divide-border">
                {waTemplates.length === 0 ? (
                  <p className="text-sm text-muted-foreground py-6 text-center">No WhatsApp templates yet.</p>
                ) : (
                  waTemplates.map((t) => (
                    <div key={t.id} className="py-3 flex items-center justify-between">
                      <div>
                        <p className="font-mono text-sm font-medium">{t.name}</p>
                        <p className="text-xs text-muted-foreground">
                          {t.language} · {t.category}
                        </p>
                      </div>
                      <div className="flex items-center gap-2">
                        <Badge variant={t.status === "APPROVED" ? "default" : "secondary"}>
                          {t.status}
                        </Badge>
                        <Button
                          size="icon"
                          variant="ghost"
                          className="h-8 w-8 text-rose-600"
                          onClick={() => void api.deleteWhatsAppTemplate(profileId, t.id).then(load)}
                        >
                          <Trash2 className="h-4 w-4" />
                        </Button>
                      </div>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>
          </TabsContent>
        </Tabs>
      </div>
    </AppShell>
  );
}
