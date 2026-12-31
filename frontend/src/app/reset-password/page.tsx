"use client";

import React, { Suspense, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { zodResolver } from "@hookform/resolvers/zod";
import { api, ApiClientError } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { OrqioLogo } from "@/components/orqio-logo";

const schema = z.object({
  token: z.string().min(8, "Reset token is required"),
  new_password: z.string().min(8, "Password must be at least 8 characters"),
});

function ResetForm() {
  const router = useRouter();
  const params = useSearchParams();
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  const form = useForm<z.infer<typeof schema>>({
    resolver: zodResolver(schema),
    defaultValues: { token: params.get("token") || "", new_password: "" },
  });

  const onSubmit = async (vals: z.infer<typeof schema>) => {
    setErrorMsg(null);
    try {
      await api.resetPassword(vals.token, vals.new_password);
      setDone(true);
      setTimeout(() => router.push("/login"), 1200);
    } catch (err) {
      setErrorMsg(err instanceof ApiClientError ? err.message : "Reset failed");
    }
  };

  return (
    <Card className="w-full max-w-md border-border">
      <CardHeader>
        <CardTitle>Reset Password</CardTitle>
        <CardDescription>Choose a new password for your Orqio account.</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        {errorMsg && (
          <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-sm text-rose-600">
            {errorMsg}
          </div>
        )}
        {done ? (
          <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3 text-sm">
            Password updated! Redirecting to login…
          </div>
        ) : (
          <form onSubmit={form.handleSubmit(onSubmit)} className="space-y-4">
            <div className="space-y-2">
              <Label htmlFor="token">Reset token</Label>
              <Input id="token" {...form.register("token")} />
            </div>
            <div className="space-y-2">
              <Label htmlFor="new_password">New password</Label>
              <Input id="new_password" type="password" {...form.register("new_password")} />
            </div>
            <Button type="submit" className="w-full" disabled={form.formState.isSubmitting}>
              Reset password
            </Button>
          </form>
        )}
        <div className="text-center text-xs text-muted-foreground">
          <Link href="/login" className="text-primary hover:underline">
            Back to Sign in
          </Link>
        </div>
      </CardContent>
    </Card>
  );
}

export default function ResetPasswordPage() {
  return (
    <div className="min-h-screen flex items-center justify-center bg-background p-4">
      <div className="w-full max-w-md space-y-6">
        <OrqioLogo className="h-8 w-auto" />
        <Suspense fallback={<div className="text-sm text-muted-foreground">Loading…</div>}>
          <ResetForm />
        </Suspense>
      </div>
    </div>
  );
}
