"use client";

import React, { use, useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { AppShell } from "@/components/app-shell";
import { PlacesMap, getCategoryColor } from "@/components/places-map";
import { api, ApiClientError } from "@/lib/api";
import type {
  ContactList,
  DiscoveredPlace,
  Integration,
  PlaceCategoryCount,
} from "@/lib/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import {
  Building2,
  CheckCircle2,
  Compass,
  ExternalLink,
  Filter,
  Globe,
  KeyRound,
  Layers,
  Loader2,
  Mail,
  MapPin,
  Phone,
  Search,
  Settings2,
  SlidersHorizontal,
  Sparkles,
  Star,
  Trash2,
  UserPlus,
  Users,
} from "lucide-react";

const PRESET_CATEGORIES = [
  { value: "", label: "All Categories (Auto-Classify)" },
  { value: "Restaurants & Cafes", label: "Restaurants & Cafes" },
  { value: "Healthcare & Dental", label: "Healthcare & Dental" },
  { value: "Real Estate & Property", label: "Real Estate & Property" },
  { value: "Fitness & Wellness", label: "Fitness & Wellness" },
  { value: "Hotels & Hospitality", label: "Hotels & Hospitality" },
  { value: "Professional Services", label: "Professional Services" },
  { value: "Automotive", label: "Automotive" },
  { value: "Retail & Shopping", label: "Retail & Shopping" },
];

