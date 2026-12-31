"use client";

import React, { useState } from "react";
import Link from "next/link";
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
  email: z.string().email("Enter a valid email"),
});

export default function ForgotPasswordPage() {
  const [result, setResult] = useState<{ message: string; token?: string } | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const form = useForm<z.infer<typeof schema>>({
    resolver: zodResolver(schema),
    defaultValues: { email: "" },
  });

  const onSubmit = async (vals: z.infer<typeof schema>) => {
    setErrorMsg(null);
    try {
      const res = await api.forgotPassword(vals.email);
      setResult({ message: res.message, token: res.simulation_reset_token });
    } catch (err) {
      setErrorMsg(err instanceof ApiClientError ? err.message : "Request failed");
    }
  };

  return (
    <div className="min-h-screen flex items-center justify-center bg-background p-4">
      <div className="w-full max-w-md space-y-6">
        <OrqioLogo className="h-8 w-auto" />
        <Card className="border-border">
        <CardHeader>
          <CardTitle>Forgot Password</CardTitle>
          <CardDescription>
            Enter your account email to generate a password reset token.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          {errorMsg && (
            <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-sm text-rose-600">
              {errorMsg}
            </div>
          )}
          {result ? (
            <div className="space-y-3 rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3 text-sm">
              <p>{result.message}</p>
              {result.token && (
                <div className="space-y-1">
                  <p className="text-xs text-muted-foreground">Simulation mode token:</p>
                  <code className="block break-all rounded bg-background p-2 font-mono text-xs">
                    {result.token}
                  </code>
                  <Link
                    href={`/reset-password?token=${encodeURIComponent(result.token)}`}
                    className="inline-block text-xs font-medium text-primary hover:underline"
                  >
                    Proceed to Reset Password →
                  </Link>
                </div>
              )}
            </div>
          ) : (
            <form onSubmit={form.handleSubmit(onSubmit)} className="space-y-4">
              <div className="space-y-2">
                <Label htmlFor="email">Email address</Label>
                <Input id="email" type="email" {...form.register("email")} />
              </div>
              <Button type="submit" className="w-full" disabled={form.formState.isSubmitting}>
                Send reset instructions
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
      </div>
    </div>
  );
}
