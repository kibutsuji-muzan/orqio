"use client";

import React, { useState } from "react";
import { useRouter } from "next/navigation";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { zodResolver } from "@hookform/resolvers/zod";
import { AppShell } from "@/components/app-shell";
import { useApp } from "@/components/providers";
import { api, ApiClientError } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

const schema = z.object({
  name: z.string().min(2, "Profile name is required"),
  description: z.string().optional(),
  profile_type: z.enum(["business", "brand", "client", "department", "project", "account"]),
  timezone: z.string().min(1),
});

export default function NewProfilePage() {
  const router = useRouter();
  const { refreshProfiles, selectProfile } = useApp();
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const form = useForm<z.infer<typeof schema>>({
    resolver: zodResolver(schema),
    defaultValues: {
      name: "",
      description: "",
      profile_type: "business",
      timezone: "UTC",
    },
  });

  const onSubmit = async (vals: z.infer<typeof schema>) => {
    setErrorMsg(null);
    try {
      const created = await api.createProfile(vals);
      await refreshProfiles();
      await selectProfile(created.id);
      router.push(`/p/${created.id}`);
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Failed to create profile");
    }
  };

  return (
    <AppShell>
      <div className="max-w-xl mx-auto space-y-6">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Create Profile</h1>
          <p className="text-sm text-muted-foreground">
            Provision an isolated workspace for a business, brand, client, or project.
          </p>
        </div>

        <Card className="border-border">
          <CardHeader>
            <CardTitle>Workspace Details</CardTitle>
            <CardDescription>
              All contacts, templates, credentials, and workflows inside this profile stay strictly isolated.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={form.handleSubmit(onSubmit)} className="space-y-4">
              {errorMsg && (
                <div className="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-sm text-rose-600">
                  {errorMsg}
                </div>
              )}
              <div className="space-y-2">
                <Label htmlFor="name">Profile Name</Label>
                <Input id="name" placeholder="Business One" {...form.register("name")} />
                {form.formState.errors.name && (
                  <p className="text-xs text-rose-600">{form.formState.errors.name.message}</p>
                )}
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="space-y-2">
                  <Label htmlFor="profile_type">Profile Type</Label>
                  <select
                    id="profile_type"
                    className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                    {...form.register("profile_type")}
                  >
                    <option value="business">Business</option>
                    <option value="brand">Brand</option>
                    <option value="client">Client</option>
                    <option value="department">Marketing Department</option>
                    <option value="project">Project</option>
                    <option value="account">Communication Account</option>
                  </select>
                </div>
                <div className="space-y-2">
                  <Label htmlFor="timezone">Timezone</Label>
                  <Input id="timezone" placeholder="UTC" {...form.register("timezone")} />
                </div>
              </div>
              <div className="space-y-2">
                <Label htmlFor="description">Description</Label>
                <Textarea
                  id="description"
                  placeholder="Primary outbound & WhatsApp support workspace"
                  {...form.register("description")}
                />
              </div>
              <div className="flex justify-end gap-2 pt-2">
                <Button type="button" variant="outline" onClick={() => router.back()}>
                  Cancel
                </Button>
                <Button type="submit" disabled={form.formState.isSubmitting}>
                  {form.formState.isSubmitting ? "Creating…" : "Create Profile"}
                </Button>
              </div>
            </form>
          </CardContent>
        </Card>
      </div>
    </AppShell>
  );
}
