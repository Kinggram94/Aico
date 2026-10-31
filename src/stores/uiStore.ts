import { create } from "zustand";
import { readMigratedStorage, writeMigratedStorage } from "@/lib/storage";
import type { ImageContinueSource } from "./imageContinueStore";
import type { Attachment } from "@/types";

export type SettingsTab =
  | "general"
  | "appearance"
  | "models"
  | "performance"
  | "roles"
  | "agent"
  | "remote"
  | "comfyui"
  | "audio"
  | "data"
  | "usage"
  | "about";

export type AppView =
  | "chat"
  | "agent"
  | "llm"
  | "skills"
  | "connectors"
  | "audio"
  | "projects"
  | "assets"
  | "gallery";

export interface LightboxState {
  images: Attachment[];
  index: number;
  sources?: Record<string, ImageContinueSource>;
}

interface UIState {
  view: AppView;
  searchOpen: boolean;
  sidebarCollapsed: boolean;
  mobileSidebarOpen: boolean;
  settingsOpen: boolean;
  settingsTab: SettingsTab;
  onboardingOpen: boolean;
  providerDialogOpen: boolean;
  remotePairOpen: boolean;
  editingProviderId: string | null;
  lightbox: LightboxState | null;
  pendingDraft: string | null;
  focusProjectId: string | null;
  searchMode: "title" | "fulltext";
  setView: (view: AppView) => void;
  setSearchOpen: (value: boolean) => void;
  setSidebarCollapsed: (value: boolean) => void;
  toggleSidebar: () => void;
  setMobileSidebarOpen: (value: boolean) => void;
  openSettings: (tab?: SettingsTab) => void;
  closeSettings: () => void;
  setSettingsTab: (tab: SettingsTab) => void;
  setOnboardingOpen: (value: boolean) => void;
  openProviderDialog: (providerId?: string | null) => void;
  closeProviderDialog: () => void;
  setRemotePairOpen: (value: boolean) => void;
  openLightbox: (
    images: Attachment[],
    index?: number,
    sources?: Record<string, ImageContinueSource>,
  ) => void;
  closeLightbox: () => void;
  setLightboxIndex: (index: number) => void;
  setPendingDraft: (value: string | null) => void;
  setFocusProjectId: (value: string | null) => void;
  setSearchMode: (mode: "title" | "fulltext") => void;
}

const DEFAULT_COLLAPSED_MARK = "aico.sidebar.defaultCollapsed.v1";
const storedCollapsed = readMigratedStorage(
  "aico.sidebar.collapsed",
  "koder.sidebar.collapsed",
);
// 1.0.1 首次启动统一切到折叠，落地“默认折叠”；之后 set/toggle 写入的值优先。
let collapsedCache = storedCollapsed === "1";
try {
  if (localStorage.getItem(DEFAULT_COLLAPSED_MARK) === null) {
    collapsedCache = true;
    localStorage.setItem("aico.sidebar.collapsed", "1");
    localStorage.setItem(DEFAULT_COLLAPSED_MARK, "1");
  }
} catch {
  if (storedCollapsed === null) collapsedCache = true;
}

export const useUIStore = create<UIState>((set) => ({
  view: "chat",
  searchOpen: false,
  sidebarCollapsed: collapsedCache,
  mobileSidebarOpen: false,
  settingsOpen: false,
  settingsTab: "general",
  onboardingOpen: false,
  providerDialogOpen: false,
  remotePairOpen: false,
  editingProviderId: null,
  lightbox: null,
  pendingDraft: null,
  focusProjectId: null,
  searchMode: "title",

  setView: (view) => set({ view }),
  setSearchOpen: (value) => set({ searchOpen: value }),
  setSidebarCollapsed: (value) => {
    writeMigratedStorage(
      "aico.sidebar.collapsed",
      "koder.sidebar.collapsed",
      value ? "1" : "0",
    );
    set({ sidebarCollapsed: value });
  },
  toggleSidebar: () =>
    set((state) => {
      const value = !state.sidebarCollapsed;
      writeMigratedStorage(
      "aico.sidebar.collapsed",
      "koder.sidebar.collapsed",
      value ? "1" : "0",
    );
      return { sidebarCollapsed: value };
    }),
  setMobileSidebarOpen: (value) => set({ mobileSidebarOpen: value }),
  openSettings: (tab) =>
    set((state) => ({
      settingsOpen: true,
      settingsTab: tab ?? state.settingsTab,
    })),
  closeSettings: () => set({ settingsOpen: false }),
  setSettingsTab: (tab) => set({ settingsTab: tab }),
  setOnboardingOpen: (value) => set({ onboardingOpen: value }),
  openProviderDialog: (providerId) =>
    set({ providerDialogOpen: true, editingProviderId: providerId ?? null }),
  closeProviderDialog: () =>
    set({ providerDialogOpen: false, editingProviderId: null }),
  setRemotePairOpen: (value) => set({ remotePairOpen: value }),
  openLightbox: (images, index = 0, sources) =>
    set({ lightbox: { images, index, sources } }),
  closeLightbox: () => set({ lightbox: null }),
  setLightboxIndex: (index) =>
    set((state) =>
      state.lightbox
        ? { lightbox: { ...state.lightbox, index: Math.max(0, Math.min(index, state.lightbox.images.length - 1)) } }
        : {},
    ),
  setPendingDraft: (value) => set({ pendingDraft: value }),
  setFocusProjectId: (value) => set({ focusProjectId: value }),
  setSearchMode: (mode) => set({ searchMode: mode }),
}));
