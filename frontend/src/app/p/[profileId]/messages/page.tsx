"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api } from "@/lib/api";
import type { MessageRecord } from "@/lib/types";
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

export default function MessagesPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [channel, setChannel] = useState<string>("");
  const [messages, setMessages] = useState<MessageRecord[]>([]);

  useEffect(() => {
    api
      .profileMessages(profileId, channel || undefined)
      .then(setMessages)
      .catch(() => setMessages([]));
  }, [profileId, channel]);

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Message History</h1>
            <p className="text-sm text-muted-foreground">
              Provider-reported outbound dispatches and inbound WhatsApp messages for this profile.
            </p>
          </div>
          <div className="flex gap-2">
            {[
              { label: "All", val: "" },
              { label: "Email", val: "email" },
              { label: "WhatsApp", val: "whatsapp" },
            ].map((f) => (
              <Button
                key={f.label}
                size="sm"
                variant={channel === f.val ? "default" : "outline"}
                onClick={() => setChannel(f.val)}
              >
                {f.label}
              </Button>
            ))}
          </div>
        </div>

        <Card className="border-border">
          <CardContent className="p-0">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Channel / Dir</TableHead>
                  <TableHead>Recipient</TableHead>
                  <TableHead>Subject / Preview</TableHead>
                  <TableHead>Provider</TableHead>
                  <TableHead>Status</TableHead>
                  <TableHead>Timestamp</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {messages.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="text-center py-8 text-muted-foreground">
                      No messages recorded yet.
                    </TableCell>
                  </TableRow>
                ) : (
                  messages.map((m) => (
                    <TableRow key={m.id}>
                      <TableCell className="text-xs uppercase font-mono">
                        {m.channel} · {m.direction}
                      </TableCell>
                      <TableCell className="font-mono text-xs">{m.to_address}</TableCell>
                      <TableCell className="text-xs max-w-xs truncate">
                        {m.subject || m.body_preview || "—"}
                        {m.error_message && (
                          <span className="block text-rose-600">{m.error_message}</span>
                        )}
                      </TableCell>
                      <TableCell className="text-xs font-mono">{m.provider}</TableCell>
                      <TableCell>
                        <Badge
                          variant={
                            m.status === "failed"
                              ? "destructive"
                              : m.status === "delivered" || m.status === "read"
                              ? "default"
                              : "secondary"
                          }
                        >
                          {m.status}
                        </Badge>
                      </TableCell>
                      <TableCell className="font-mono text-xs">
                        {new Date(m.created_at).toLocaleString()}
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
