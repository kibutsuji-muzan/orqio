"use client";

import React, { useEffect, useMemo } from "react";
import { useMap } from "react-leaflet";
import { Compass, MapPin } from "lucide-react";
import type { DiscoveredPlace } from "@/lib/types";
import {
  Map,
  MapFullscreenControl,
  MapLocateControl,
  MapMarker,
  MapPopup,
  MapTileLayer,
  MapTooltip,
  MapZoomControl,
} from "@/components/ui/map";
import { Button } from "@/components/ui/button";
import { PlacePopupCard, getCategoryColor } from "@/components/place-popup-card";

function ShadcnMapViewportSync({
  places,
  selectedPlace,
}: {
  places: DiscoveredPlace[];
  selectedPlace: DiscoveredPlace | null;
}) {
  const map = useMap();

  useEffect(() => {
    if (places.length === 0) return;
    if (selectedPlace) {
      map.panTo([selectedPlace.latitude, selectedPlace.longitude], { animate: true });
      return;
    }
    if (places.length === 1) {
      map.setView([places[0].latitude, places[0].longitude], 14, { animate: true });
      return;
    }
    const bounds = places.map((p) => [p.latitude, p.longitude] as [number, number]);
    map.fitBounds(bounds, { padding: [48, 48], maxZoom: 15 });
  }, [map, places, selectedPlace]);

  return null;
}

export function ShadcnPlacesMap({
  places,
  selectedPlace,
  onSelectPlace,
  onImportSingle,
  onOpenSettings,
}: {
  places: DiscoveredPlace[];
  selectedPlace: DiscoveredPlace | null;
  onSelectPlace: (place: DiscoveredPlace) => void;
  onImportSingle: (place: DiscoveredPlace) => void;
  onOpenSettings: () => void;
}) {
  const defaultCenter: [number, number] = useMemo(() => {
    if (selectedPlace) return [selectedPlace.latitude, selectedPlace.longitude];
    if (places.length > 0) return [places[0].latitude, places[0].longitude];
    return [30.2672, -97.7431];
  }, [places, selectedPlace]);

  const categoriesPresent = useMemo(() => {
    const set = new Set<string>();
    for (const p of places) set.add(p.category);
    return Array.from(set);
  }, [places]);

  return (
    <div className="relative h-full w-full overflow-hidden rounded-xl border border-border">
      {/* Top-left status overlay */}
      <div className="pointer-events-none absolute left-3 top-3 z-[500] flex flex-wrap items-center gap-2">
        <div className="pointer-events-auto flex items-center gap-2 rounded-lg border border-border/80 bg-background/90 px-2.5 py-1.5 backdrop-blur-md shadow-sm">
          <Compass className="h-3.5 w-3.5 text-emerald-500" />
          <span className="text-xs font-medium">
            OpenStreetMap · {places.length} {places.length === 1 ? "place" : "places"}
          </span>
        </div>
        <Button
          size="sm"
          variant="secondary"
          className="pointer-events-auto h-7 text-[11px] bg-background/90 backdrop-blur-md border border-border/80 shadow-sm"
          onClick={onOpenSettings}
        >
          Google Maps Tile Settings
        </Button>
      </div>

      {/* Category color legend */}
      {categoriesPresent.length > 0 && (
        <div className="pointer-events-auto absolute bottom-3 left-3 z-[500] flex max-w-[65%] flex-wrap gap-1.5 rounded-lg border border-border/80 bg-background/90 px-2.5 py-1.5 backdrop-blur-md shadow-sm">
          {categoriesPresent.map((cat) => (
            <div
              key={cat}
              className="inline-flex items-center gap-1.5 text-[11px] text-muted-foreground"
            >
              <span
                className="h-2 w-2 rounded-full shrink-0"
                style={{ backgroundColor: getCategoryColor(cat) }}
              />
              <span>{cat}</span>
            </div>
          ))}
        </div>
      )}

      <Map
        center={defaultCenter}
        zoom={12}
        className="h-full w-full rounded-xl z-0"
      >
        <MapTileLayer />
        <MapZoomControl position="top-3 right-3" />
        <MapFullscreenControl position="top-14 right-3" />
        <MapLocateControl position="bottom-3 right-3" />
        <ShadcnMapViewportSync places={places} selectedPlace={selectedPlace} />

        {places.map((place) => {
          const isSelected = selectedPlace?.id === place.id;
          const color = getCategoryColor(place.category);
          return (
            <MapMarker
              key={place.id}
              position={[place.latitude, place.longitude]}
              iconAnchor={isSelected ? [16, 32] : [14, 28]}
              eventHandlers={{
                click: () => onSelectPlace(place),
              }}
              icon={
                <div
                  style={{
                    backgroundColor: color,
                    width: isSelected ? "32px" : "28px",
                    height: isSelected ? "32px" : "28px",
                  }}
                  className={`flex items-center justify-center rounded-full border-2 shadow-md transition-transform ${
                    isSelected
                      ? "border-white ring-2 ring-zinc-900 dark:ring-white scale-110"
                      : "border-white dark:border-zinc-900"
                  }`}
                >
                  <MapPin className="h-3.5 w-3.5 text-white" />
                </div>
              }
            >
              <MapTooltip side="top" sideOffset={16}>
                <span className="font-medium">{place.name}</span>
              </MapTooltip>
              <MapPopup className="w-72 p-3.5">
                <PlacePopupCard place={place} onImportSingle={onImportSingle} />
              </MapPopup>
            </MapMarker>
          );
        })}
      </Map>
    </div>
  );
}
