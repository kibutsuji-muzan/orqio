"use client";

import { useEffect } from "react";
import { useRouter } from "next/navigation";
import { useApp } from "@/components/providers";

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
    <div className="min-h-screen flex items-center justify-center bg-background text-sm text-muted-foreground">
      Redirecting to Orqio workspace…
    </div>
  );
}
