"use client";

import React, { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { AppShell } from "@/components/app-shell";
import { useApp } from "@/components/providers";
import { api, ApiClientError } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import {
  Archive,
  ArrowRight,
  Download,
  Plus,
  Power,
  Trash2,
  Upload,
} from "lucide-react";

export default function ProfilesPage() {
  const router = useRouter();
  const { profiles, refreshProfiles, selectProfile, user } = useApp();
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const isAdmin =
    user?.global_role === "super_admin" || user?.global_role === "admin";

  const toggleStatus = async (id: string, current: string) => {
    setErrorMsg(null);
    const next = current === "active" ? "inactive" : "active";
    try {
      await api.updateProfile(id, { status: next });
      await refreshProfiles();
      setStatusMsg(`Profile status updated to ${next}.`);
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Failed to update profile");
    }
  };

  const archiveProfile = async (id: string) => {
    setErrorMsg(null);
    try {
      await api.updateProfile(id, { status: "archived" });
      await refreshProfiles();
      setStatusMsg("Profile archived.");
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Failed to archive profile");
    }
  };

  const deleteProfile = async (id: string, name: string) => {
    if (!confirm(`Permanently delete profile "${name}" and all its isolated data?`)) return;
    setErrorMsg(null);
    try {
      await api.deleteProfile(id);
      await refreshProfiles();
      setStatusMsg(`Deleted profile "${name}".`);
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Failed to delete profile");
    }
  };

  const exportProfile = async (id: string, slug: string) => {
    try {
      const data = await api.exportProfile(id);
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `orqio-profile-${slug}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Export failed");
    }
  };

  const handleImportFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const json = JSON.parse(text);
      await api.importProfile(json);
      await refreshProfiles();
      setStatusMsg("Profile imported successfully.");
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Import failed");
    }
    e.target.value = "";
  };

  return (
    <AppShell>
      <div className="space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Profiles</h1>
            <p className="text-sm text-muted-foreground">
              Each profile is an isolated workspace with its own email, WhatsApp, CRM, templates, and automations.
            </p>
          </div>
          {isAdmin && (
            <div className="flex items-center gap-2">
              <label className="cursor-pointer inline-flex items-center justify-center rounded-lg border border-border bg-background hover:bg-muted h-7 px-2.5 text-[0.8rem] font-medium">
                <input
                  type="file"
                  accept="application/json"
                  className="hidden"
                  onChange={handleImportFile}
                />
                <Upload className="mr-1.5 h-3.5 w-3.5" />
                Import JSON
              </label>
              <Button size="sm" render={<Link href="/profiles/new" />} nativeButton={false}>
                <Plus className="mr-1.5 h-4 w-4" />
                Create Profile
              </Button>
            </div>
          )}
        </div>

        {statusMsg && (
          <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-sm text-emerald-700 dark:text-emerald-300">
            {statusMsg}
          </div>
        )}
        {errorMsg && (
          <div className="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-sm text-rose-600">
            {errorMsg}
          </div>
        )}

        {profiles.length === 0 ? (
          <Card className="border-border">
            <CardContent className="py-12 text-center space-y-3">
              <p className="text-base font-medium">No profiles created yet</p>
              <p className="text-sm text-muted-foreground max-w-md mx-auto">
                Create your first business, brand, or client workspace to connect Gmail and WhatsApp integrations.
              </p>
              {isAdmin && (
                <Button render={<Link href="/profiles/new" />} nativeButton={false}>
                  <Plus className="mr-1.5 h-4 w-4" />
                  Create First Profile
                </Button>
              )}
            </CardContent>
          </Card>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            {profiles.map((p) => (
              <Card key={p.id} className="border-border flex flex-col justify-between">
                <CardHeader>
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <CardTitle className="text-base truncate">{p.name}</CardTitle>
                      <CardDescription className="capitalize">
                        {p.profile_type} · {p.timezone}
                      </CardDescription>
                    </div>
                    <Badge
                      variant={
                        p.status === "active"
                          ? "default"
                          : p.status === "archived"
                          ? "outline"
                          : "secondary"
                      }
                    >
                      {p.status}
                    </Badge>
                  </div>
                </CardHeader>
                <CardContent className="space-y-4">
                  <p className="text-xs text-muted-foreground line-clamp-2 min-h-8">
                    {p.description || "Isolated communication automation workspace."}
                  </p>
                  <div className="flex flex-wrap items-center gap-2 pt-2 border-t border-border">
                    <Button
                      size="sm"
                      onClick={() => {
                        void selectProfile(p.id);
                        router.push(`/p/${p.id}`);
                      }}
                    >
                      Open Workspace
                      <ArrowRight className="ml-1.5 h-3.5 w-3.5" />
                    </Button>
                    <Button
                      size="icon"
                      variant="outline"
                      className="h-8 w-8"
                      title={p.status === "active" ? "Deactivate" : "Activate"}
                      onClick={() => void toggleStatus(p.id, p.status)}
                    >
                      <Power className="h-3.5 w-3.5" />
                    </Button>
                    <Button
                      size="icon"
                      variant="outline"
                      className="h-8 w-8"
                      title="Export JSON"
                      onClick={() => void exportProfile(p.id, p.slug)}
                    >
                      <Download className="h-3.5 w-3.5" />
                    </Button>
                    <Button
                      size="icon"
                      variant="outline"
                      className="h-8 w-8"
                      title="Archive"
                      onClick={() => void archiveProfile(p.id)}
                    >
                      <Archive className="h-3.5 w-3.5" />
                    </Button>
                    {isAdmin && (
                      <Button
                        size="icon"
                        variant="ghost"
                        className="h-8 w-8 text-rose-600 hover:text-rose-700"
                        title="Delete"
                        onClick={() => void deleteProfile(p.id, p.name)}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    )}
                  </div>
                </CardContent>
              </Card>
            ))}
          </div>
        )}
      </div>
    </AppShell>
  );
}
