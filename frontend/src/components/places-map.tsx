"use client";

import React, { useEffect, useMemo, useState } from "react";
import dynamic from "next/dynamic";
import {
  APIProvider,
  AdvancedMarker,
  InfoWindow,
  Map as GoogleMap,
  Pin,
  useMap as useGoogleMap,
} from "@vis.gl/react-google-maps";
import type { DiscoveredPlace } from "@/lib/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { PlacePopupCard, getCategoryColor } from "@/components/place-popup-card";

export { getCategoryColor, CATEGORY_COLOR_MAP } from "@/components/place-popup-card";

const ShadcnPlacesMap = dynamic(
  () => import("@/components/shadcn-places-map").then((m) => m.ShadcnPlacesMap),
  {
    ssr: false,
    loading: () => (
      <div className="flex h-full w-full items-center justify-center rounded-xl border border-border bg-muted/30 text-xs text-muted-foreground">
        Loading interactive map…
      </div>
    ),
  }
);

interface PlacesMapProps {
  places: DiscoveredPlace[];
  selectedPlaceId: string | null;
  onSelectPlace: (place: DiscoveredPlace) => void;
  onImportSingle: (place: DiscoveredPlace) => void;
  mapsJsApiKey?: string | null;
  onOpenSettings: () => void;
}

function GoogleMapViewportSync({
  places,
  selectedPlace,
}: {
  places: DiscoveredPlace[];
  selectedPlace: DiscoveredPlace | null;
}) {
  const map = useGoogleMap();

  useEffect(() => {
    if (!map || places.length === 0) return;
    if (selectedPlace) {
      map.panTo({ lat: selectedPlace.latitude, lng: selectedPlace.longitude });
      return;
    }
    if (places.length === 1) {
      map.setCenter({ lat: places[0].latitude, lng: places[0].longitude });
      map.setZoom(14);
      return;
    }
    let north = -90;
    let south = 90;
    let east = -180;
    let west = 180;
    for (const p of places) {
      if (p.latitude > north) north = p.latitude;
      if (p.latitude < south) south = p.latitude;
      if (p.longitude > east) east = p.longitude;
      if (p.longitude < west) west = p.longitude;
    }
    map.fitBounds({ north, south, east, west }, 48);
  }, [map, places, selectedPlace]);

  return null;
}

export function PlacesMap({
  places,
  selectedPlaceId,
  onSelectPlace,
  onImportSingle,
  mapsJsApiKey,
  onOpenSettings,
}: PlacesMapProps) {
  const [preferOsm, setPreferOsm] = useState(false);

  const selectedPlace = useMemo(
    () => places.find((p) => p.id === selectedPlaceId) ?? null,
    [places, selectedPlaceId]
  );

  const effectiveJsKey = mapsJsApiKey?.trim() || "";

  const defaultCenter = useMemo(() => {
    if (selectedPlace) {
      return { lat: selectedPlace.latitude, lng: selectedPlace.longitude };
    }
    if (places.length > 0) {
      return { lat: places[0].latitude, lng: places[0].longitude };
    }
    return { lat: 30.2672, lng: -97.7431 };
  }, [places, selectedPlace]);

  if (!effectiveJsKey || preferOsm) {
    return (
      <div className="relative h-full w-full">
        {effectiveJsKey && (
          <div className="absolute right-14 top-3 z-[500]">
            <Button
              size="sm"
              variant="secondary"
              className="h-7 text-[11px] bg-background/90 backdrop-blur-md border border-border/80 shadow-sm"
              onClick={() => setPreferOsm(false)}
            >
              Switch to Google Maps
            </Button>
          </div>
        )}
        <ShadcnPlacesMap
          places={places}
          selectedPlace={selectedPlace}
          onSelectPlace={onSelectPlace}
          onImportSingle={onImportSingle}
          onOpenSettings={onOpenSettings}
        />
      </div>
    );
  }

  return (
    <div className="relative h-full w-full overflow-hidden rounded-xl border border-border">
      <div className="pointer-events-none absolute left-3 top-3 z-10 flex items-center gap-2">
        <Badge
          variant="secondary"
          className="pointer-events-auto border border-emerald-500/30 bg-background/90 text-xs backdrop-blur-md shadow-sm"
        >
          <span className="mr-1.5 inline-block h-2 w-2 rounded-full bg-emerald-500" />
          Google Maps Live
        </Badge>
        <Button
          size="sm"
          variant="secondary"
          className="pointer-events-auto h-6 text-[11px] bg-background/90 backdrop-blur-md border border-border/80 shadow-sm"
          onClick={() => setPreferOsm(true)}
        >
          OpenStreetMap View
        </Button>
      </div>
      <APIProvider apiKey={effectiveJsKey}>
        <GoogleMap
          mapId="ORQIO_PLACES_DISCOVERY_MAP"
          defaultCenter={defaultCenter}
          defaultZoom={12}
          gestureHandling="greedy"
          disableDefaultUI={false}
          className="h-full w-full"
        >
          <GoogleMapViewportSync places={places} selectedPlace={selectedPlace} />
          {places.map((place) => {
            const isSelected = selectedPlace?.id === place.id;
            const color = getCategoryColor(place.category);
            return (
              <AdvancedMarker
                key={place.id}
                position={{ lat: place.latitude, lng: place.longitude }}
                onClick={() => onSelectPlace(place)}
                title={place.name}
              >
                <Pin
                  background={color}
                  borderColor={isSelected ? "#ffffff" : "#09090b"}
                  glyphColor="#ffffff"
                  scale={isSelected ? 1.25 : 0.95}
                />
              </AdvancedMarker>
            );
          })}

          {selectedPlace && (
            <InfoWindow
              position={{ lat: selectedPlace.latitude, lng: selectedPlace.longitude }}
              onCloseClick={() => {
                // Keep place highlighted in list; clicking marker reopens
              }}
            >
              <PlacePopupCard place={selectedPlace} onImportSingle={onImportSingle} compact />
            </InfoWindow>
          )}
        </GoogleMap>
      </APIProvider>
    </div>
  );
}
