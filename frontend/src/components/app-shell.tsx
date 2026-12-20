"use client";

import React, { useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useTheme } from "next-themes";
import {
  Activity,
  BarChart3,
  Bell,
  Briefcase,
  Check,
  ChevronRight,
  ChevronsUpDown,
  Clock,
  Command,
  FileCode2,
  FolderKanban,
  GitBranch,
  History,
  Layers,
  LayoutDashboard,
  LogOut,
  Mail,
  Menu,
  MessageSquare,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Search,
  Send,
  Settings,
  ShieldAlert,
  Sun,
  Users,
  X,
} from "lucide-react";
import { useApp } from "@/components/providers";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { api } from "@/lib/api";
import type { SystemHealth } from "@/lib/types";
import { StatusIsland, type IslandTask } from "@/components/kokonutui/status-island";
import { cn } from "@/lib/utils";

interface NavItem {
  label: string;
  href: string;
  icon: React.ComponentType<{ className?: string }>;
}

export function AppShell({
  children,
  profileId,
}: {
  children: React.ReactNode;
  profileId?: string;
}) {
  const pathname = usePathname();
  const router = useRouter();
  const { theme, setTheme } = useTheme();
  const {
    user,
    profiles,
    activeProfile,
    loading,
    simulationMode,
    selectProfile,
    logout,
  } = useApp();

  const [collapsed, setCollapsed] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [cmdOpen, setCmdOpen] = useState(false);
  const [cmdQuery, setCmdQuery] = useState("");
  const [health, setHealth] = useState<SystemHealth | null>(null);

  const currentProfileId = profileId || activeProfile?.id;
  const currentProfile =
    profiles.find((p) => p.id === currentProfileId) || activeProfile;

  useEffect(() => {
    if (!loading && !user) {
      router.replace("/login");
    }
  }, [loading, user, router]);

  useEffect(() => {
    if (profileId && activeProfile?.id !== profileId) {
      void selectProfile(profileId);
    }
  }, [profileId, activeProfile?.id, selectProfile]);

  useEffect(() => {
    api.systemHealth().then(setHealth).catch(() => null);
  }, [pathname]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCmdOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const isAdmin =
    user?.global_role === "super_admin" || user?.global_role === "admin";

  const globalNav: NavItem[] = useMemo(
    () =>
      isAdmin
        ? [
            { label: "Global Overview", href: "/overview", icon: LayoutDashboard },
            { label: "Profiles", href: "/profiles", icon: Briefcase },
            { label: "Users & Roles", href: "/users", icon: Users },
            { label: "Monitoring", href: "/monitoring", icon: Activity },
            { label: "Audit Logs", href: "/audit-logs", icon: ShieldAlert },
            { label: "Global Settings", href: "/settings", icon: Settings },
          ]
        : [{ label: "Profiles", href: "/profiles", icon: Briefcase }],
    [isAdmin]
  );

  const profileNav: NavItem[] = useMemo(() => {
    if (!currentProfileId) return [];
    const base = `/p/${currentProfileId}`;
    return [
      { label: "Workspace Overview", href: base, icon: LayoutDashboard },
      { label: "Contacts (CRM)", href: `${base}/contacts`, icon: Users },
      { label: "Lists & Tags", href: `${base}/lists`, icon: FolderKanban },
      { label: "Templates", href: `${base}/templates`, icon: FileCode2 },
      { label: "Email Campaigns", href: `${base}/campaigns?channel=email`, icon: Send },
      { label: "WhatsApp Campaigns", href: `${base}/campaigns?channel=whatsapp`, icon: MessageSquare },
      { label: "Automations", href: `${base}/automations`, icon: GitBranch },
      { label: "Message History", href: `${base}/messages`, icon: History },
      { label: "Scheduled & Jobs", href: `${base}/jobs`, icon: Clock },
      { label: "Analytics", href: `${base}/analytics`, icon: BarChart3 },
      { label: "Email Integration", href: `${base}/integrations/email`, icon: Mail },
      { label: "WhatsApp Integration", href: `${base}/integrations/whatsapp`, icon: Layers },
      { label: "Profile Settings", href: `${base}/settings`, icon: Settings },
    ];
  }, [currentProfileId]);

  const commandItems = useMemo(() => {
    const all = [
      ...globalNav.map((i) => ({ ...i, group: "Global OS" })),
      ...profileNav.map((i) => ({
        ...i,
        group: currentProfile ? currentProfile.name : "Profile",
      })),
      ...profiles.map((p) => ({
        label: `Switch to ${p.name}`,
        href: `/p/${p.id}`,
        icon: Briefcase,
        group: "Switch Profile",
      })),
    ];
    if (!cmdQuery.trim()) return all;
    const q = cmdQuery.toLowerCase();
    return all.filter(
      (i) =>
        i.label.toLowerCase().includes(q) || i.group.toLowerCase().includes(q)
    );
  }, [globalNav, profileNav, profiles, currentProfile, cmdQuery]);

  const breadcrumbs = useMemo(() => {
    const segs = pathname.split("/").filter(Boolean);
    const out: Array<{ label: string; href: string }> = [];
    if (segs[0] === "p" && segs[1]) {
      out.push({
        label: currentProfile?.name || "Profile",
        href: `/p/${segs[1]}`,
      });
      if (segs[2]) {
        const label = segs.slice(2).join(" / ").replace(/-/g, " ");
        out.push({ label, href: pathname });
      }
    } else if (segs[0]) {
      out.push({ label: segs[0].replace(/-/g, " "), href: pathname });
    }
    return out;
  }, [pathname, currentProfile]);

  const islandTasks: IslandTask[] = useMemo(() => {
    if (!health) return [];
    const tasks: IslandTask[] = [];
    if (!health.database_ok) {
      tasks.push({
        id: "db-degraded",
        label: "PostgreSQL degraded",
        detail: "Check DB connection",
        status: "error",
      });
    }
    for (const w of health.workers) {
      if (w.active_jobs > 0) {
        tasks.push({
          id: `worker-${w.worker_id}`,
          label: `Processing ${w.active_jobs} queued job(s)`,
          detail: w.hostname,
          status: "running",
        });
      }
    }
    return tasks;
  }, [health]);

  if (loading || !user) {
    return (
      <div className="min-h-screen flex items-center justify-center bg-background">
        <div className="flex flex-col items-center gap-3">
          <div className="h-8 w-8 rounded-lg bg-primary/15 border border-primary/30 flex items-center justify-center">
            <div className="h-3 w-3 rounded-sm bg-primary animate-pulse" />
          </div>
          <p className="text-sm text-muted-foreground">Loading Orqio OS…</p>
        </div>
      </div>
    );
  }

  const renderSidebarContent = () => (
    <div className="flex h-full flex-col">
      {/* Brand Header */}
      <div className="flex h-14 items-center justify-between border-b border-sidebar-border px-3">
        <Link href={isAdmin ? "/overview" : "/profiles"} className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-primary text-primary-foreground font-mono font-bold text-sm">
            OQ
          </div>
          {!collapsed && (
            <div className="flex flex-col">
              <span className="text-sm font-semibold tracking-tight leading-none">
                Orqio OS
              </span>
              <span className="text-[11px] text-muted-foreground mt-0.5">
                Automation Control
              </span>
            </div>
          )}
        </Link>
        <Button
          variant="ghost"
          size="icon"
          className="hidden lg:flex h-7 w-7"
          onClick={() => setCollapsed((c) => !c)}
          aria-label="Toggle sidebar"
        >
          {collapsed ? (
            <PanelLeftOpen className="h-4 w-4" />
          ) : (
            <PanelLeftClose className="h-4 w-4" />
          )}
        </Button>
      </div>

      {/* Profile Selector inside Sidebar */}
      <div className="p-2.5 border-b border-sidebar-border">
        <DropdownMenu>
          <DropdownMenuTrigger
            className={cn(
              "w-full flex items-center justify-between gap-2 rounded-lg border border-border bg-background px-2.5 py-2 text-left text-sm hover:bg-accent/60 transition-colors cursor-pointer",
              collapsed && "justify-center px-1.5"
            )}
          >
            <div className="flex items-center gap-2 min-w-0">
              <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md bg-primary/15 text-primary text-xs font-semibold">
                {currentProfile ? currentProfile.name.slice(0, 2).toUpperCase() : "PR"}
              </span>
              {!collapsed && (
                <div className="truncate">
                  <div className="truncate font-medium text-xs">
                    {currentProfile ? currentProfile.name : "Select profile"}
                  </div>
                  <div className="truncate text-[11px] text-muted-foreground capitalize">
                    {currentProfile ? `${currentProfile.profile_type} · ${currentProfile.status}` : "No profile"}
                  </div>
                </div>
              )}
            </div>
            {!collapsed && <ChevronsUpDown className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />}
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="w-64">
            <DropdownMenuLabel className="text-xs text-muted-foreground">
              Switch Profile Workspace
            </DropdownMenuLabel>
            <DropdownMenuSeparator />
            {profiles.map((p) => (
              <DropdownMenuItem
                key={p.id}
                onClick={() => {
                  void selectProfile(p.id);
                  router.push(`/p/${p.id}`);
                }}
                className="flex items-center justify-between"
              >
                <div className="min-w-0">
                  <div className="truncate font-medium text-sm">{p.name}</div>
                  <div className="text-xs text-muted-foreground capitalize">
                    {p.profile_type} · {p.status}
                  </div>
                </div>
                {currentProfile?.id === p.id && <Check className="h-4 w-4 text-primary" />}
              </DropdownMenuItem>
            ))}
            {isAdmin && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => router.push("/profiles/new")}>
                  <Plus className="mr-2 h-4 w-4" />
                  Create New Profile
                </DropdownMenuItem>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      {/* Scrollable Navigation */}
      <div className="flex-1 overflow-y-auto px-2 py-3 space-y-5">
        {currentProfileId && (
          <div>
            {!collapsed && (
              <div className="px-2.5 pb-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                Active Profile
              </div>
            )}
            <nav className="space-y-0.5">
              {profileNav.map((item) => {
                const Icon = item.icon;
                const cleanHref = item.href.split("?")[0];
                const isActive =
                  item.href === `/p/${currentProfileId}`
                    ? pathname === item.href
                    : pathname === cleanHref || pathname.startsWith(`${cleanHref}/`);
                return (
                  <Link
                    key={item.href}
                    href={item.href}
                    onClick={() => setMobileOpen(false)}
                    className={cn(
                      "flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm transition-colors",
                      isActive
                        ? "bg-primary/10 text-primary font-medium"
                        : "text-muted-foreground hover:bg-sidebar-accent hover:text-foreground",
                      collapsed && "justify-center px-2"
                    )}
                    title={collapsed ? item.label : undefined}
                  >
                    <Icon className="h-4 w-4 shrink-0" />
                    {!collapsed && <span className="truncate">{item.label}</span>}
                  </Link>
                );
              })}
            </nav>
          </div>
        )}

        <div>
          {!collapsed && (
            <div className="px-2.5 pb-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
              Global Administration
            </div>
          )}
          <nav className="space-y-0.5">
            {globalNav.map((item) => {
              const Icon = item.icon;
              const isActive = pathname === item.href || pathname.startsWith(`${item.href}/`);
              return (
                <Link
                  key={item.href}
                  href={item.href}
                  onClick={() => setMobileOpen(false)}
                  className={cn(
                    "flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm transition-colors",
                    isActive
                      ? "bg-primary/10 text-primary font-medium"
                      : "text-muted-foreground hover:bg-sidebar-accent hover:text-foreground",
                    collapsed && "justify-center px-2"
                  )}
                  title={collapsed ? item.label : undefined}
                >
                  <Icon className="h-4 w-4 shrink-0" />
                  {!collapsed && <span className="truncate">{item.label}</span>}
                </Link>
              );
            })}
          </nav>
        </div>
      </div>

      {/* Footer status */}
      <div className="border-t border-sidebar-border p-2.5">
        {!collapsed ? (
          <div className="flex items-center justify-between text-xs text-muted-foreground px-1">
            <span className="flex items-center gap-1.5">
              <span
                className={cn(
                  "h-2 w-2 rounded-full",
                  health?.database_ok ? "bg-emerald-500" : "bg-amber-500"
                )}
              />
              {health?.workers?.length ? `${health.workers.length} worker active` : "API connected"}
            </span>
            {simulationMode && (
              <Badge variant="outline" className="text-[10px] px-1.5 py-0">
                SIM
              </Badge>
            )}
          </div>
        ) : (
          <div className="flex justify-center">
            <span
              className={cn(
                "h-2.5 w-2.5 rounded-full",
                health?.database_ok ? "bg-emerald-500" : "bg-amber-500"
              )}
            />
          </div>
        )}
      </div>
    </div>
  );

  return (
    <div className="min-h-screen flex bg-background text-foreground">
      {/* Desktop Sidebar */}
      <aside
        className={cn(
          "hidden lg:flex flex-col border-r border-sidebar-border bg-sidebar transition-all duration-200 shrink-0 sticky top-0 h-screen",
          collapsed ? "w-16" : "w-64"
        )}
      >
        {renderSidebarContent()}
      </aside>

      {/* Mobile Drawer */}
      {mobileOpen && (
        <div className="fixed inset-0 z-50 lg:hidden flex">
          <div
            className="fixed inset-0 bg-black/50"
            onClick={() => setMobileOpen(false)}
          />
          <aside className="relative z-10 w-72 bg-sidebar border-r border-sidebar-border h-full">
            <Button
              variant="ghost"
              size="icon"
              className="absolute right-2 top-3"
              onClick={() => setMobileOpen(false)}
            >
              <X className="h-4 w-4" />
            </Button>
            {renderSidebarContent()}
          </aside>
        </div>
      )}

      {/* Main Column */}
      <div className="flex-1 flex flex-col min-w-0">
        {/* Global Top Navigation */}
        <header className="sticky top-0 z-30 h-14 border-b border-border bg-card/90 backdrop-blur flex items-center justify-between px-4 gap-4">
          <div className="flex items-center gap-3 min-w-0">
            <Button
              variant="ghost"
              size="icon"
              className="lg:hidden"
              onClick={() => setMobileOpen(true)}
              aria-label="Open menu"
            >
              <Menu className="h-5 w-5" />
            </Button>
            <nav aria-label="Breadcrumb" className="hidden sm:flex items-center gap-1.5 text-sm min-w-0">
              <Link
                href={isAdmin ? "/overview" : "/profiles"}
                className="text-muted-foreground hover:text-foreground"
              >
                Orqio
              </Link>
              {breadcrumbs.map((b, i) => (
                <React.Fragment key={b.href + i}>
                  <ChevronRight className="h-3.5 w-3.5 text-muted-foreground shrink-0" />
                  <Link
                    href={b.href}
                    className={cn(
                      "truncate capitalize",
                      i === breadcrumbs.length - 1
                        ? "font-medium text-foreground"
                        : "text-muted-foreground hover:text-foreground"
                    )}
                  >
                    {b.label}
                  </Link>
                </React.Fragment>
              ))}
            </nav>
          </div>

          <div className="flex items-center gap-2">
            {/* Command Palette Trigger */}
            <Button
              variant="outline"
              size="sm"
              className="hidden md:flex items-center gap-2 text-muted-foreground h-8 px-3"
              onClick={() => setCmdOpen(true)}
            >
              <Search className="h-3.5 w-3.5" />
              <span className="text-xs">Search or jump…</span>
              <kbd className="ml-2 inline-flex items-center gap-0.5 rounded bg-muted px-1.5 py-0.5 font-mono text-[10px]">
                <Command className="h-2.5 w-2.5" />K
              </kbd>
            </Button>

            {/* Notifications */}
            <DropdownMenu>
              <DropdownMenuTrigger
                render={<Button variant="ghost" size="icon" className="h-8 w-8 relative" aria-label="Notifications" />}
              >
                <Bell className="h-4 w-4" />
                {health && !health.database_ok && (
                  <span className="absolute top-1.5 right-1.5 h-2 w-2 rounded-full bg-rose-500" />
                )}
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-72">
                <DropdownMenuLabel>System Status</DropdownMenuLabel>
                <DropdownMenuSeparator />
                <div className="p-2 text-xs space-y-1.5">
                  <div className="flex items-center justify-between">
                    <span className="text-muted-foreground">Database</span>
                    <Badge variant={health?.database_ok ? "default" : "destructive"}>
                      {health?.database_ok ? "Connected" : "Degraded"}
                    </Badge>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-muted-foreground">Background Workers</span>
                    <span className="font-mono">{health?.workers.length ?? 0}</span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-muted-foreground">Mode</span>
                    <span className="font-mono">
                      {simulationMode ? "Simulation" : "Live"}
                    </span>
                  </div>
                </div>
              </DropdownMenuContent>
            </DropdownMenu>

            {/* Theme Toggle */}
            <Button
              variant="ghost"
              size="icon"
              className="h-8 w-8"
              onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
              aria-label="Toggle theme"
            >
              <Sun className="h-4 w-4 rotate-0 scale-100 transition-all dark:-rotate-90 dark:scale-0" />
              <Moon className="absolute h-4 w-4 rotate-90 scale-0 transition-all dark:rotate-0 dark:scale-100" />
            </Button>

            {/* User Menu */}
            <DropdownMenu>
              <DropdownMenuTrigger
                render={<Button variant="ghost" size="sm" className="h-8 gap-2 px-2" />}
              >
                <span className="flex h-6 w-6 items-center justify-center rounded-full bg-primary/15 text-primary text-xs font-semibold">
                  {user.full_name.slice(0, 1).toUpperCase()}
                </span>
                <span className="hidden sm:inline text-xs font-medium max-w-28 truncate">
                  {user.full_name}
                </span>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-56">
                <DropdownMenuLabel>
                  <div className="text-sm font-medium">{user.full_name}</div>
                  <div className="text-xs text-muted-foreground">{user.email}</div>
                </DropdownMenuLabel>
                <DropdownMenuSeparator />
                {isAdmin && (
                  <DropdownMenuItem onClick={() => router.push("/settings")}>
                    <Settings className="mr-2 h-4 w-4" />
                    Global Settings
                  </DropdownMenuItem>
                )}
                <DropdownMenuItem
                  onClick={async () => {
                    await logout();
                    router.push("/login");
                  }}
                >
                  <LogOut className="mr-2 h-4 w-4" />
                  Sign out
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </header>

        {/* Page Body */}
        <main className="flex-1 p-4 md:p-6 max-w-[1440px] w-full mx-auto">
          {children}
        </main>
      </div>

      {/* Command Palette Dialog */}
      <Dialog open={cmdOpen} onOpenChange={setCmdOpen}>
        <DialogContent className="p-0 overflow-hidden max-w-lg">
          <DialogHeader className="sr-only">
            <DialogTitle>Command Palette</DialogTitle>
          </DialogHeader>
          <div className="flex items-center border-b border-border px-3">
            <Search className="h-4 w-4 text-muted-foreground mr-2" />
            <Input
              value={cmdQuery}
              onChange={(e) => setCmdQuery(e.target.value)}
              placeholder="Jump to workspace, contacts, automations, settings…"
              className="border-0 focus-visible:ring-0 shadow-none h-11"
              autoFocus
            />
          </div>
          <div className="max-h-80 overflow-y-auto p-2 space-y-1">
            {commandItems.length === 0 ? (
              <p className="py-8 text-center text-sm text-muted-foreground">
                No matching destinations.
              </p>
            ) : (
              commandItems.map((item, idx) => {
                const Icon = item.icon;
                return (
                  <button
                    key={item.href + idx}
                    type="button"
                    onClick={() => {
                      setCmdOpen(false);
                      setCmdQuery("");
                      router.push(item.href);
                    }}
                    className="w-full flex items-center justify-between rounded-lg px-3 py-2 text-sm hover:bg-accent text-left"
                  >
                    <span className="flex items-center gap-2.5">
                      <Icon className="h-4 w-4 text-muted-foreground" />
                      <span>{item.label}</span>
                    </span>
                    <span className="text-xs text-muted-foreground">{item.group}</span>
                  </button>
                );
              })
            )}
          </div>
        </DialogContent>
      </Dialog>

      {islandTasks.length > 0 && (
        <div className="fixed bottom-4 right-4 z-40">
          <StatusIsland tasks={islandTasks} />
        </div>
      )}
    </div>
  );
}
