"use client";

import { use, useEffect } from "react";
import { useRouter } from "next/navigation";

export default function ProfileIntegrationsRedirectPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const router = useRouter();

  useEffect(() => {
    router.replace(`/p/${profileId}/integrations/email`);
  }, [profileId, router]);

  return null;
}
