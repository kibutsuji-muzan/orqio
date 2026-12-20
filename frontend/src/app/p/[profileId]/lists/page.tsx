"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type { ContactList, ContactTag, CustomFieldDef } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Badge } from "@/components/ui/badge";
import { Plus } from "lucide-react";

export default function ListsAndTagsPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [lists, setLists] = useState<ContactList[]>([]);
  const [tags, setTags] = useState<ContactTag[]>([]);
  const [fields, setFields] = useState<CustomFieldDef[]>([]);

  const [listName, setListName] = useState("");
  const [listDesc, setListDesc] = useState("");
  const [tagName, setTagName] = useState("");
  const [fieldKey, setFieldKey] = useState("");
  const [fieldLabel, setFieldLabel] = useState("");

  const load = async () => {
    const [l, t, f] = await Promise.all([
      api.listContactLists(profileId).catch(() => []),
      api.listTags(profileId).catch(() => []),
      api.listCustomFields(profileId).catch(() => []),
    ]);
    setLists(l);
    setTags(t);
    setFields(f);
  };

  useEffect(() => {
    let active = true;
    Promise.all([
      api.listContactLists(profileId).catch(() => []),
      api.listTags(profileId).catch(() => []),
      api.listCustomFields(profileId).catch(() => []),
    ]).then(([l, t, f]) => {
      if (!active) return;
      setLists(l);
      setTags(t);
      setFields(f);
    });
    return () => {
      active = false;
    };
  }, [profileId]);

  const createList = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.createContactList(profileId, { name: listName, description: listDesc });
    setListName("");
    setListDesc("");
    await load();
  };

  const createTag = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.createTag(profileId, { name: tagName });
    setTagName("");
    await load();
  };

  const createField = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.upsertCustomField(profileId, {
      field_key: fieldKey,
      label: fieldLabel,
      field_type: "text",
    });
    setFieldKey("");
    setFieldLabel("");
    await load();
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Lists, Tags & Custom Fields</h1>
          <p className="text-sm text-muted-foreground">
            Organize profile contacts into targetable segments and custom CRM attributes.
          </p>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Contact Lists</CardTitle>
              <CardDescription>Targeted groups for campaigns and list triggers.</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <form onSubmit={createList} className="flex gap-2">
                <Input placeholder="List name" value={listName} onChange={(e) => setListName(e.target.value)} required />
                <Input placeholder="Description" value={listDesc} onChange={(e) => setListDesc(e.target.value)} />
                <Button type="submit" size="sm">
                  <Plus className="h-4 w-4" />
                </Button>
              </form>
              <div className="divide-y divide-border">
                {lists.length === 0 ? (
                  <p className="text-xs text-muted-foreground py-4">No lists created yet.</p>
                ) : (
                  lists.map((l) => (
                    <div key={l.id} className="py-2.5 flex items-center justify-between text-sm">
                      <div>
                        <p className="font-medium">{l.name}</p>
                        <p className="text-xs text-muted-foreground">{l.description}</p>
                      </div>
                      <Badge variant="outline" className="font-mono">
                        {l.member_count} members
                      </Badge>
                    </div>
                  ))
                )}
              </div>
            </CardContent>
          </Card>

          <Card className="border-border">
            <CardHeader>
              <CardTitle className="text-base">Contact Tags</CardTitle>
              <CardDescription>Labels used for workflow triggers and segmentation.</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <form onSubmit={createTag} className="flex gap-2">
                <Input placeholder="Tag name (e.g. vip, welcomed)" value={tagName} onChange={(e) => setTagName(e.target.value)} required />
                <Button type="submit" size="sm">
                  <Plus className="h-4 w-4" />
                </Button>
              </form>
              <div className="flex flex-wrap gap-2">
                {tags.length === 0 ? (
                  <p className="text-xs text-muted-foreground">No tags created yet.</p>
                ) : (
                  tags.map((t) => (
                    <Badge key={t.id} variant="outline" className="px-3 py-1">
                      {t.name}
                    </Badge>
                  ))
                )}
              </div>
            </CardContent>
          </Card>
        </div>

        <Card className="border-border">
          <CardHeader>
            <CardTitle className="text-base">Custom Contact Fields</CardTitle>
            <CardDescription>Define profile-specific contact properties usable in template variables.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <form onSubmit={createField} className="grid grid-cols-1 sm:grid-cols-3 gap-3 items-end">
              <div className="space-y-1.5">
                <Label>Field Key</Label>
                <Input placeholder="plan_tier" value={fieldKey} onChange={(e) => setFieldKey(e.target.value)} required />
              </div>
              <div className="space-y-1.5">
                <Label>Display Label</Label>
                <Input placeholder="Plan Tier" value={fieldLabel} onChange={(e) => setFieldLabel(e.target.value)} required />
              </div>
              <Button type="submit">Add Custom Field</Button>
            </form>
            <div className="flex flex-wrap gap-2">
              {fields.map((f) => (
                <Badge key={f.id} variant="secondary" className="font-mono text-xs">
                  {`{{${f.field_key}}}`} · {f.label}
                </Badge>
              ))}
            </div>
          </CardContent>
        </Card>
      </div>
    </AppShell>
  );
}
