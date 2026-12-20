"use client";

import React, { use, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { api, ApiClientError } from "@/lib/api";
import type {
  AutomationExecStep,
  AutomationRun,
  AutomationStep,
  AutomationWorkflow,
  Contact,
} from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Copy, FlaskConical, Pause, Play, Plus, Trash2 } from "lucide-react";

const DEFAULT_STEPS: AutomationStep[] = [
  {
    step_order: 1,
    step_key: "check_email",
    name: "Check Email Opt-In",
    step_type: "condition",
    config_json: { condition_type: "email_available" },
    branch_true_key: "send_welcome",
    branch_false_key: "stop_flow",
  },
  {
    step_order: 2,
    step_key: "send_welcome",
    name: "Send Welcome Email",
    step_type: "action",
    config_json: {
      action_type: "send_email",
      subject: "Welcome {{name}}",
      text_body: "Hi {{name}}, thanks for connecting with us!",
    },
    next_step_key: "wait_step",
  },
  {
    step_order: 3,
    step_key: "wait_step",
    name: "Wait 60 Seconds",
    step_type: "wait",
    config_json: { duration_seconds: 60 },
    next_step_key: "tag_welcomed",
  },
  {
    step_order: 4,
    step_key: "tag_welcomed",
    name: "Add Welcomed Tag",
    step_type: "action",
    config_json: { action_type: "add_tag", tag_name: "welcomed" },
    next_step_key: "stop_flow",
  },
  {
    step_order: 5,
    step_key: "stop_flow",
    name: "Complete Workflow",
    step_type: "stop",
    config_json: {},
  },
];

