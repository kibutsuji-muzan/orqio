"use client";

import React from "react";
import {
  CheckCircle2,
  ExternalLink,
  Globe,
  Mail,
  Phone,
  Star,
  UserPlus,
} from "lucide-react";
import type { DiscoveredPlace } from "@/lib/types";
import { Button } from "@/components/ui/button";

export const CATEGORY_COLOR_MAP: Record<string, string> = {
  "Restaurants & Cafes": "#f59e0b",
  "Healthcare & Dental": "#10b981",
  "Real Estate & Property": "#0ea5e9",
  "Fitness & Wellness": "#ec4899",
  "Hotels & Hospitality": "#6366f1",
  "Professional Services": "#3b82f6",
  Automotive: "#ef4444",
  "Retail & Shopping": "#8b5cf6",
  "Other Businesses": "#71717a",
};

export function getCategoryColor(category: string): string {
  return CATEGORY_COLOR_MAP[category] ?? "#10b981";
}

export function PlacePopupCard({
  place,
  onImportSingle,
  compact = false,
}: {
  place: DiscoveredPlace;
  onImportSingle: (place: DiscoveredPlace) => void;
  compact?: boolean;
}) {
  const accent = getCategoryColor(place.category);
  const imported = Boolean(place.imported_contact_id);

  return (
    <div className={compact ? "min-w-[240px] max-w-[280px] text-zinc-900" : "space-y-2.5"}>
      <div className="flex items-start justify-between gap-2">
        <div className="space-y-1">
          <div className="flex items-center gap-1.5">
            <span
              className="inline-block h-2.5 w-2.5 shrink-0 rounded-full"
              style={{ backgroundColor: accent }}
            />
            <span className="text-[11px] font-medium text-muted-foreground">
              {place.category}
            </span>
          </div>
          <h4 className="text-sm font-semibold leading-snug">{place.name}</h4>
        </div>
        {place.rating != null && (
          <span className="inline-flex shrink-0 items-center gap-1 rounded-md bg-amber-500/10 px-1.5 py-0.5 text-[11px] font-medium text-amber-600 dark:text-amber-400">
            <Star className="h-3 w-3 fill-current" />
            {place.rating.toFixed(1)}
          </span>
        )}
      </div>

      {place.formatted_address && (
        <p className="text-xs text-muted-foreground leading-relaxed">
          {place.formatted_address}
        </p>
      )}

      <div className="grid grid-cols-1 gap-1 text-xs">
        {place.phone && (
          <a
            href={`tel:${place.phone}`}
            className="inline-flex items-center gap-1.5 text-foreground hover:text-emerald-600 dark:hover:text-emerald-400"
          >
            <Phone className="h-3.5 w-3.5 shrink-0 opacity-70" />
            <span className="font-mono text-[11px]">{place.phone}</span>
          </a>
        )}
        {place.email && (
          <a
            href={`mailto:${place.email}`}
            className="inline-flex items-center gap-1.5 text-emerald-700 hover:underline dark:text-emerald-400"
          >
            <Mail className="h-3.5 w-3.5 shrink-0 opacity-80" />
            <span className="truncate">{place.email}</span>
          </a>
        )}
        {place.website && (
          <a
            href={place.website}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1.5 text-foreground hover:text-emerald-600 dark:hover:text-emerald-400"
          >
            <Globe className="h-3.5 w-3.5 shrink-0 opacity-70" />
            <span className="truncate">{place.website.replace(/^https?:\/\//, "")}</span>
          </a>
        )}
      </div>

      <div className="flex items-center gap-2 pt-1">
        <Button
          size="sm"
          variant={imported ? "secondary" : "default"}
          className="h-7 flex-1 text-xs"
          disabled={imported}
          onClick={() => onImportSingle(place)}
        >
          {imported ? (
            <>
              <CheckCircle2 className="mr-1.5 h-3.5 w-3.5 text-emerald-500" />
              In Contacts
            </>
          ) : (
            <>
              <UserPlus className="mr-1.5 h-3.5 w-3.5" />
              Save to CRM
            </>
          )}
        </Button>
        {place.google_maps_uri && (
          <a
            href={place.google_maps_uri}
            target="_blank"
            rel="noreferrer"
            className="inline-flex h-7 items-center gap-1 rounded-md border border-border px-2 text-xs font-medium hover:bg-muted"
          >
            <ExternalLink className="h-3 w-3" />
            Maps
          </a>
        )}
      </div>
    </div>
  );
}
