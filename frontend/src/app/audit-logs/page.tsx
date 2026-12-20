"use client";

import React, { useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type { AuditLog } from "@/lib/types";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

export default function AuditLogsPage() {
  const [logs, setLogs] = useState<AuditLog[]>([]);
  const [query, setQuery] = useState("");

  useEffect(() => {
    api.systemActivity().then(setLogs).catch(() => setLogs([]));
  }, []);

  const filtered = logs.filter(
    (l) =>
      !query.trim() ||
      l.action.toLowerCase().includes(query.toLowerCase()) ||
      l.resource_type.toLowerCase().includes(query.toLowerCase())
  );

  return (
    <AppShell>
      <div className="space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Audit Logs</h1>
            <p className="text-sm text-muted-foreground">
              Security and administrative trail across authentication, profiles, and integrations.
            </p>
          </div>
          <Input
            placeholder="Filter by action or resource…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="sm:w-72"
          />
        </div>

        <Card className="border-border">
          <CardContent className="p-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Action</TableHead>
                  <TableHead>Resource</TableHead>
                  <TableHead>Profile</TableHead>
                  <TableHead>Metadata</TableHead>
                  <TableHead>Timestamp</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {filtered.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={5} className="text-center py-8 text-muted-foreground">
                      No audit records found.
                    </TableCell>
                  </TableRow>
                ) : (
                  filtered.map((l) => (
                    <TableRow key={l.id}>
                      <TableCell>
                        <Badge variant="outline" className="font-mono text-xs">
                          {l.action}
                        </Badge>
                      </TableCell>
                      <TableCell className="text-xs">{l.resource_type}</TableCell>
                      <TableCell className="font-mono text-xs">
                        {l.profile_id ? `${l.profile_id.slice(0, 8)}…` : "Global"}
                      </TableCell>
                      <TableCell className="font-mono text-xs max-w-xs truncate text-muted-foreground">
                        {JSON.stringify(l.metadata_json)}
                      </TableCell>
                      <TableCell className="font-mono text-xs">
                        {new Date(l.created_at).toLocaleString()}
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
