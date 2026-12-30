"use client";

import { useEffect } from "react";
import { useRouter } from "next/navigation";
import { useApp } from "@/components/providers";

export default function ProfileRootRedirectPage() {
  const router = useRouter();
  const { activeProfile, profiles, loading } = useApp();

  useEffect(() => {
    if (loading) return;
    const target = activeProfile?.id || profiles[0]?.id;
    if (target) {
      router.replace(`/p/${target}`);
    } else {
      router.replace("/profiles");
    }
  }, [loading, activeProfile?.id, profiles, router]);

  return null;
}
