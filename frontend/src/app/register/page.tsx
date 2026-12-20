"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { zodResolver } from "@hookform/resolvers/zod";
import { api, ApiClientError } from "@/lib/api";
import { useApp } from "@/components/providers";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

const registerSchema = z.object({
  full_name: z.string().min(2, "Full name is required"),
  email: z.string().email("Enter a valid email address"),
  password: z.string().min(8, "Password must be at least 8 characters"),
});

type RegisterValues = z.infer<typeof registerSchema>;

export default function RegisterPage() {
  const router = useRouter();
  const { refreshSession } = useApp();
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [hasUsers, setHasUsers] = useState(false);

  const form = useForm<RegisterValues>({
    resolver: zodResolver(registerSchema),
    defaultValues: { full_name: "", email: "", password: "" },
  });

  useEffect(() => {
    api.setupStatus().then((s) => setHasUsers(s.has_users)).catch(() => null);
  }, []);

  const onSubmit = async (values: RegisterValues) => {
    setErrorMsg(null);
    try {
      await api.register(values);
      await refreshSession();
      router.push("/overview");
    } catch (err) {
      setErrorMsg(
        err instanceof ApiClientError ? err.message : "Registration failed"
      );
    }
  };

  return (
    <div className="min-h-screen flex items-center justify-center bg-background p-4">
      <div className="w-full max-w-md space-y-6">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-primary text-primary-foreground font-mono font-bold">
            OQ
          </div>
          <div>
            <h1 className="text-xl font-semibold tracking-tight">
              {hasUsers ? "Create Account" : "Provision Root Administrator"}
            </h1>
            <p className="text-xs text-muted-foreground">
              Orqio Self-Hosted Communication Automation OS
            </p>
          </div>
        </div>

        <Card className="border-border">
          <CardHeader>
            <CardTitle>
              {hasUsers ? "Register User" : "Initial Administrator Setup"}
            </CardTitle>
            <CardDescription>
              {hasUsers
                ? "Create your operator account."
                : "The first account created on this VPS becomes the Super Administrator."}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={form.handleSubmit(onSubmit)} className="space-y-4">
              {errorMsg && (
                <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-sm text-rose-600 dark:text-rose-400">
                  {errorMsg}
                </div>
              )}
              <div className="space-y-2">
                <Label htmlFor="full_name">Full name</Label>
                <Input id="full_name" placeholder="Alex Mercer" {...form.register("full_name")} />
                {form.formState.errors.full_name && (
                  <p className="text-xs text-rose-600">{form.formState.errors.full_name.message}</p>
                )}
              </div>
              <div className="space-y-2">
                <Label htmlFor="email">Email address</Label>
                <Input id="email" type="email" placeholder="admin@company.com" {...form.register("email")} />
                {form.formState.errors.email && (
                  <p className="text-xs text-rose-600">{form.formState.errors.email.message}</p>
                )}
              </div>
              <div className="space-y-2">
                <Label htmlFor="password">Password (min 8 chars)</Label>
                <Input id="password" type="password" {...form.register("password")} />
                {form.formState.errors.password && (
                  <p className="text-xs text-rose-600">{form.formState.errors.password.message}</p>
                )}
              </div>
              <Button type="submit" className="w-full" disabled={form.formState.isSubmitting}>
                {form.formState.isSubmitting ? "Creating account…" : "Create account"}
              </Button>
            </form>
            <div className="mt-4 pt-4 border-t border-border text-center text-xs text-muted-foreground">
              Already have an account?{" "}
              <Link href="/login" className="text-primary font-medium hover:underline">
                Sign in
              </Link>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
