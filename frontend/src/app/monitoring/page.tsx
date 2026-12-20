"use client";

import React, { useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type { MessageJob, SystemHealth } from "@/lib/types";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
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

export default function MonitoringPage() {
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [jobs, setJobs] = useState<MessageJob[]>([]);

  const load = async () => {
    const [h, j] = await Promise.all([
      api.systemHealth().catch(() => null),
      api.globalJobs().catch(() => []),
    ]);
    setHealth(h);
    setJobs(j);
  };

  useEffect(() => {
    let active = true;
    Promise.all([
      api.systemHealth().catch(() => null),
      api.globalJobs().catch(() => []),
    ]).then(([h, j]) => {
      if (!active) return;
      setHealth(h);
      setJobs(j);
    });
    return () => {
      active = false;
    };
  }, []);

  return (
    <AppShell>
      <div className="space-y-6">
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">System Monitoring</h1>
            <p className="text-sm text-muted-foreground">
              Real-time worker heartbeats, PostgreSQL health, and global job queue status.
            </p>
          </div>
          <Button variant="outline" size="sm" onClick={() => void load()}>
            <RefreshCw className="mr-1.5 h-4 w-4" />
            Refresh
          </Button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          <Card className="border-border">
            <CardHeader className="pb-2">
              <CardTitle className="text-sm">API Server</CardTitle>
            </CardHeader>
            <CardContent className="space-y-1">
              <Badge variant={health?.database_ok ? "default" : "destructive"}>
                {health?.status || "unknown"}
              </Badge>
              <p className="text-xs text-muted-foreground font-mono mt-2">
                Uptime: {health?.uptime_seconds ?? 0}s · Sim: {String(health?.simulation_mode ?? false)}
              </p>
            </CardContent>
          </Card>

          <Card className="md:col-span-2 border-border">
            <CardHeader className="pb-2">
              <CardTitle className="text-sm">Worker Nodes ({health?.workers.length ?? 0})</CardTitle>
              <CardDescription>Heartbeat telemetry from background queue consumers.</CardDescription>
            </CardHeader>
            <CardContent>
              {!health?.workers.length ? (
                <p className="text-xs text-muted-foreground">
                  No active worker heartbeat recorded yet. Start <code>orqio-worker</code> to process jobs.
                </p>
              ) : (
                <div className="space-y-2">
                  {health.workers.map((w) => (
                    <div
                      key={w.worker_id}
                      className="flex items-center justify-between rounded-lg border border-border px-3 py-2 text-xs"
                    >
                      <div>
                        <span className="font-mono font-medium">{w.worker_id}</span>
                        <span className="text-muted-foreground ml-2">({w.hostname})</span>
                      </div>
                      <div className="flex items-center gap-3 font-mono">
                        <span>Active: {w.active_jobs}</span>
                        <span className="text-emerald-600">Done: {w.processed_total}</span>
                        <span className="text-rose-600">Fail: {w.failed_total}</span>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </CardContent>
          </Card>
        </div>

        <Card className="border-border">
          <CardHeader>
            <CardTitle className="text-base">Recent Queue Jobs (All Profiles)</CardTitle>
          </CardHeader>
          <CardContent className="p-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Channel</TableHead>
                  <TableHead>Status</TableHead>
                  <TableHead>Attempts</TableHead>
                  <TableHead>Profile ID</TableHead>
                  <TableHead>Last Error</TableHead>
                  <TableHead>Created</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {jobs.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="text-center py-8 text-muted-foreground">
                      No jobs in queue.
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
                        {j.profile_id.slice(0, 8)}…
                      </TableCell>
                      <TableCell className="text-xs text-rose-600 max-w-xs truncate">
                        {j.last_error || "—"}
                      </TableCell>
                      <TableCell className="font-mono text-xs">
                        {new Date(j.created_at).toLocaleString()}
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