export default function PlacesDiscoveryPage({
  params,
}: {
  params: Promise<{ profileId: string }>;
}) {
  const { profileId } = use(params);

  // Discovery data state
  const [places, setPlaces] = useState<DiscoveredPlace[]>([]);
  const [categories, setCategories] = useState<PlaceCategoryCount[]>([]);
  const [total, setTotal] = useState(0);
  const [simulationMode, setSimulationMode] = useState(true);
  const [mapsInteg, setMapsInteg] = useState<Integration | null>(null);
  const [resolvedMapsJsKey, setResolvedMapsJsKey] = useState("");
  const [lists, setLists] = useState<ContactList[]>([]);
  const [loading, setLoading] = useState(true);

  // Search form state
  const [query, setQuery] = useState("coffee shops and dental clinics in Austin");
  const [searchCategory, setSearchCategory] = useState("");
  const [enrichEmails, setEnrichEmails] = useState(true);
  const [showAdvancedGeo, setShowAdvancedGeo] = useState(false);
  const [latitude, setLatitude] = useState("");
  const [longitude, setLongitude] = useState("");
  const [radiusMeters, setRadiusMeters] = useState("5000");
  const [searching, setSearching] = useState(false);

  // Directory filters & selection
  const [activeCategory, setActiveCategory] = useState("all");
  const [filterText, setFilterText] = useState("");
  const [importedFilter, setImportedFilter] = useState<"all" | "unimported" | "imported">("all");
  const [selectedPlaceId, setSelectedPlaceId] = useState<string | null>(null);
  const [checkedIds, setCheckedIds] = useState<string[]>([]);

  // Import CRM dialog
  const [importOpen, setImportOpen] = useState(false);
  const [importTargetIds, setImportTargetIds] = useState<string[]>([]);
  const [targetListId, setTargetListId] = useState("");
  const [newListName, setNewListName] = useState("");
  const [tagByCategory, setTagByCategory] = useState(true);
  const [emailOptIn, setEmailOptIn] = useState(true);
  const [waOptIn, setWaOptIn] = useState(false);
  const [importing, setImporting] = useState(false);

  // Maps API settings dialog
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [placesApiKey, setPlacesApiKey] = useState("");
  const [mapsJsApiKey, setMapsJsApiKey] = useState("");
  const [displayLabel, setDisplayLabel] = useState("Google Maps & Places");
  const [defaultLocation, setDefaultLocation] = useState("Austin, TX");
  const [defaultRadius, setDefaultRadius] = useState("5000");
  const [isEnabled, setIsEnabled] = useState(true);
  const [savingSettings, setSavingSettings] = useState(false);
  const [testingConn, setTestingConn] = useState(false);

  // Feedback banners
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const loadWorkspace = useCallback(async () => {
    const [placesRes, integRes, listsRes] = await Promise.all([
      api.listPlaces(profileId, { limit: 200 }).catch(() => ({
        items: [],
        categories: [],
        total: 0,
        simulation_mode: true,
        maps_js_api_key: null,
      })),
      api.getMapsIntegration(profileId).catch(() => []),
      api.listContactLists(profileId).catch(() => []),
    ]);

    setPlaces(placesRes.items);
    setCategories(placesRes.categories);
    setTotal(placesRes.total);
    setSimulationMode(placesRes.simulation_mode);
    setResolvedMapsJsKey(placesRes.maps_js_api_key ?? "");
    setLists(listsRes);

    const maps = integRes.find((i) => i.provider === "google_maps") ?? null;
    setMapsInteg(maps);
    if (maps) {
      const cfg = maps.config_json ?? {};
      setIsEnabled(maps.is_enabled);
      if (maps.display_label) setDisplayLabel(maps.display_label);
      if (typeof cfg.default_location === "string") setDefaultLocation(cfg.default_location);
      if (typeof cfg.default_radius_meters === "number") {
        setDefaultRadius(String(cfg.default_radius_meters));
      }
      if (typeof cfg.maps_js_api_key === "string") setMapsJsApiKey(cfg.maps_js_api_key);
    }
    setLoading(false);
  }, [profileId]);

  useEffect(() => {
    let mounted = true;
    Promise.all([
      api.listPlaces(profileId, { limit: 200 }).catch(() => ({
        items: [],
        categories: [],
        total: 0,
        simulation_mode: true,
        maps_js_api_key: null,
      })),
      api.getMapsIntegration(profileId).catch(() => []),
      api.listContactLists(profileId).catch(() => []),
    ]).then(([placesRes, integRes, listsRes]) => {
      if (!mounted) return;
      setPlaces(placesRes.items);
      setCategories(placesRes.categories);
      setTotal(placesRes.total);
      setSimulationMode(placesRes.simulation_mode);
      setResolvedMapsJsKey(placesRes.maps_js_api_key ?? "");
      setLists(listsRes);

      const maps = integRes.find((i) => i.provider === "google_maps") ?? null;
      setMapsInteg(maps);
      if (maps) {
        const cfg = maps.config_json ?? {};
        setIsEnabled(maps.is_enabled);
        if (maps.display_label) setDisplayLabel(maps.display_label);
        if (typeof cfg.default_location === "string") setDefaultLocation(cfg.default_location);
        if (typeof cfg.default_radius_meters === "number") {
          setDefaultRadius(String(cfg.default_radius_meters));
        }
        if (typeof cfg.maps_js_api_key === "string") setMapsJsApiKey(cfg.maps_js_api_key);
      }
      if (placesRes.items.length > 0) {
        setSelectedPlaceId((prev) => prev ?? placesRes.items[0].id);
      }
      setLoading(false);
    });
    return () => {
      mounted = false;
    };
  }, [profileId]);

  const filteredPlaces = useMemo(() => {
    const q = filterText.trim().toLowerCase();
    return places.filter((p) => {
      if (activeCategory !== "all" && p.category !== activeCategory) return false;
      if (importedFilter === "imported" && !p.imported_contact_id) return false;
      if (importedFilter === "unimported" && p.imported_contact_id) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        (p.formatted_address ?? "").toLowerCase().includes(q) ||
        (p.phone ?? "").toLowerCase().includes(q) ||
        (p.email ?? "").toLowerCase().includes(q) ||
        (p.website ?? "").toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q)
      );
    });
  }, [places, activeCategory, importedFilter, filterText]);

  const groupedPlaces = useMemo(() => {
    const groups = new Map<string, DiscoveredPlace[]>();
    for (const place of filteredPlaces) {
      const existing = groups.get(place.category) ?? [];
      existing.push(place);
      groups.set(place.category, existing);
    }
    return Array.from(groups.entries()).sort((a, b) => b[1].length - a[1].length);
  }, [filteredPlaces]);

  const handleSearch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!query.trim()) return;
    setSearching(true);
    setErrorMsg(null);
    setNotice(null);
    try {
      const latNum = latitude.trim() ? Number(latitude) : undefined;
      const lngNum = longitude.trim() ? Number(longitude) : undefined;
      const radNum = radiusMeters.trim() ? Number(radiusMeters) : undefined;

      const res = await api.searchPlaces(profileId, {
        query: query.trim(),
        category: searchCategory || undefined,
        latitude: Number.isFinite(latNum) ? latNum : undefined,
        longitude: Number.isFinite(lngNum) ? lngNum : undefined,
        radius_meters: Number.isFinite(radNum) ? radNum : undefined,
        max_results: 20,
        enrich_emails: enrichEmails,
      });

      await loadWorkspace();
      if (res.items.length > 0) {
        setSelectedPlaceId(res.items[0].id);
      }
      setActiveCategory("all");
      setNotice(
        `Discovered ${res.newly_found} business${res.newly_found === 1 ? "" : "es"}${
          res.simulation_used ? " via Simulation Directory (add a Places API key for live Google data)" : " via Google Places API"
        }.`
      );
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Place discovery search failed.");
    } finally {
      setSearching(false);
    }
  };

  const openImportDialog = (ids: string[]) => {
    if (ids.length === 0) return;
    setImportTargetIds(ids);
    setNewListName((prev) => prev || `Maps: ${query.trim().slice(0, 32)}`);
    setImportOpen(true);
  };

  const handleConfirmImport = async () => {
    if (importTargetIds.length === 0) return;
    setImporting(true);
    setErrorMsg(null);
    try {
      const res = await api.importPlacesToContacts(profileId, {
        place_ids: importTargetIds,
        list_id: targetListId || undefined,
        list_name: !targetListId && newListName.trim() ? newListName.trim() : undefined,
        tag_by_category: tagByCategory,
        email_opt_in: emailOptIn,
        whatsapp_opt_in: waOptIn,
      });
      setImportOpen(false);
      setCheckedIds([]);
      await loadWorkspace();
      setNotice(
        `Imported ${res.imported} business contact${res.imported === 1 ? "" : "s"} into CRM${
          res.skipped > 0 ? ` (${res.skipped} already imported/skipped)` : ""
        }.`
      );
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Failed to import places into CRM.");
    } finally {
      setImporting(false);
    }
  };

  const handleSaveSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingSettings(true);
    setErrorMsg(null);
    try {
      const updated = await api.connectMapsIntegration(profileId, {
        places_api_key: placesApiKey.trim() || undefined,
        maps_js_api_key: mapsJsApiKey.trim(),
        display_label: displayLabel.trim() || "Google Maps & Places",
        default_location: defaultLocation.trim() || undefined,
        default_radius_meters: Number(defaultRadius) || 5000,
        is_enabled: isEnabled,
      });
      setMapsInteg(updated);
      setPlacesApiKey("");
      setSettingsOpen(false);
      setNotice("Google Maps & Places configuration saved securely.");
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Could not save Maps settings.");
    } finally {
      setSavingSettings(false);
    }
  };

  const handleTestConnection = async () => {
    setTestingConn(true);
    setErrorMsg(null);
    try {
      const res = await api.testMapsIntegration(profileId);
      await loadWorkspace();
      setNotice(res.message);
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Maps connection test failed.");
    } finally {
      setTestingConn(false);
    }
  };

  const handleDisconnect = async () => {
    setErrorMsg(null);
    try {
      await api.disconnectMapsIntegration(profileId);
      await loadWorkspace();
      setNotice("Google Maps credentials disconnected for this profile.");
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Disconnect failed.");
    }
  };

  const handleDeletePlace = async (placeId: string) => {
    try {
      await api.deletePlace(profileId, placeId);
      setCheckedIds((prev) => prev.filter((id) => id !== placeId));
      if (selectedPlaceId === placeId) setSelectedPlaceId(null);
      await loadWorkspace();
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Failed to remove place.");
    }
  };

  const handleClearAll = async () => {
    try {
      const res = await api.clearPlaces(profileId);
      setCheckedIds([]);
      setSelectedPlaceId(null);
      await loadWorkspace();
      setNotice(`Cleared ${res.removed} saved places from this profile workspace.`);
    } catch (e) {
      setErrorMsg(e instanceof ApiClientError ? e.message : "Failed to clear places.");
    }
  };

  const toggleChecked = (id: string) => {
    setCheckedIds((prev) =>
      prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id]
    );
  };

  const selectAllVisible = () => {
    const visibleIds = filteredPlaces.map((p) => p.id);
    const allSelected =
      visibleIds.length > 0 && visibleIds.every((id) => checkedIds.includes(id));
    if (allSelected) {
      setCheckedIds((prev) => prev.filter((id) => !visibleIds.includes(id)));
    } else {
      setCheckedIds(Array.from(new Set([...checkedIds, ...visibleIds])));
    }
  };

  const hasStoredPlacesKey = Boolean(mapsInteg?.config_json?.has_places_api_key);
  const configuredJsKey =
    typeof mapsInteg?.config_json?.maps_js_api_key === "string"
      ? mapsInteg.config_json.maps_js_api_key
      : "";

  return (
    <AppShell profileId={profileId}>
      <div className="space-y-6">
        {/* Page Header */}
        <div className="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2.5">
              <h1 className="text-2xl font-semibold tracking-tight">
                Places & Maps Discovery
              </h1>
              {hasStoredPlacesKey ? (
                <Badge className="bg-emerald-500/15 text-emerald-700 hover:bg-emerald-500/20 dark:text-emerald-400 border-emerald-500/30">
                  <span className="mr-1.5 h-1.5 w-1.5 rounded-full bg-emerald-500" />
                  Places API Key Connected
                </Badge>
              ) : simulationMode ? (
                <Badge variant="secondary" className="border border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300">
                  <Compass className="mr-1 h-3 w-3" />
                  Simulation Radar
                </Badge>
              ) : (
                <Badge variant="destructive">Needs Places API Key</Badge>
              )}
            </div>
            <p className="text-sm text-muted-foreground">
              Discover categorized businesses with phone, address, website, and public email, inspect pins on the map, and import leads into this profile&apos;s CRM.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              render={<Link href={`/p/${profileId}/contacts`} />}
              nativeButton={false}
            >
              <Users className="mr-1.5 h-4 w-4" />
              CRM Contacts
            </Button>
            <Button
              variant="outline"
              size="sm"
              onClick={() => setSettingsOpen(true)}
            >
              <Settings2 className="mr-1.5 h-4 w-4" />
              Maps API Settings
            </Button>
            {places.length > 0 && (
              <Button variant="ghost" size="sm" onClick={handleClearAll}>
                <Trash2 className="mr-1.5 h-4 w-4 text-muted-foreground" />
                Clear
              </Button>
            )}
          </div>
        </div>

        {/* Status Feedback */}
        {notice && (
          <div className="flex items-center justify-between rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-sm text-emerald-700 dark:text-emerald-300">
            <div className="flex items-center gap-2">
              <CheckCircle2 className="h-4 w-4 shrink-0" />
              <span>{notice}</span>
            </div>
            <button
              type="button"
              onClick={() => setNotice(null)}
              className="text-xs opacity-70 hover:opacity-100"
            >
              Dismiss
            </button>
          </div>
        )}
        {errorMsg && (
          <div className="flex items-center justify-between rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-2.5 text-sm text-destructive">
            <span>{errorMsg}</span>
            <button
              type="button"
              onClick={() => setErrorMsg(null)}
              className="text-xs opacity-70 hover:opacity-100"
            >
              Dismiss
            </button>
          </div>
        )}

        {/* Search & Discovery Bar */}
        <Card className="border-border/80">
          <CardContent className="pt-5">
            <form onSubmit={handleSearch} className="space-y-4">
              <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
                <div className="md:col-span-6 relative">
                  <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
                  <Input
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    placeholder="Search businesses, niches, or cities (e.g. 'dental clinics in Austin')"
                    className="pl-9 h-10"
                  />
                </div>
                <div className="md:col-span-3">
                  <select
                    value={searchCategory}
                    onChange={(e) => setSearchCategory(e.target.value)}
                    className="h-10 w-full rounded-lg border border-input bg-background px-3 text-sm outline-none focus:ring-2 focus:ring-ring"
                  >
                    {PRESET_CATEGORIES.map((c) => (
                      <option key={c.value} value={c.value}>
                        {c.label}
                      </option>
                    ))}
                  </select>
                </div>
                <div className="md:col-span-3 flex gap-2">
                  <Button
                    type="submit"
                    disabled={searching || !query.trim()}
                    className="h-10 flex-1 bg-emerald-600 text-white hover:bg-emerald-700"
                  >
                    {searching ? (
                      <>
                        <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                        Discovering...
                      </>
                    ) : (
                      <>
                        <Sparkles className="mr-2 h-4 w-4" />
                        Discover Places
                      </>
                    )}
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="icon"
                    className="h-10 w-10 shrink-0"
                    onClick={() => setShowAdvancedGeo((v) => !v)}
                    title="Location bias & email enrichment options"
                  >
                    <SlidersHorizontal className="h-4 w-4" />
                  </Button>
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3 pt-1 text-xs text-muted-foreground">
                <div className="flex items-center gap-2.5">
                  <Switch
                    id="enrich-emails"
                    checked={enrichEmails}
                    onCheckedChange={setEnrichEmails}
                  />
                  <Label htmlFor="enrich-emails" className="cursor-pointer text-xs font-normal">
                    Extract public business emails from official websites during discovery
                  </Label>
                </div>
                <div className="flex items-center gap-3 font-mono text-[11px]">
                  <span>Total saved: {total}</span>
                  <span>Categories: {categories.length}</span>
                </div>
              </div>

              {showAdvancedGeo && (
                <div className="grid grid-cols-1 gap-3 rounded-lg border border-border/70 bg-muted/30 p-3 sm:grid-cols-3">
                  <div className="space-y-1">
                    <Label className="text-xs">Center Latitude (optional)</Label>
                    <Input
                      value={latitude}
                      onChange={(e) => setLatitude(e.target.value)}
                      placeholder="e.g. 30.2672"
                      className="h-8 font-mono text-xs"
                    />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-xs">Center Longitude (optional)</Label>
                    <Input
                      value={longitude}
                      onChange={(e) => setLongitude(e.target.value)}
                      placeholder="e.g. -97.7431"
                      className="h-8 font-mono text-xs"
                    />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-xs">Search Radius (meters)</Label>
                    <Input
                      value={radiusMeters}
                      onChange={(e) => setRadiusMeters(e.target.value)}
                      placeholder="5000"
                      className="h-8 font-mono text-xs"
                    />
                  </div>
                </div>
              )}
            </form>
          </CardContent>
        </Card>

        {/* Categorized Filter Bar + Bulk Actions */}
        <div className="flex flex-col gap-3 rounded-xl border border-border/70 bg-card/60 p-3">
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={() => setActiveCategory("all")}
              className={`inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-medium transition-colors ${
                activeCategory === "all"
                  ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                  : "border-border bg-background text-muted-foreground hover:text-foreground"
              }`}
            >
              <Layers className="h-3 w-3" />
              All Categories
              <span className="font-mono text-[11px] opacity-80">({total})</span>
            </button>

            {categories.map((cat) => {
              const active = activeCategory === cat.category;
              const color = getCategoryColor(cat.category);
              return (
                <button
                  key={cat.category}
                  type="button"
                  onClick={() => setActiveCategory(cat.category)}
                  className={`inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-medium transition-colors ${
                    active
                      ? "border-zinc-900 bg-zinc-900 text-white dark:border-zinc-100 dark:bg-zinc-100 dark:text-zinc-900"
                      : "border-border bg-background text-muted-foreground hover:text-foreground"
                  }`}
                >
                  <span
                    className="h-2 w-2 rounded-full shrink-0"
                    style={{ backgroundColor: color }}
                  />
                  <span>{cat.category}</span>
                  <span className="font-mono text-[11px] opacity-75">({cat.count})</span>
                </button>
              );
            })}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/60 pt-2.5">
            <div className="flex flex-wrap items-center gap-2">
              <div className="relative w-56">
                <Filter className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
                <Input
                  value={filterText}
                  onChange={(e) => setFilterText(e.target.value)}
                  placeholder="Filter name, phone, email..."
                  className="h-8 pl-8 text-xs"
                />
              </div>
              <select
                value={importedFilter}
                onChange={(e) =>
                  setImportedFilter(e.target.value as "all" | "unimported" | "imported")
                }
                className="h-8 rounded-md border border-input bg-background px-2.5 text-xs outline-none"
              >
                <option value="all">All Statuses</option>
                <option value="unimported">Not in CRM</option>
                <option value="imported">Imported to CRM</option>
              </select>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-8 text-xs"
                onClick={selectAllVisible}
                disabled={filteredPlaces.length === 0}
              >
                {filteredPlaces.length > 0 &&
                filteredPlaces.every((p) => checkedIds.includes(p.id))
                  ? "Deselect Visible"
                  : `Select Visible (${filteredPlaces.length})`}
              </Button>
            </div>

            <div className="flex items-center gap-2">
              {checkedIds.length > 0 && (
                <Button
                  size="sm"
                  className="h-8 bg-emerald-600 text-white hover:bg-emerald-700"
                  onClick={() => openImportDialog(checkedIds)}
                >
                  <UserPlus className="mr-1.5 h-3.5 w-3.5" />
                  Import Selected ({checkedIds.length}) to CRM
                </Button>
              )}
            </div>
          </div>
        </div>

        {/* Split Directory + Map View */}
        {loading ? (
          <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
            <div className="space-y-3 lg:col-span-5">
              <Skeleton className="h-36 w-full rounded-xl" />
              <Skeleton className="h-36 w-full rounded-xl" />
              <Skeleton className="h-36 w-full rounded-xl" />
            </div>
            <Skeleton className="h-[560px] lg:col-span-7 lg:h-[680px] rounded-xl" />
          </div>
        ) : (
          <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
            {/* Categorized Places Directory */}
            <div className="lg:col-span-5 space-y-4 lg:max-h-[680px] lg:overflow-y-auto lg:pr-1">
              {groupedPlaces.length === 0 ? (
                <Card className="border-dashed">
                  <CardHeader>
                    <CardTitle className="text-base">No matching places</CardTitle>
                    <CardDescription>
                      {places.length === 0
                        ? "Search for a business type and city above to discover places, inspect their contact channels, and plot them on the map."
                        : "Adjust your category filter or search text to view matching businesses."}
                    </CardDescription>
                  </CardHeader>
                </Card>
              ) : (
                groupedPlaces.map(([categoryName, items]) => (
                  <div key={categoryName} className="space-y-2.5">
                    <div className="sticky top-0 z-10 flex items-center justify-between rounded-lg bg-background/95 px-2 py-1.5 backdrop-blur-sm border border-border/60">
                      <div className="flex items-center gap-2">
                        <span
                          className="h-2.5 w-2.5 rounded-full"
                          style={{ backgroundColor: getCategoryColor(categoryName) }}
                        />
                        <h2 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                          {categoryName}
                        </h2>
                      </div>
                      <Badge variant="secondary" className="font-mono text-[11px]">
                        {items.length}
                      </Badge>
                    </div>

                    {items.map((place) => {
                      const isSelected = selectedPlaceId === place.id;
                      const isChecked = checkedIds.includes(place.id);
                      const isImported = Boolean(place.imported_contact_id);

                      return (
                        <Card
                          key={place.id}
                          onClick={() => setSelectedPlaceId(place.id)}
                          className={`cursor-pointer transition-all ${
                            isSelected
                              ? "border-emerald-500 ring-1 ring-emerald-500/40 bg-emerald-500/[0.03]"
                              : "hover:border-zinc-400 dark:hover:border-zinc-700"
                          }`}
                        >
                          <CardContent className="p-4 space-y-2.5">
                            <div className="flex items-start justify-between gap-2">
                              <div className="flex items-start gap-2.5 min-w-0">
                                <input
                                  type="checkbox"
                                  checked={isChecked}
                                  onClick={(e) => e.stopPropagation()}
                                  onChange={() => toggleChecked(place.id)}
                                  className="mt-1 h-4 w-4 rounded border-zinc-400 accent-emerald-600"
                                  aria-label={`Select ${place.name}`}
                                />
                                <div className="min-w-0 space-y-0.5">
                                  <div className="flex items-center gap-2">
                                    <h3 className="truncate text-sm font-semibold">
                                      {place.name}
                                    </h3>
                                    {isImported && (
                                      <Badge
                                        variant="secondary"
                                        className="shrink-0 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 text-[10px]"
                                      >
                                        In CRM
                                      </Badge>
                                    )}
                                  </div>
                                  <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
                                    <span className="inline-flex items-center gap-1">
                                      <Building2 className="h-3 w-3" />
                                      {place.primary_type || place.category}
                                    </span>
                                    {place.rating != null && (
                                      <span className="inline-flex items-center gap-0.5 text-amber-600 dark:text-amber-400 font-medium">
                                        <Star className="h-3 w-3 fill-current" />
                                        {place.rating.toFixed(1)}
                                        {place.user_rating_count != null && (
                                          <span className="text-muted-foreground font-normal">
                                            ({place.user_rating_count})
                                          </span>
                                        )}
                                      </span>
                                    )}
                                  </div>
                                </div>
                              </div>

                              <button
                                type="button"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  handleDeletePlace(place.id);
                                }}
                                className="rounded p-1 text-muted-foreground hover:bg-muted hover:text-destructive"
                                title="Remove place"
                              >
                                <Trash2 className="h-3.5 w-3.5" />
                              </button>
                            </div>

                            {place.formatted_address && (
                              <p className="flex items-start gap-1.5 text-xs text-muted-foreground leading-relaxed">
                                <MapPin className="mt-0.5 h-3.5 w-3.5 shrink-0 opacity-70" />
                                <span>{place.formatted_address}</span>
                              </p>
                            )}

                            <div className="grid grid-cols-1 gap-1 pt-0.5 text-xs">
                              {place.phone && (
                                <div className="flex items-center gap-1.5">
                                  <Phone className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                                  <a
                                    href={`tel:${place.phone}`}
                                    onClick={(e) => e.stopPropagation()}
                                    className="font-mono text-[11px] hover:underline"
                                  >
                                    {place.phone}
                                  </a>
                                </div>
                              )}
                              {place.email && (
                                <div className="flex items-center gap-1.5 text-emerald-700 dark:text-emerald-400">
                                  <Mail className="h-3.5 w-3.5 shrink-0" />
                                  <a
                                    href={`mailto:${place.email}`}
                                    onClick={(e) => e.stopPropagation()}
                                    className="truncate hover:underline"
                                  >
                                    {place.email}
                                  </a>
                                </div>
                              )}
                              {place.website && (
                                <div className="flex items-center gap-1.5 text-muted-foreground">
                                  <Globe className="h-3.5 w-3.5 shrink-0" />
                                  <a
                                    href={place.website}
                                    target="_blank"
                                    rel="noreferrer"
                                    onClick={(e) => e.stopPropagation()}
                                    className="truncate hover:text-foreground hover:underline"
                                  >
                                    {place.website.replace(/^https?:\/\//, "")}
                                  </a>
                                </div>
                              )}
                            </div>

                            <div className="flex items-center justify-between gap-2 border-t border-border/50 pt-2">
                              <span className="font-mono text-[10px] text-muted-foreground">
                                {place.latitude.toFixed(4)}, {place.longitude.toFixed(4)}
                              </span>
                              <div className="flex items-center gap-1.5">
                                {place.google_maps_uri && (
                                  <a
                                    href={place.google_maps_uri}
                                    target="_blank"
                                    rel="noreferrer"
                                    onClick={(e) => e.stopPropagation()}
                                    className="inline-flex h-7 items-center gap-1 rounded-md border border-border px-2 text-[11px] font-medium hover:bg-muted"
                                  >
                                    <ExternalLink className="h-3 w-3" />
                                    Maps
                                  </a>
                                )}
                                <Button
                                  size="sm"
                                  variant={isImported ? "secondary" : "outline"}
                                  className="h-7 text-[11px]"
                                  disabled={isImported}
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    openImportDialog([place.id]);
                                  }}
                                >
                                  <UserPlus className="mr-1 h-3 w-3" />
                                  {isImported ? "Imported" : "Import"}
                                </Button>
                              </div>
                            </div>
                          </CardContent>
                        </Card>
                      );
                    })}
                  </div>
                ))
              )}
            </div>

            {/* Interactive Map Viewport */}
            <div className="lg:col-span-7 h-[520px] lg:h-[680px]">
              <PlacesMap
                places={filteredPlaces}
                selectedPlaceId={selectedPlaceId}
                onSelectPlace={(p) => setSelectedPlaceId(p.id)}
                onImportSingle={(p) => openImportDialog([p.id])}
                mapsJsApiKey={resolvedMapsJsKey || configuredJsKey}
                onOpenSettings={() => setSettingsOpen(true)}
              />
            </div>
          </div>
        )}

        {/* Import to CRM Dialog */}
        <Dialog open={importOpen} onOpenChange={setImportOpen}>
          <DialogContent className="sm:max-w-md">
            <DialogHeader>
              <DialogTitle>Import Places to Profile CRM</DialogTitle>
              <DialogDescription>
                Create contacts for {importTargetIds.length} selected business
                {importTargetIds.length === 1 ? "" : "es"} with normalized phone, email, address, and Google Maps metadata.
              </DialogDescription>
            </DialogHeader>
            <div className="space-y-4 pt-2">
              <div className="space-y-1.5">
                <Label>Add to Existing List (optional)</Label>
                <select
                  value={targetListId}
                  onChange={(e) => setTargetListId(e.target.value)}
                  className="h-9 w-full rounded-md border border-input bg-background px-3 text-sm"
                >
                  <option value="">Create a new list below</option>
                  {lists.map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.name} ({l.member_count})
                    </option>
                  ))}
                </select>
              </div>

              {!targetListId && (
                <div className="space-y-1.5">
                  <Label>New List Name (optional)</Label>
                  <Input
                    value={newListName}
                    onChange={(e) => setNewListName(e.target.value)}
                    placeholder="e.g. Austin Dental Clinics"
                  />
                </div>
              )}

              <div className="space-y-2.5 rounded-lg border border-border p-3">
                <div className="flex items-center justify-between">
                  <Label htmlFor="imp-tag" className="text-xs font-medium">
                    Auto-tag contacts by place category
                  </Label>
                  <Switch
                    id="imp-tag"
                    checked={tagByCategory}
                    onCheckedChange={setTagByCategory}
                  />
                </div>
                <div className="flex items-center justify-between">
                  <Label htmlFor="imp-email-opt" className="text-xs font-medium">
                    Mark Email Opt-In
                  </Label>
                  <Switch
                    id="imp-email-opt"
                    checked={emailOptIn}
                    onCheckedChange={setEmailOptIn}
                  />
                </div>
                <div className="flex items-center justify-between">
                  <Label htmlFor="imp-wa-opt" className="text-xs font-medium">
                    Mark WhatsApp Opt-In
                  </Label>
                  <Switch
                    id="imp-wa-opt"
                    checked={waOptIn}
                    onCheckedChange={setWaOptIn}
                  />
                </div>
              </div>

              <div className="flex justify-end gap-2 pt-2">
                <Button variant="outline" onClick={() => setImportOpen(false)}>
                  Cancel
                </Button>
                <Button
                  onClick={handleConfirmImport}
                  disabled={importing}
                  className="bg-emerald-600 text-white hover:bg-emerald-700"
                >
                  {importing ? "Importing..." : `Import ${importTargetIds.length} Contacts`}
                </Button>
              </div>
            </div>
          </DialogContent>
        </Dialog>

        {/* Maps API Configuration Dialog */}
        <Dialog open={settingsOpen} onOpenChange={setSettingsOpen}>
          <DialogContent className="sm:max-w-lg">
            <DialogHeader>
              <DialogTitle>Google Maps & Places Integration</DialogTitle>
              <DialogDescription>
                Credentials are encrypted at rest per profile with AES-256-GCM and never exposed to browser JavaScript.
              </DialogDescription>
            </DialogHeader>
            <form onSubmit={handleSaveSettings} className="space-y-4 pt-2">
              <div className="flex items-center justify-between rounded-lg border border-border p-3">
                <div>
                  <p className="text-sm font-medium">Enable Maps & Places Discovery</p>
                  <p className="text-xs text-muted-foreground">
                    Status: {mapsInteg?.connection_status ?? "not connected"}
                  </p>
                </div>
                <Switch checked={isEnabled} onCheckedChange={setIsEnabled} />
              </div>

              <div className="space-y-1.5">
                <div className="flex items-center justify-between">
                  <Label htmlFor="places-key">Google Places API Key (Server-side)</Label>
                  {hasStoredPlacesKey && (
                    <Badge variant="secondary" className="text-[10px]">
                      <KeyRound className="mr-1 h-3 w-3 text-emerald-500" />
                      Encrypted Key Stored
                    </Badge>
                  )}
                </div>
                <Input
                  id="places-key"
                  type="password"
                  value={placesApiKey}
                  onChange={(e) => setPlacesApiKey(e.target.value)}
                  placeholder={
                    hasStoredPlacesKey
                      ? "Leave blank to keep existing encrypted key"
                      : "AIza... (Places API New enabled)"
                  }
                />
                <p className="text-[11px] text-muted-foreground">
                  Used strictly by the Rust backend for Text Search (New) & website email enrichment.
                </p>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="maps-js-key">
                  Maps JavaScript API Key (Optional, Browser Tile Key)
                </Label>
                <Input
                  id="maps-js-key"
                  value={mapsJsApiKey}
                  onChange={(e) => setMapsJsApiKey(e.target.value)}
                  placeholder="Optional HTTP-referrer restricted browser key"
                />
                <p className="text-[11px] text-muted-foreground">
                  When omitted, Orqio renders an interactive Coordinate Radar map so you can inspect & select every pin without billing setup.
                </p>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="space-y-1.5">
                  <Label>Integration Label</Label>
                  <Input
                    value={displayLabel}
                    onChange={(e) => setDisplayLabel(e.target.value)}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label>Default Location</Label>
                  <Input
                    value={defaultLocation}
                    onChange={(e) => setDefaultLocation(e.target.value)}
                    placeholder="Austin, TX"
                  />
                </div>
              </div>

              <div className="space-y-1.5">
                <Label>Default Radius (meters)</Label>
                <Input
                  type="number"
                  value={defaultRadius}
                  onChange={(e) => setDefaultRadius(e.target.value)}
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3">
                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={handleTestConnection}
                    disabled={testingConn}
                  >
                    {testingConn ? "Testing..." : "Test Connection"}
                  </Button>
                  {mapsInteg && mapsInteg.connection_status !== "disconnected" && (
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      onClick={handleDisconnect}
                      className="text-destructive hover:text-destructive"
                    >
                      Disconnect
                    </Button>
                  )}
                </div>
                <div className="flex items-center gap-2">
                  <Button type="button" variant="outline" onClick={() => setSettingsOpen(false)}>
                    Close
                  </Button>
                  <Button
                    type="submit"
                    disabled={savingSettings}
                    className="bg-emerald-600 text-white hover:bg-emerald-700"
                  >
                    {savingSettings ? "Saving..." : "Save Configuration"}
                  </Button>
                </div>
              </div>
            </form>
          </DialogContent>
        </Dialog>
      </div>
    </AppShell>
  );
}
