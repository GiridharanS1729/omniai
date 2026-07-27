import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { AppSettings } from "@/types";
import { DEFAULT_SETTINGS } from "@/types";

interface SettingsState extends AppSettings {
  setTheme: (theme: AppSettings["theme"]) => void;
  setDefaultProvider: (id: string | undefined) => void;
  setDefaultModel: (model: string | undefined) => void;
  setSendOnEnter: (v: boolean) => void;
  setShowTokenCounts: (v: boolean) => void;
  setOpenNewChatOnActivate: (v: boolean) => void;
  setOverlayShortcut: (v: string) => void;
  setFontSize: (v: AppSettings["fontSize"]) => void;
  completeOnboarding: () => void;
  updateSettings: (partial: Partial<AppSettings>) => void;
}

export const useSettingsStore = create<SettingsState>()(
  persist(
    (set) => ({
      ...DEFAULT_SETTINGS,
      setTheme: (theme) => set({ theme }),
      setDefaultProvider: (defaultProviderId) => set({ defaultProviderId }),
      setDefaultModel: (defaultModel) => set({ defaultModel }),
      setSendOnEnter: (sendOnEnter) => set({ sendOnEnter }),
      setShowTokenCounts: (showTokenCounts) => set({ showTokenCounts }),
      setOpenNewChatOnActivate: (openNewChatOnActivate) => set({ openNewChatOnActivate }),
      setOverlayShortcut: (overlayShortcut) => set({ overlayShortcut }),
      setFontSize: (fontSize) => set({ fontSize }),
      completeOnboarding: () => set({ completedOnboarding: true }),
      updateSettings: (partial) => set((state) => ({ ...state, ...partial })),
    }),
    { name: "omniai-settings" }
  )
);
