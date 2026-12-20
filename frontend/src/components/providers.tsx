"use client";

import React, { createContext, useCallback, useContext, useEffect, useState } from "react";
import { ThemeProvider } from "next-themes";
import { TooltipProvider } from "@/components/ui/tooltip";
import { api, clearStoredTokens, getStoredTokens } from "@/lib/api";
import type { Profile, UserSummary } from "@/lib/types";

interface AppContextValue {
  user: UserSummary | null;
  profiles: Profile[];
  activeProfile: Profile | null;
  loading: boolean;
  simulationMode: boolean;
  refreshSession: () => Promise<void>;
  refreshProfiles: () => Promise<void>;
  selectProfile: (profileId: string) => Promise<void>;
  logout: () => Promise<void>;
}

const AppContext = createContext<AppContextValue>({
  user: null,
  profiles: [],
  activeProfile: null,
  loading: true,
  simulationMode: false,
  refreshSession: async () => {},
  refreshProfiles: async () => {},
  selectProfile: async () => {},
  logout: async () => {},
});

const ACTIVE_PROFILE_KEY = "orqio_active_profile_id";

export function AppProviders({ children }: { children: React.ReactNode }) {
  const [user, setUser] = useState<UserSummary | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [activeProfile, setActiveProfile] = useState<Profile | null>(null);
  const [loading, setLoading] = useState(true);
  const [simulationMode, setSimulationMode] = useState(false);

  const refreshProfiles = useCallback(async () => {
    try {
      const list = await api.listProfiles();
      setProfiles(list);
      const savedId =
        typeof window !== "undefined" ? localStorage.getItem(ACTIVE_PROFILE_KEY) : null;
      const found = list.find((p) => p.id === savedId) ?? list[0] ?? null;
      setActiveProfile(found);
      if (found && typeof window !== "undefined") {
        localStorage.setItem(ACTIVE_PROFILE_KEY, found.id);
      }
    } catch {
      setProfiles([]);
      setActiveProfile(null);
    }
  }, []);

  const refreshSession = useCallback(async () => {
    try {
      const status = await api.setupStatus().catch(() => null);
      if (status) setSimulationMode(status.simulation_mode);

      const { access } = getStoredTokens();
      if (!access) {
        setUser(null);
        setProfiles([]);
        setActiveProfile(null);
        return;
      }
      const me = await api.me();
      setUser(me);
      await refreshProfiles();
    } catch {
      clearStoredTokens();
      setUser(null);
      setProfiles([]);
      setActiveProfile(null);
    } finally {
      setLoading(false);
    }
  }, [refreshProfiles]);

  useEffect(() => {
    const id = window.setTimeout(() => {
      void refreshSession();
    }, 0);
    return () => window.clearTimeout(id);
  }, [refreshSession]);

  const selectProfile = useCallback(
    async (profileId: string) => {
      const target = profiles.find((p) => p.id === profileId);
      if (target) {
        setActiveProfile(target);
        if (typeof window !== "undefined") {
          localStorage.setItem(ACTIVE_PROFILE_KEY, target.id);
        }
      }
      try {
        const res = await api.switchProfile(profileId);
        setActiveProfile(res.active_profile);
        if (typeof window !== "undefined") {
          localStorage.setItem(ACTIVE_PROFILE_KEY, res.active_profile.id);
        }
      } catch {
        // fallback already set if present
      }
    },
    [profiles]
  );

  const logout = useCallback(async () => {
    await api.logout();
    setUser(null);
    setProfiles([]);
    setActiveProfile(null);
  }, []);

  return (
    <ThemeProvider attribute="class" defaultTheme="system" enableSystem disableTransitionOnChange>
      <TooltipProvider>
        <AppContext.Provider
          value={{
            user,
            profiles,
            activeProfile,
            loading,
            simulationMode,
            refreshSession,
            refreshProfiles,
            selectProfile,
            logout,
          }}
        >
          {children}
        </AppContext.Provider>
      </TooltipProvider>
    </ThemeProvider>
  );
}

export function useApp() {
  return useContext(AppContext);
}