export default function AutomationsPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);
  const [workflows, setWorkflows] = useState<AutomationWorkflow[]>([]);
  const [runs, setRuns] = useState<AutomationRun[]>([]);
  const [contacts, setContacts] = useState<Contact[]>([]);

  // Builder state
  const [editingId, setEditingId] = useState<string | null>(null);
  const [name, setName] = useState("Welcome Sequence");
  const [description, setDescription] = useState("Email + wait + tag onboarding flow");
  const [triggerType, setTriggerType] = useState("contact_created");
  const [status, setStatus] = useState("active");
  const [steps, setSteps] = useState<AutomationStep[]>(DEFAULT_STEPS);

  // Execute modal state
  const [testWfId, setTestWfId] = useState<string | null>(null);
  const [testContactId, setTestContactId] = useState("");
  const [runSteps, setRunSteps] = useState<AutomationExecStep[] | null>(null);

  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = async () => {
    const [w, r, c] = await Promise.all([
      api.listAutomations(profileId).catch(() => []),
      api.listAutomationRuns(profileId).catch(() => []),
      api.listContacts(profileId, { limit: 100 }).catch(() => ({ items: [], total: 0 })),
    ]);
    setWorkflows(w);
    setRuns(r);
    setContacts(c.items);
    if (!testContactId && c.items[0]) {
      setTestContactId(c.items[0].id);
    }
  };

  useEffect(() => {
    let active = true;
    Promise.all([
      api.listAutomations(profileId).catch(() => []),
      api.listAutomationRuns(profileId).catch(() => []),
      api.listContacts(profileId, { limit: 100 }).catch(() => ({ items: [], total: 0 })),
    ]).then(([w, r, c]) => {
      if (!active) return;
      setWorkflows(w);
      setRuns(r);
      setContacts(c.items);
      if (c.items[0]) {
        setTestContactId((prev) => prev || c.items[0].id);
      }
    });
    return () => {
      active = false;
    };
  }, [profileId]);

  const saveWorkflow = async (e: React.FormEvent) => {
    e.preventDefault();
    setMsg(null);
    setErr(null);
    try {
      const normalizedSteps = steps.map((s, idx) => ({
        ...s,
        step_order: idx + 1,
      }));
      if (editingId) {
        await api.updateAutomation(profileId, editingId, {
          name,
          description,
          trigger_type: triggerType,
          status,
          steps: normalizedSteps,
        });
        setMsg("Workflow updated.");
      } else {
        await api.createAutomation(profileId, {
          name,
          description,
          trigger_type: triggerType,
          status,
          steps: normalizedSteps,
        });
        setMsg("Workflow created.");
      }
      setEditingId(null);
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Failed to save workflow");
    }
  };

  const loadIntoEditor = async (wfId: string) => {
    const detail = await api.getAutomation(profileId, wfId);
    setEditingId(detail.workflow.id);
    setName(detail.workflow.name);
    setDescription(detail.workflow.description);
    setTriggerType(detail.workflow.trigger_type);
    setStatus(detail.workflow.status);
    setSteps(detail.steps.length ? detail.steps : DEFAULT_STEPS);
  };

  const addStep = () => {
    const idx = steps.length + 1;
    setSteps([
      ...steps,
      {
        step_order: idx,
        step_key: `step_${idx}`,
        name: `Step ${idx}`,
        step_type: "action",
        config_json: { action_type: "add_tag", tag_name: "engaged" },
      },
    ]);
  };

  const runWorkflow = async (isDryRun: boolean) => {
    if (!testWfId) return;
    setMsg(null);
    setErr(null);
    try {
      const run = await api.executeAutomation(profileId, testWfId, {
        contact_id: testContactId || undefined,
        is_dry_run: isDryRun,
      });
      setTestWfId(null);
      setMsg(
        `${isDryRun ? "Dry-run" : "Execution"} started (${run.status}) — run ID ${run.id.slice(0, 8)}`
      );
      await load();
    } catch (e) {
      setErr(e instanceof ApiClientError ? e.message : "Execution failed");
    }
  };

  const inspectRun = async (runId: string) => {
    const s = await api.listRunSteps(profileId, runId);
    setRunSteps(s);
  };

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Automation Workflows</h1>
          <p className="text-sm text-muted-foreground">
            Build stateful multi-step workflows with triggers, conditions, actions, persistent waits, and dry-run testing.
          </p>
        </div>

        {msg && (
          <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-sm text-emerald-700 dark:text-emerald-300">
            {msg}
          </div>
        )}
        {err && (
          <div className="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-sm text-rose-600">
            {err}
          </div>
        )}

        <div className="grid grid-cols-1 lg:grid-cols-5 gap-6">
          {/* Workflow Builder */}
          <Card className="lg:col-span-3 border-border">
            <CardHeader>
              <CardTitle className="text-base">
                {editingId ? "Edit Workflow" : "Step-Based Workflow Builder"}
              </CardTitle>
              <CardDescription>
                Supports manual, scheduled, CRM events, incoming WhatsApp, and API triggers.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form onSubmit={saveWorkflow} className="space-y-4">
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                  <div className="space-y-1">
                    <Label>Workflow Name</Label>
                    <Input value={name} onChange={(e) => setName(e.target.value)} required />
                  </div>
                  <div className="space-y-1">
                    <Label>Trigger</Label>
                    <select
                      className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                      value={triggerType}
                      onChange={(e) => setTriggerType(e.target.value)}
                    >
                      <option value="manual">Manual execution</option>
                      <option value="scheduled_once">One-time scheduled</option>
                      <option value="scheduled_recurring">Recurring schedule</option>
                      <option value="contact_created">New contact created</option>
                      <option value="contact_added_to_list">Contact added to list</option>
                      <option value="contact_tagged">Contact tagged</option>
                      <option value="incoming_whatsapp">Incoming WhatsApp message</option>
                      <option value="incoming_webhook">Incoming webhook</option>
                      <option value="api_event">API-triggered event</option>
                    </select>
                  </div>
                  <div className="space-y-1">
                    <Label>Status</Label>
                    <select
                      className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                      value={status}
                      onChange={(e) => setStatus(e.target.value)}
                    >
                      <option value="active">Active</option>
                      <option value="inactive">Inactive</option>
                      <option value="paused">Paused</option>
                    </select>
                  </div>
                </div>
                <div className="space-y-1">
                  <Label>Description</Label>
                  <Input value={description} onChange={(e) => setDescription(e.target.value)} />
                </div>

                <div className="space-y-2">
                  <div className="flex items-center justify-between">
                    <Label>Workflow Steps ({steps.length})</Label>
                    <Button type="button" size="sm" variant="outline" onClick={addStep}>
                      <Plus className="mr-1 h-3.5 w-3.5" />
                      Add Step
                    </Button>
                  </div>
                  <div className="space-y-2.5">
                    {steps.map((s, idx) => (
                      <div
                        key={s.step_key + idx}
                        className="rounded-lg border border-border p-3 space-y-2 bg-muted/20"
                      >
                        <div className="grid grid-cols-1 sm:grid-cols-4 gap-2 items-center">
                          <Input
                            value={s.step_key}
                            onChange={(e) => {
                              const next = [...steps];
                              next[idx] = { ...s, step_key: e.target.value };
                              setSteps(next);
                            }}
                            className="font-mono text-xs h-8"
                            placeholder="step_key"
                          />
                          <Input
                            value={s.name}
                            onChange={(e) => {
                              const next = [...steps];
                              next[idx] = { ...s, name: e.target.value };
                              setSteps(next);
                            }}
                            className="text-xs h-8"
                            placeholder="Step label"
                          />
                          <select
                            className="h-8 rounded-md border border-input bg-background px-2 text-xs"
                            value={s.step_type}
                            onChange={(e) => {
                              const next = [...steps];
                              next[idx] = { ...s, step_type: e.target.value };
                              setSteps(next);
                            }}
                          >
                            <option value="condition">Condition</option>
                            <option value="action">Action</option>
                            <option value="wait">Wait</option>
                            <option value="branch">Branch</option>
                            <option value="stop">Stop</option>
                          </select>
                          <div className="flex gap-1">
                            <Input
                              value={s.next_step_key || ""}
                              onChange={(e) => {
                                const next = [...steps];
                                next[idx] = { ...s, next_step_key: e.target.value || null };
                                setSteps(next);
                              }}
                              className="font-mono text-xs h-8"
                              placeholder="next_step_key"
                            />
                            <Button
                              type="button"
                              size="icon"
                              variant="ghost"
                              className="h-8 w-8 text-rose-600 shrink-0"
                              onClick={() => setSteps(steps.filter((_, i) => i !== idx))}
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </Button>
                          </div>
                        </div>
                        <Textarea
                          rows={2}
                          className="font-mono text-[11px]"
                          value={JSON.stringify(s.config_json)}
                          onChange={(e) => {
                            try {
                              const parsed = JSON.parse(e.target.value);
                              const next = [...steps];
                              next[idx] = { ...s, config_json: parsed };
                              setSteps(next);
                            } catch {
                              // allow typing until valid JSON
                            }
                          }}
                        />
                      </div>
                    ))}
                  </div>
                </div>

                <div className="flex gap-2">
                  <Button type="submit">
                    {editingId ? "Save Changes" : "Create Workflow"}
                  </Button>
                  {editingId && (
                    <Button
                      type="button"
                      variant="ghost"
                      onClick={() => {
                        setEditingId(null);
                        setSteps(DEFAULT_STEPS);
                      }}
                    >
                      New Workflow
                    </Button>
                  )}
                </div>
              </form>
            </CardContent>
          </Card>

          {/* Saved Workflows & Runs */}
          <div className="lg:col-span-2 space-y-6">
            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Saved Workflows ({workflows.length})</CardTitle>
              </CardHeader>
              <CardContent className="divide-y divide-border">
                {workflows.length === 0 ? (
                  <p className="text-xs text-muted-foreground py-6 text-center">
                    No workflows saved yet.
                  </p>
                ) : (
                  workflows.map((wf) => (
                    <div key={wf.id} className="py-3 space-y-2">
                      <div className="flex items-center justify-between gap-2">
                        <div className="min-w-0">
                          <p className="font-medium text-sm truncate">{wf.name}</p>
                          <p className="text-xs text-muted-foreground font-mono">
                            trigger: {wf.trigger_type}
                          </p>
                        </div>
                        <Badge variant={wf.status === "active" ? "default" : "secondary"}>
                          {wf.status}
                        </Badge>
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        <Button size="sm" variant="outline" onClick={() => void loadIntoEditor(wf.id)}>
                          Edit
                        </Button>
                        <Button size="sm" onClick={() => setTestWfId(wf.id)}>
                          <Play className="mr-1 h-3 w-3" />
                          Run / Test
                        </Button>
                        {wf.status === "active" ? (
                          <Button
                            size="sm"
                            variant="outline"
                            onClick={() => void api.pauseAutomation(profileId, wf.id).then(load)}
                          >
                            <Pause className="h-3 w-3" />
                          </Button>
                        ) : (
                          <Button
                            size="sm"
                            variant="outline"
                            onClick={() => void api.resumeAutomation(profileId, wf.id).then(load)}
                          >
                            Resume
                          </Button>
                        )}
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => void api.duplicateAutomation(profileId, wf.id).then(load)}
                        >
                          <Copy className="h-3 w-3" />
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="text-rose-600"
                          onClick={() => void api.deleteAutomation(profileId, wf.id).then(load)}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>

            <Card className="border-border">
              <CardHeader>
                <CardTitle className="text-base">Recent Executions ({runs.length})</CardTitle>
              </CardHeader>
              <CardContent className="divide-y divide-border max-h-96 overflow-y-auto">
                {runs.length === 0 ? (
                  <p className="text-xs text-muted-foreground py-6 text-center">
                    No executions recorded yet.
                  </p>
                ) : (
                  runs.map((r) => (
                    <div key={r.id} className="py-2.5 flex items-center justify-between text-xs">
                      <div>
                        <div className="flex items-center gap-1.5">
                          <Badge variant={r.status === "completed" ? "default" : r.status === "failed" ? "destructive" : "secondary"}>
                            {r.status}
                          </Badge>
                          {r.is_dry_run && <Badge variant="outline">DRY RUN</Badge>}
                        </div>
                        <p className="text-muted-foreground font-mono mt-1">
                          {new Date(r.started_at).toLocaleString()}
                        </p>
                      </div>
                      <Button size="sm" variant="outline" onClick={() => void inspectRun(r.id)}>
                        Steps
                      </Button>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>
          </div>
        </div>
      </div>

      {/* Execute / Dry-run Dialog */}
      <Dialog open={Boolean(testWfId)} onOpenChange={() => setTestWfId(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Execute Workflow</DialogTitle>
          </DialogHeader>
          <div className="space-y-4">
            <div className="space-y-1.5">
              <Label>Target Contact (optional)</Label>
              <select
                className="w-full h-9 rounded-md border border-input bg-background px-3 text-sm"
                value={testContactId}
                onChange={(e) => setTestContactId(e.target.value)}
              >
                <option value="">No contact selected</option>
                {contacts.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.full_name} ({c.email || c.phone || "no addr"})
                  </option>
                ))}
              </select>
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" onClick={() => void runWorkflow(true)}>
                <FlaskConical className="mr-1.5 h-4 w-4" />
                Dry-Run Simulation
              </Button>
              <Button onClick={() => void runWorkflow(false)}>
                <Play className="mr-1.5 h-4 w-4" />
                Execute Live
              </Button>
            </div>
          </div>
        </DialogContent>
      </Dialog>

      {/* Run Steps Inspector */}
      <Dialog open={Boolean(runSteps)} onOpenChange={() => setRunSteps(null)}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>Execution Step Trace</DialogTitle>
          </DialogHeader>
          <div className="space-y-2 max-h-96 overflow-y-auto">
            {runSteps?.map((st) => (
              <div key={st.id} className="rounded-lg border border-border p-3 text-xs space-y-1">
                <div className="flex items-center justify-between">
                  <span className="font-mono font-medium">
                    {st.step_key} ({st.step_type})
                  </span>
                  <Badge variant={st.status === "failed" ? "destructive" : "outline"}>
                    {st.status}
                  </Badge>
                </div>
                <pre className="rounded bg-muted p-2 overflow-x-auto text-[11px]">
                  {JSON.stringify(st.output_json, null, 2)}
                </pre>
                {st.error_message && (
                  <p className="text-rose-600">{st.error_message}</p>
                )}
              </div>
            ))}
          </div>
        </DialogContent>
      </Dialog>
    </AppShell>
  );
}
