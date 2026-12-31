"use client";

import { useEffect } from "react";
import { useRouter } from "next/navigation";
import { useApp } from "@/components/providers";
import { OrqioMark } from "@/components/orqio-logo";

export default function HomePage() {
  const router = useRouter();
  const { user, loading, profiles } = useApp();

  useEffect(() => {
    if (loading) return;
    if (!user) {
      router.replace("/login");
      return;
    }
    if (user.global_role === "super_admin" || user.global_role === "admin") {
      router.replace("/overview");
    } else if (profiles[0]) {
      router.replace(`/p/${profiles[0].id}`);
    } else {
      router.replace("/profiles");
    }
  }, [loading, user, profiles, router]);

  return (
    <div className="min-h-screen flex flex-col items-center justify-center gap-3 bg-background text-sm text-muted-foreground">
      <OrqioMark className="h-10 w-10 animate-pulse" />
      <span>Redirecting to Orqio workspace…</span>
    </div>
  );
}
