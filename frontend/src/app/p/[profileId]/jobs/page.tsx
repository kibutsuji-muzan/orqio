"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type { MessageJob } from "@/lib/types";
import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { RefreshCw } from "lucide-react";

export default function ProfileJobsPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [jobs, setJobs] = useState<MessageJob[]>([]);

  const load = async () => {
    setJobs(await api.profileJobs(profileId).catch(() => []));
  };

  useEffect(() => {
    let active = true;
    api
      .profileJobs(profileId)
      .then((list) => {
        if (active) setJobs(list);
      })
      .catch(() => {
        if (active) setJobs([]);
      });
    return () => {
      active = false;
    };
  }, [profileId]);

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Scheduled & Queued Jobs</h1>
            <p className="text-sm text-muted-foreground">
              Persistent PostgreSQL job queue scoped to this profile.
            </p>
          </div>
          <Button variant="outline" size="sm" onClick={() => void load()}>
            <RefreshCw className="mr-1.5 h-4 w-4" />
            Refresh
          </Button>
        </div>

        <Card className="border-border">
          <CardContent className="p-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Channel</TableHead>
                  <TableHead>Status</TableHead>
                  <TableHead>Attempts</TableHead>
                  <TableHead>Scheduled For</TableHead>
                  <TableHead>Last Error</TableHead>
                  <TableHead className="text-right">Action</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {jobs.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="text-center py-8 text-muted-foreground">
                      No jobs queued for this profile.
                    </TableCell>
                  </TableRow>
                ) : (
                  jobs.map((j) => (
                    <TableRow key={j.id}>
                      <TableCell className="capitalize">{j.channel}</TableCell>
                      <TableCell>
                        <Badge
                          variant={
                            j.status === "completed"
                              ? "default"
                              : j.status === "dead_letter" || j.status === "failed"
                              ? "destructive"
                              : "secondary"
                          }
                        >
                          {j.status}
                        </Badge>
                      </TableCell>
                      <TableCell className="font-mono text-xs">
                        {j.attempts}/{j.max_attempts}
                      </TableCell>
                      <TableCell className="font-mono text-xs">
                        {new Date(j.scheduled_at).toLocaleString()}
                      </TableCell>
                      <TableCell className="text-xs text-rose-600 max-w-xs truncate">
                        {j.last_error || "—"}
                      </TableCell>
                      <TableCell className="text-right">
                        {(j.status === "pending" || j.status === "failed") && (
                          <Button
                            size="sm"
                            variant="outline"
                            onClick={() => void api.cancelProfileJob(profileId, j.id).then(load)}
                          >
                            Cancel
                          </Button>
                        )}
                      </TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      </div>
    </AppShell>
  );
}
