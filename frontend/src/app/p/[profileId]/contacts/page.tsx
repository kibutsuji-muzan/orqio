"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api, ApiClientError } from "@/lib/api";
import type {
  Contact,
  ContactList,
  ContactTag,
  MessageRecord,
  SuppressionEntry,
} from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Badge } from "@/components/ui/badge";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Download, Eye, Plus, Trash2, Upload } from "lucide-react";

export default function ContactsPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [total, setTotal] = useState(0);
  const [search, setSearch] = useState("");
  const [lists, setLists] = useState<ContactList[]>([]);
  const [tags, setTags] = useState<ContactTag[]>([]);
  const [suppressions, setSuppressions] = useState<SuppressionEntry[]>([]);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);

  // Create modal
  const [createOpen, setCreateOpen] = useState(false);
  const [fullName, setFullName] = useState("");
  const [email, setEmail] = useState("");
  const [phone, setPhone] = useState("");
  const [company, setCompany] = useState("");
  const [emailOptIn, setEmailOptIn] = useState(true);
  const [waOptIn, setWaOptIn] = useState(false);

  // Import CSV modal
  const [importOpen, setImportOpen] = useState(false);
  const [csvText, setCsvText] = useState("full_name,email,phone,company\n");

  // Timeline modal
  const [timeline, setTimeline] = useState<{
    contact: Contact;
    tags: ContactTag[];
    messages: MessageRecord[];
  } | null>(null);

  // Suppression form
  const [supChannel, setSupChannel] = useState("email");
  const [supIdentifier, setSupIdentifier] = useState("");
  const [supReason, setSupReason] = useState("unsubscribed");

  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = async () => {
    const [cRes, lRes, tRes, sRes] = await Promise.all([
      api.listContacts(profileId, { search: search || undefined, limit: 100 }).catch(() => ({
        items: [],
        total: 0,
      })),
      api.listContactLists(profileId).catch(() => []),
      api.listTags(profileId).catch(() => []),
      api.listSuppressions(profileId).catch(() => []),
    ]);
    setContacts(cRes.items);
    setTotal(cRes.total);
    setLists(lRes);
    setTags(tRes);
    setSuppressions(sRes);
  };

  useEffect(() => {
    let active = true;
    Promise.all([
      api.listContacts(profileId, { search: search || undefined, limit: 100 }).catch(() => ({
        items: [],
        total: 0,
      })),
      api.listContactLists(profileId).catch(() => []),
      api.listTags(profileId).catch(() => []),
      api.listSuppressions(profileId).catch(() => []),
    ]).then(([cRes, lRes, tRes, sRes]) => {
      if (!active) return;
      setContacts(cRes.items);
      setTotal(cRes.total);
      setLists(lRes);
      setTags(tRes);
      setSuppressions(sRes);
    });
    return () => {
      active = false;
    };
  }, [profileId, search]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      await api.createContact(profileId, {
        full_name: fullName,
        email: email || undefined,
        phone: phone || undefined,
        company: company || undefined,
        email_opt_in: emailOptIn,
        whatsapp_opt_in: waOptIn,
      });
      setCreateOpen(false);
      setFullName("");
      setEmail("");
      setPhone("");
      setCompany("");
      setMsg("Contact created.");
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to create contact");
    }
  };

  const handleImportCsv = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      const res = await api.importContactsCsv(profileId, {
        csv_content: csvText,
        email_opt_in: true,
        whatsapp_opt_in: true,
      });
      setImportOpen(false);
      setMsg(`Imported ${res.imported} contacts (${res.skipped} skipped).`);
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "CSV import failed");
    }
  };

  const handleExportCsv = async () => {
    try {
      const csv = await api.exportContactsCsv(profileId);
      const blob = new Blob([csv], { type: "text/csv" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `contacts-${profileId.slice(0, 8)}.csv`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Export failed");
    }
  };

  const handleBulk = async (action: string) => {
    if (selectedIds.length === 0) return;
    await api.bulkContacts(profileId, { contact_ids: selectedIds, action });
    setSelectedIds([]);
    await load();
  };

  const openTimeline = async (contactId: string) => {
    const data = await api.getContactTimeline(profileId, contactId);
    setTimeline(data);
  };

  const addSuppression = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      await api.addSuppression(profileId, {
        channel: supChannel,
        identifier: supIdentifier,
        reason: supReason,
      });
      setSupIdentifier("");
      setMsg("Suppression entry recorded.");
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to add suppression");
    }
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Contacts (Mini CRM)</h1>
            <p className="text-sm text-muted-foreground">
              {total} isolated contact(s) with normalized email/phone deduplication and consent tracking.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" size="sm" onClick={() => setImportOpen(true)}>
              <Upload className="mr-1.5 h-4 w-4" />
              Import CSV
            </Button>
            <Button variant="outline" size="sm" onClick={() => void handleExportCsv()}>
              <Download className="mr-1.5 h-4 w-4" />
              Export CSV
            </Button>
            <Button size="sm" onClick={() => setCreateOpen(true)}>
              <Plus className="mr-1.5 h-4 w-4" />
              Add Contact
            </Button>
          </div>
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

        <Tabs defaultValue="directory" className="space-y-4">
          <TabsList>
            <TabsTrigger value="directory">Directory ({total})</TabsTrigger>
            <TabsTrigger value="suppressions">Suppressions & Unsubscribes ({suppressions.length})</TabsTrigger>
          </TabsList>

          <TabsContent value="directory" className="space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <Input
                placeholder="Search name, email, phone, company…"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                className="sm:w-80"
              />
              {selectedIds.length > 0 && (
                <div className="flex items-center gap-2">
                  <span className="text-xs text-muted-foreground">
                    {selectedIds.length} selected
                  </span>
                  <Button size="sm" variant="outline" onClick={() => void handleBulk("opt_out_email")}>
                    Opt-out Email
                  </Button>
                  <Button size="sm" variant="destructive" onClick={() => void handleBulk("delete")}>
                    Delete Selected
                  </Button>
                </div>
              )}
            </div>

            <Card className="border-border">
              <CardContent className="p-0">
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead className="w-10" />
                      <TableHead>Name</TableHead>
                      <TableHead>Email</TableHead>
                      <TableHead>Phone</TableHead>
                      <TableHead>Company</TableHead>
                      <TableHead>Consent</TableHead>
                      <TableHead className="text-right">Actions</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {contacts.length === 0 ? (
                      <TableRow>
                        <TableCell colSpan={7} className="text-center py-8 text-muted-foreground">
                          No contacts in this profile yet.
                        </TableCell>
                      </TableRow>
                    ) : (
                      contacts.map((c) => (
                        <TableRow key={c.id}>
                          <TableCell>
                            <input
                              type="checkbox"
                              checked={selectedIds.includes(c.id)}
                              onChange={(e) =>
                                setSelectedIds((prev) =>
                                  e.target.checked
                                    ? [...prev, c.id]
                                    : prev.filter((x) => x !== c.id)
                                )
                              }
                            />
                          </TableCell>
                          <TableCell className="font-medium">{c.full_name}</TableCell>
                          <TableCell className="font-mono text-xs">{c.email || "—"}</TableCell>
                          <TableCell className="font-mono text-xs">{c.phone || "—"}</TableCell>
                          <TableCell className="text-xs">{c.company || "—"}</TableCell>
                          <TableCell className="space-x-1">
                            <Badge variant={c.email_opt_in ? "default" : "secondary"}>
                              Email: {c.email_opt_in ? "Yes" : "No"}
                            </Badge>
                            <Badge variant={c.whatsapp_opt_in ? "default" : "secondary"}>
                              WA: {c.whatsapp_opt_in ? "Yes" : "No"}
                            </Badge>
                          </TableCell>
                          <TableCell className="text-right space-x-1">
                            <Button
                              size="icon"
                              variant="ghost"
                              className="h-8 w-8"
                              onClick={() => void openTimeline(c.id)}
                            >
                              <Eye className="h-4 w-4" />
                            </Button>
                            <Button
                              size="icon"
                              variant="ghost"
                              className="h-8 w-8 text-rose-600"
                              onClick={() =>
                                void api.deleteContact(profileId, c.id).then(load)
                              }
                            >
                              <Trash2 className="h-4 w-4" />
                            </Button>
                          </TableCell>
                        </TableRow>
                      ))
                    )}
                  </TableBody>
                </Table>
              </CardContent>
            </Card>
          </TabsContent>

          <TabsContent value="suppressions" className="space-y-4">
            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Add Suppression / Unsubscribe Entry</CardTitle>
                <CardDescription>
                  Suppressed recipients are automatically blocked across all campaigns and automations in this profile.
                </CardDescription>
              </CardHeader>
              <CardContent>
                <form onSubmit={addSuppression} className="grid grid-cols-1 md:grid-cols-4 gap-3 items-end">
                  <div className="space-y-1.5">
                    <Label>Channel</Label>
                    <select
                      className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                      value={supChannel}
                      onChange={(e) => setSupChannel(e.target.value)}
                    >
                      <option value="email">Email</option>
                      <option value="whatsapp">WhatsApp</option>
                    </select>
                  </div>
                  <div className="space-y-1.5">
                    <Label>Email or Phone</Label>
                    <Input value={supIdentifier} onChange={(e) => setSupIdentifier(e.target.value)} required />
                  </div>
                  <div className="space-y-1.5">
                    <Label>Reason</Label>
                    <Input value={supReason} onChange={(e) => setSupReason(e.target.value)} />
                  </div>
                  <Button type="submit">Suppress Recipient</Button>
                </form>
              </CardContent>
            </Card>

            <Card className="border-border">
              <CardContent className="p-0">
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Channel</TableHead>
                      <TableHead>Identifier</TableHead>
                      <TableHead>Reason</TableHead>
                      <TableHead>Added</TableHead>
                      <TableHead className="text-right">Action</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {suppressions.map((s) => (
                      <TableRow key={s.id}>
                        <TableCell className="capitalize">{s.channel}</TableCell>
                        <TableCell className="font-mono text-xs">{s.identifier_normalized}</TableCell>
                        <TableCell className="text-xs">{s.reason}</TableCell>
                        <TableCell className="font-mono text-xs">
                          {new Date(s.created_at).toLocaleDateString()}
                        </TableCell>
                        <TableCell className="text-right">
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => void api.removeSuppression(profileId, s.id).then(load)}
                          >
                            Remove
                          </Button>
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </CardContent>
            </Card>
          </TabsContent>
        </Tabs>
      </div>

      {/* Add Contact Dialog */}
      <Dialog open={createOpen} onOpenChange={setCreateOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Add Contact</DialogTitle>
          </DialogHeader>
          <form onSubmit={handleCreate} className="space-y-4">
            <div className="space-y-1.5">
              <Label>Full Name</Label>
              <Input value={fullName} onChange={(e) => setFullName(e.target.value)} required />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label>Email</Label>
                <Input type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
              </div>
              <div className="space-y-1.5">
                <Label>Phone (E.164)</Label>
                <Input placeholder="+15551234567" value={phone} onChange={(e) => setPhone(e.target.value)} />
              </div>
            </div>
            <div className="space-y-1.5">
              <Label>Company</Label>
              <Input value={company} onChange={(e) => setCompany(e.target.value)} />
            </div>
            <div className="flex items-center justify-between">
              <Label>Email Opt-in</Label>
              <Switch checked={emailOptIn} onCheckedChange={setEmailOptIn} />
            </div>
            <div className="flex items-center justify-between">
              <Label>WhatsApp Opt-in</Label>
              <Switch checked={waOptIn} onCheckedChange={setWaOptIn} />
            </div>
            <Button type="submit" className="w-full">Save Contact</Button>
          </form>
        </DialogContent>
      </Dialog>

      {/* CSV Import Dialog */}
      <Dialog open={importOpen} onOpenChange={setImportOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Import Contacts from CSV</DialogTitle>
          </DialogHeader>
          <form onSubmit={handleImportCsv} className="space-y-4">
            <div className="space-y-1.5">
              <Label>CSV Payload (headers: full_name, email, phone, company)</Label>
              <Textarea rows={8} className="font-mono text-xs" value={csvText} onChange={(e) => setCsvText(e.target.value)} />
            </div>
            <Button type="submit" className="w-full">Import Contacts</Button>
          </form>
        </DialogContent>
      </Dialog>

      {/* Contact Activity Timeline Dialog */}
      <Dialog open={Boolean(timeline)} onOpenChange={() => setTimeline(null)}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>{timeline?.contact.full_name}</DialogTitle>
          </DialogHeader>
          {timeline && (
            <div className="space-y-4 text-sm">
              <div className="grid grid-cols-2 gap-2 text-xs">
                <div><span className="text-muted-foreground">Email:</span> {timeline.contact.email || "—"}</div>
                <div><span className="text-muted-foreground">Phone:</span> {timeline.contact.phone || "—"}</div>
                <div><span className="text-muted-foreground">Company:</span> {timeline.contact.company || "—"}</div>
                <div><span className="text-muted-foreground">Source:</span> {timeline.contact.source}</div>
              </div>
              {lists.length > 0 && (
                <div className="flex gap-2 items-center text-xs">
                  <select
                    className="h-8 rounded border border-input bg-background px-2"
                    defaultValue=""
                    onChange={(e) => {
                      if (e.target.value) {
                        void api.addMemberToList(profileId, e.target.value, timeline.contact.id);
                      }
                    }}
                  >
                    <option value="">Add to list…</option>
                    {lists.map((l) => (
                      <option key={l.id} value={l.id}>{l.name}</option>
                    ))}
                  </select>
                  <select
                    className="h-8 rounded border border-input bg-background px-2"
                    defaultValue=""
                    onChange={(e) => {
                      if (e.target.value) {
                        void api.assignTag(profileId, timeline.contact.id, e.target.value).then(() => openTimeline(timeline.contact.id));
                      }
                    }}
                  >
                    <option value="">Assign tag…</option>
                    {tags.map((t) => (
                      <option key={t.id} value={t.id}>{t.name}</option>
                    ))}
                  </select>
                </div>
              )}
              <div className="flex flex-wrap gap-1.5">
                {timeline.tags.map((t) => (
                  <Badge key={t.id} variant="outline">{t.name}</Badge>
                ))}
              </div>
              <div>
                <p className="font-medium text-xs uppercase text-muted-foreground mb-2">
                  Communication History ({timeline.messages.length})
                </p>
                <div className="max-h-56 overflow-y-auto divide-y divide-border">
                  {timeline.messages.length === 0 ? (
                    <p className="text-xs text-muted-foreground py-4">No messages yet.</p>
                  ) : (
                    timeline.messages.map((m) => (
                      <div key={m.id} className="py-2 text-xs flex justify-between">
                        <div>
                          <span className="font-mono uppercase mr-2">{m.channel}</span>
                          <span>{m.subject || m.body_preview || m.status}</span>
                        </div>
                        <Badge variant="outline">{m.status}</Badge>
                      </div>
                    ))
                  )}
                </div>
              </div>
            </div>
          )}
        </DialogContent>
      </Dialog>
    </AppShell>
  );
}
