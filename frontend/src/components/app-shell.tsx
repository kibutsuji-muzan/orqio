"use client";

import React, { useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useTheme } from "next-themes";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import {
  Activity,
  BarChart3,
  Bell,
  Briefcase,
  Calendar,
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
  MapPin,
  Menu,
  MessageSquare,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Search,
  Send,
  Settings,
  ShieldAlert,
  User,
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
  DropdownMenuGroup,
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
import SwitchButton from "@/components/kokonutui/switch-button";
import { cn } from "@/lib/utils";

interface NavItem {
  label: string;
  href: string;
  icon: React.ComponentType<{ className?: string }>;
  badge?: string | null;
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
  const { resolvedTheme, setTheme } = useTheme();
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

  const currentTheme: "dark" | "light" = resolvedTheme === "light" ? "light" : "dark";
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
            { label: "Overview", href: "/overview", icon: LayoutDashboard },
            {
              label: "Profiles",
              href: "/profiles",
              icon: Briefcase,
              badge: String(profiles.length),
            },
            { label: "Users & Roles", href: "/users", icon: Users },
            { label: "Monitoring", href: "/monitoring", icon: Activity },
            { label: "Audit Logs", href: "/audit-logs", icon: ShieldAlert },
            { label: "Global Settings", href: "/settings", icon: Settings, badge: "Keys" },
          ]
        : [
            {
              label: "Profiles",
              href: "/profiles",
              icon: Briefcase,
              badge: String(profiles.length),
            },
          ],
    [isAdmin, profiles.length]
  );

  const profileNav: NavItem[] = useMemo(() => {
    if (!currentProfileId) return [];
    const base = `/p/${currentProfileId}`;
    return [
      { label: "Workspace", href: base, icon: LayoutDashboard },
      { label: "Contacts (CRM)", href: `${base}/contacts`, icon: Users },
      { label: "Places & Maps", href: `${base}/places`, icon: MapPin, badge: "Maps" },
      { label: "Lists & Tags", href: `${base}/lists`, icon: FolderKanban },
      { label: "Templates", href: `${base}/templates`, icon: FileCode2 },
      { label: "Email Campaigns", href: `${base}/campaigns?channel=email`, icon: Send },
      {
        label: "WhatsApp",
        href: `${base}/campaigns?channel=whatsapp`,
        icon: MessageSquare,
      },
      { label: "Automations", href: `${base}/automations`, icon: GitBranch },
      { label: "Message History", href: `${base}/messages`, icon: History },
      { label: "Scheduled & Jobs", href: `${base}/jobs`, icon: Clock },
      { label: "Analytics", href: `${base}/analytics`, icon: BarChart3 },
      { label: "Email Integration", href: `${base}/integrations/email`, icon: Mail },
      { label: "WhatsApp Setup", href: `${base}/integrations/whatsapp`, icon: Layers },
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
        <div className="flex flex-col items-center gap-3 text-sm text-muted-foreground">
          <div className="h-9 w-9 border-2 border-primary/25 border-t-primary rounded-full animate-spin" />
          <span className="font-mono text-xs">Loading Orqio Control Center…</span>
        </div>
      </div>
    );
  }

  const initials = user.full_name
    .trim()
    .split(/\s+/)
    .slice(0, 2)
    .map((s) => s[0])
    .join("")
    .toUpperCase();

  const renderNavLink = (item: NavItem) => {
    const Icon = item.icon;
    const cleanHref = item.href.split("?")[0];
    const hasChannelQuery = item.href.includes("?channel=");
    const isActive = hasChannelQuery
      ? pathname === cleanHref &&
        typeof window !== "undefined" &&
        window.location.search.includes(item.href.split("?")[1])
      : item.href === `/p/${currentProfileId}`
      ? pathname === item.href
      : pathname === cleanHref || pathname.startsWith(`${cleanHref}/`);

    return (
      <Link
        key={item.href}
        href={item.href}
        onClick={() => setMobileOpen(false)}
        className={cn(
          "relative flex items-center justify-between px-3 py-2 text-[13px] rounded-xl transition-colors active:scale-[0.98]",
          isActive
            ? "text-foreground font-semibold"
            : "text-muted-foreground hover:text-foreground font-medium",
          collapsed && "justify-center px-2"
        )}
        title={collapsed ? item.label : undefined}
      >
        {isActive && (
          <motion.div
            layoutId="orqio-nav-pill"
            transition={{ type: "spring", stiffness: 380, damping: 34 }}
            className="absolute inset-0 rounded-xl bg-accent border border-border shadow-sm"
          />
        )}
        <div className="relative z-10 flex items-center gap-2.5 min-w-0">
          <Icon
            className={cn(
              "h-4 w-4 shrink-0 transition-colors",
              isActive ? "text-primary" : "text-muted-foreground"
            )}
          />
          {!collapsed && <span className="truncate">{item.label}</span>}
        </div>
        {!collapsed && item.badge && (
          <span
            className={cn(
              "relative z-10 ml-1.5 rounded-full px-1.5 py-0.5 font-mono text-[9.5px] font-semibold tabular-nums",
              isActive
                ? "bg-[#E0E7FF] text-[#1E1B4B] dark:bg-[#1E1F38] dark:text-[#C7D2FE]"
                : "bg-secondary text-muted-foreground"
            )}
          >
            {item.badge}
          </span>
        )}
      </Link>
    );
  };

  const renderSidebarContent = () => (
    <div className="flex flex-col gap-3 h-full p-3 lg:p-4 lg:pr-2 select-none">
      <div className="shrink-0 space-y-3">
        {/* Brand Header */}
        <div className="flex items-center justify-between gap-2 px-1 pt-0.5">
          <Link
            href={isAdmin ? "/overview" : "/profiles"}
            className="flex items-center gap-2.5 min-w-0"
          >
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-[#2563EB] text-white font-bold text-xs shadow-sm">
              OQ
            </div>
            {!collapsed && (
              <div className="min-w-0">
                <div className="font-serif font-bold text-base leading-tight text-foreground tracking-tight">
                  Orqio
                </div>
                <div className="font-mono text-[9.5px] font-semibold uppercase tracking-[0.12em] text-muted-foreground">
                  Automation OS
                </div>
              </div>
            )}
          </Link>
          <Button
            variant="ghost"
            size="icon"
            className="hidden lg:flex h-7 w-7 rounded-lg"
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

        {/* Unified Workspace Switcher & Theme Card */}
        <div
          className={cn(
            "rounded-[20px] border border-border bg-card shadow-bento",
            collapsed ? "p-2 flex flex-col items-center gap-2" : "p-2.5 space-y-2"
          )}
        >
          {!collapsed && (
            <div className="flex items-center justify-between gap-2 px-1">
              <span className="font-mono text-[9.5px] font-semibold uppercase tracking-[0.12em] text-muted-foreground">
                Workspace
              </span>

              <SwitchButton
                size="sm"
                showLabel={false}
                theme={currentTheme}
                onThemeChange={setTheme}
                className="h-7 w-7 rounded-full border-border bg-secondary/70 hover:bg-secondary dark:border-border dark:bg-secondary/70"
              />
            </div>
          )}

          <DropdownMenu>
            <DropdownMenuTrigger
              type="button"
              className={cn(
                "w-full flex items-center justify-between gap-2.5 rounded-xl bg-secondary/55 hover:bg-secondary px-2.5 py-2 text-left text-sm transition-colors cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring",
                collapsed && "w-auto justify-center p-1.5 rounded-full"
              )}
              title={
                collapsed
                  ? currentProfile
                    ? `${currentProfile.name} (${currentProfile.status})`
                    : "Select profile"
                  : undefined
              }
            >
              <div className="flex items-center gap-2.5 min-w-0">
                <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[#E0E7FF] dark:bg-[#1E1F38] border border-[#C7D2FE] dark:border-[#31345E] text-[#1E1B4B] dark:text-[#C7D2FE] text-xs font-bold">
                  {currentProfile ? currentProfile.name.slice(0, 2).toUpperCase() : "PR"}
                </span>
                {!collapsed && (
                  <div className="truncate">
                    <div className="truncate font-semibold text-xs text-foreground">
                      {currentProfile ? currentProfile.name : "Select profile"}
                    </div>
                    <div className="truncate text-[10.5px] font-mono text-muted-foreground capitalize">
                      {currentProfile
                        ? `${currentProfile.profile_type} · ${currentProfile.status}`
                        : "No workspace selected"}
                    </div>
                  </div>
                )}
              </div>
              {!collapsed && (
                <ChevronsUpDown className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
              )}
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" sideOffset={8} className="w-64 rounded-2xl">
              <DropdownMenuGroup>
                <DropdownMenuLabel className="text-[11px] font-mono uppercase tracking-wider text-muted-foreground">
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
                    className="flex items-center justify-between gap-2 rounded-xl"
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-secondary text-[10px] font-bold text-foreground">
                        {p.name.slice(0, 2).toUpperCase()}
                      </span>
                      <div className="min-w-0">
                        <div className="truncate font-medium text-sm">{p.name}</div>
                        <div className="text-[11px] text-muted-foreground capitalize">
                          {p.profile_type} · {p.status}
                        </div>
                      </div>
                    </div>
                    {currentProfile?.id === p.id && (
                      <Check className="h-4 w-4 shrink-0 text-primary" />
                    )}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuGroup>
              {isAdmin && (
                <>
                  <DropdownMenuSeparator />
                  <DropdownMenuItem
                    onClick={() => router.push("/profiles/new")}
                    className="rounded-xl"
                  >
                    <Plus className="mr-2 h-4 w-4" />
                    Create New Profile
                  </DropdownMenuItem>
                </>
              )}
            </DropdownMenuContent>
          </DropdownMenu>

          {collapsed && (
            <SwitchButton
              size="sm"
              showLabel={false}
              theme={currentTheme}
              onThemeChange={setTheme}
              className="h-8 w-8 rounded-full border-border bg-secondary/70 hover:bg-secondary dark:border-border dark:bg-secondary/70"
            />
          )}
        </div>
      </div>

      {/* Grouped Navigation Rail Cards */}
      <div className="flex-1 min-h-0 overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden space-y-3 pb-1">
          {currentProfileId && (
            <nav className="rounded-[20px] border border-border bg-card p-2 shadow-bento space-y-0.5">
              {!collapsed && (
                <div className="px-2.5 pt-1 pb-1.5 font-mono text-[9.5px] font-semibold uppercase tracking-[0.12em] text-muted-foreground">
                  Active Workspace
                </div>
              )}
              {profileNav.map(renderNavLink)}
            </nav>
          )}

          <nav className="rounded-[20px] border border-border bg-card p-2 shadow-bento space-y-0.5">
            {!collapsed && (
              <div className="px-2.5 pt-1 pb-1.5 font-mono text-[9.5px] font-semibold uppercase tracking-[0.12em] text-muted-foreground">
                Control Plane
              </div>
            )}
            {globalNav.map(renderNavLink)}
          </nav>
      </div>

      {/* Bottom Obsidian Ink Engine Card (matches NyayBhakt #222228 card) */}
      <div className="shrink-0 rounded-[20px] bg-[#222228] border border-[#2E2E38] p-3.5 text-[#F4F4F5] space-y-2 shadow-bento">
        {!collapsed ? (
          <>
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-bold tracking-tight">PostgreSQL · Axum</span>
              <span className="inline-flex items-center gap-1 rounded-full bg-[#192C1C] border border-[#2B472F] px-2 py-0.5 font-mono text-[9.5px] font-semibold text-[#D6ECD2]">
                <span
                  className={cn(
                    "h-1.5 w-1.5 rounded-full",
                    health?.database_ok ? "bg-[#10B981]" : "bg-[#F59E0B]"
                  )}
                />
                {simulationMode ? "SIM" : "LIVE"}
              </span>
            </div>
            <div className="flex items-center justify-between text-[11px] font-mono text-[#A1A1AA]">
              <span>
                {health?.workers?.length
                  ? `${health.workers.length} worker(s) active`
                  : "Worker ready"}
              </span>
              <button
                type="button"
                onClick={async () => {
                  await logout();
                  router.push("/login");
                }}
                className="inline-flex items-center gap-1 text-[#A1A1AA] hover:text-white transition-colors"
              >
                <LogOut className="h-3 w-3" />
                Sign out
              </button>
            </div>
          </>
        ) : (
          <div className="flex justify-center">
            <span
              className={cn(
                "h-2.5 w-2.5 rounded-full",
                health?.database_ok ? "bg-[#10B981]" : "bg-[#F59E0B]"
              )}
            />
          </div>
        )}
      </div>
    </div>
  );

  return (
    <MotionConfig reducedMotion="user">
      <div className="min-h-screen flex flex-col lg:flex-row bg-background text-foreground">
        {/* Desktop Sidebar Rail */}
        <aside
          className={cn(
            "hidden lg:block shrink-0 sticky top-0 h-screen overflow-hidden transition-all duration-200",
            collapsed ? "w-[78px]" : "w-[264px]"
          )}
        >
          {renderSidebarContent()}
        </aside>

        {/* Mobile Drawer */}
        {mobileOpen && (
          <div className="fixed inset-0 z-50 lg:hidden flex">
            <div
              className="fixed inset-0 bg-black/50 backdrop-blur-xs"
              onClick={() => setMobileOpen(false)}
            />
            <aside className="relative z-10 w-72 bg-background border-r border-border h-full overflow-y-auto">
              <Button
                variant="ghost"
                size="icon"
                className="absolute right-2 top-3 z-20"
                onClick={() => setMobileOpen(false)}
              >
                <X className="h-4 w-4" />
              </Button>
              {renderSidebarContent()}
            </aside>
          </div>
        )}

        {/* Inset Rounded Bento Workspace Shell */}
        <div className="flex-1 p-2.5 sm:p-3.5 lg:pl-1.5 min-w-0">
          <div className="min-h-[calc(100vh-28px)] rounded-[28px] border border-border bg-[var(--shell)] p-4 sm:p-6 shadow-bento flex flex-col">
            {/* NyayBhakt-style Floating Pill Header */}
            <header className="w-full pb-5">
              <div className="flex flex-wrap items-center justify-between gap-3">
                {/* Left Scope & Live Health Pills */}
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    variant="outline"
                    size="icon"
                    className="lg:hidden h-9 w-9 rounded-full"
                    onClick={() => setMobileOpen(true)}
                    aria-label="Open menu"
                  >
                    <Menu className="h-4 w-4" />
                  </Button>

                  <div className="inline-flex items-center gap-2 rounded-full border border-border bg-secondary/70 px-3.5 py-1.5 text-xs font-semibold text-foreground">
                    <Calendar className="h-3.5 w-3.5 text-muted-foreground" />
                    <nav aria-label="Breadcrumb" className="flex items-center gap-1.5 min-w-0">
                      <Link
                        href={isAdmin ? "/overview" : "/profiles"}
                        className="text-muted-foreground hover:text-foreground"
                      >
                        Orqio
                      </Link>
                      {breadcrumbs.map((b, i) => (
                        <React.Fragment key={b.href + i}>
                          <ChevronRight className="h-3 w-3 text-muted-foreground shrink-0" />
                          <Link
                            href={b.href}
                            className={cn(
                              "truncate capitalize max-w-[160px]",
                              i === breadcrumbs.length - 1
                                ? "font-semibold text-foreground"
                                : "text-muted-foreground hover:text-foreground"
                            )}
                          >
                            {b.label}
                          </Link>
                        </React.Fragment>
                      ))}
                    </nav>
                  </div>

                  {health && (
                    <div
                      className={cn(
                        "inline-flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-mono font-semibold",
                        health.database_ok
                          ? "border-[#BCE0B6] dark:border-[#2B472F] bg-[#D6ECD2] dark:bg-[#192C1C] text-[#122214] dark:text-[#D6ECD2]"
                          : "border-[#FECACA] dark:border-[#521E22] bg-[#FEE2E2] dark:bg-[#2B1214] text-[#7F1D1D] dark:text-[#FCA5A5]"
                      )}
                    >
                      <span
                        className={cn(
                          "h-2 w-2 rounded-full",
                          health.database_ok
                            ? "bg-[#10B981] animate-pulse"
                            : "bg-[#EF4444]"
                        )}
                      />
                      <span>
                        {health.database_ok
                          ? `${health.workers.length} worker${
                              health.workers.length === 1 ? "" : "s"
                            } · DB OK`
                          : "DB Degraded"}
                      </span>
                    </div>
                  )}
                </div>

                {/* Right Utility & Primary CTA Pills */}
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    className="h-9 rounded-full px-3.5 gap-2 text-xs text-muted-foreground"
                    onClick={() => setCmdOpen(true)}
                  >
                    <Search className="h-3.5 w-3.5" />
                    <span className="hidden sm:inline">Search or jump…</span>
                    <kbd className="hidden md:inline-flex items-center gap-0.5 rounded-full bg-secondary px-1.5 py-0.5 font-mono text-[10px]">
                      <Command className="h-2.5 w-2.5" />K
                    </kbd>
                  </Button>

                  <DropdownMenu>
                    <DropdownMenuTrigger
                      render={
                        <Button
                          variant="outline"
                          size="icon"
                          className="h-9 w-9 rounded-full relative"
                          aria-label="Notifications"
                        />
                      }
                    >
                      <Bell className="h-4 w-4" />
                      {health && !health.database_ok && (
                        <span className="absolute top-1.5 right-1.5 h-2 w-2 rounded-full bg-rose-500" />
                      )}
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" className="w-72 rounded-2xl">
                      <DropdownMenuGroup>
                        <DropdownMenuLabel>System Status</DropdownMenuLabel>
                      </DropdownMenuGroup>
                      <DropdownMenuSeparator />
                      <div className="p-2.5 text-xs space-y-2">
                        <div className="flex items-center justify-between">
                          <span className="text-muted-foreground">Database</span>
                          <Badge variant={health?.database_ok ? "success" : "risk"}>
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

                  <DropdownMenu>
                    <DropdownMenuTrigger
                      render={
                        <Button
                          variant="outline"
                          size="icon"
                          className="h-9 w-9 rounded-full"
                          aria-label={`Account menu (${user.full_name})`}
                          title={user.full_name}
                        />
                      }
                    >
                      <User className="h-4 w-4" />
                      <span className="sr-only">{user.full_name}</span>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" sideOffset={8} className="w-64 rounded-2xl">
                      <DropdownMenuGroup>
                        <DropdownMenuLabel className="p-2">
                          <div className="flex items-center gap-2.5">
                            <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[#E0E7FF] dark:bg-[#1E1F38] text-[#1E1B4B] dark:text-[#C7D2FE] text-xs font-bold">
                              {initials || "OQ"}
                            </span>
                            <div className="min-w-0">
                              <div className="text-sm font-semibold text-foreground truncate">
                                {user.full_name}
                              </div>
                              <div className="text-xs text-muted-foreground truncate">
                                {user.email}
                              </div>
                            </div>
                          </div>
                        </DropdownMenuLabel>
                      </DropdownMenuGroup>
                      <DropdownMenuSeparator />
                      {isAdmin && (
                        <DropdownMenuItem
                          onClick={() => router.push("/settings")}
                          className="rounded-xl"
                        >
                          <Settings className="mr-2 h-4 w-4" />
                          Global Settings &amp; Keys
                        </DropdownMenuItem>
                      )}
                      <DropdownMenuItem
                        onClick={async () => {
                          await logout();
                          router.push("/login");
                        }}
                        variant="destructive"
                        className="rounded-xl"
                      >
                        <LogOut className="mr-2 h-4 w-4" />
                        Sign out
                      </DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>

                  {currentProfileId ? (
                    <Button
                      size="sm"
                      className="h-9 rounded-full px-4 gap-1.5 text-xs shadow-sm"
                      render={<Link href={`/p/${currentProfileId}/campaigns`} />}
                      nativeButton={false}
                    >
                      <Plus className="h-3.5 w-3.5" />
                      <span className="hidden sm:inline">New Campaign</span>
                    </Button>
                  ) : isAdmin ? (
                    <Button
                      size="sm"
                      className="h-9 rounded-full px-4 gap-1.5 text-xs shadow-sm"
                      render={<Link href="/profiles/new" />}
                      nativeButton={false}
                    >
                      <Plus className="h-3.5 w-3.5" />
                      <span className="hidden sm:inline">New Profile</span>
                    </Button>
                  ) : null}
                </div>
              </div>
            </header>

            {/* Page Content */}
            <main className="flex-1 w-full max-w-[1320px] mx-auto">
              <AnimatePresence mode="wait">
                <motion.div
                  key={pathname}
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
                >
                  {children}
                </motion.div>
              </AnimatePresence>
            </main>
          </div>
        </div>

        {/* Command Palette Dialog */}
        <Dialog open={cmdOpen} onOpenChange={setCmdOpen}>
          <DialogContent className="p-0 overflow-hidden max-w-lg rounded-[24px]">
            <DialogHeader className="sr-only">
              <DialogTitle>Command Palette</DialogTitle>
            </DialogHeader>
            <div className="flex items-center border-b border-border px-3">
              <Search className="h-4 w-4 text-muted-foreground mr-2" />
              <Input
                value={cmdQuery}
                onChange={(e) => setCmdQuery(e.target.value)}
                placeholder="Jump to workspace, places, contacts, automations, settings…"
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
                      className="w-full flex items-center justify-between rounded-xl px-3 py-2 text-sm hover:bg-accent text-left"
                    >
                      <span className="flex items-center gap-2.5">
                        <Icon className="h-4 w-4 text-muted-foreground" />
                        <span>{item.label}</span>
                      </span>
                      <span className="text-xs font-mono text-muted-foreground">
                        {item.group}
                      </span>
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
    </MotionConfig>
  );
}
