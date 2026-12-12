import { create } from "zustand";
import {
  DEFAULT_THEME_ID,
  LIGHT_THEME_ID,
  THEMES,
  THEME_STORAGE_KEY,
  counterpartTheme,
  getTheme,
} from "./themes.ts";

export type { ThemeMode } from "./themes.ts";

export type NavSection =
  | "all"
  | "activity"
  | "search"
  | "attention"
  | "starred"
  | "remote"
  | "local"
  | "hidden"
  | "folders"
  | "workspaces"
  | "providers"
  | "mcp"
  | "settings";
export type ViewMode = "table" | "grid" | "compact";
export type StatusFilter = "all" | "dirty" | "ahead" | "behind" | "stashes" | "issues";

export type SortField = "name" | "branch" | "status";
export type InspectorTab = "overview" | "branches" | "changes" | "history" | "remotes" | "notes";

function loadSavedThemeId(): string {
  try {
    const saved = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (saved && THEMES.some((theme) => theme.id === saved)) return saved;
  } catch {
    // Ignore storage errors in tests.
  }
  try {
    // Older builds stored only the mode. Keep whichever side of the switch he was on.
    const legacy = window.localStorage.getItem("spidergit-theme");
    if (legacy === "light") return LIGHT_THEME_ID;
  } catch {
    // Ignore storage errors.
  }
  return DEFAULT_THEME_ID;
}

function loadSavedView(): ViewMode {
  try {
    const saved = window.localStorage.getItem("spidergit-view");
    if (saved === "table" || saved === "grid" || saved === "compact") return saved;
  } catch {
    // Ignore storage errors in tests.
  }
  return "grid";
}

function loadHiddenIds(): string[] {
  try {
    const raw = window.localStorage.getItem("spidergit-hidden");
    if (raw) {
      const parsed: unknown = JSON.parse(raw);
      if (Array.isArray(parsed) && parsed.every((x) => typeof x === "string")) {
        return parsed;
      }
    }
  } catch {
    // Ignore storage errors.
  }
  return [];
}

interface DashboardUiState {
  activeNav: NavSection;
  viewMode: ViewMode;
  themeId: string;
  selectedGroup: string;
  selectedProjectId: string;
  selectedTagId: string;
  statusFilter: StatusFilter;
  onlyChangedOrSync: boolean;
  searchQuery: string;
  sortField: SortField;
  sortAsc: boolean;
  selectedItemId: string | null;
  inspectorTab: InspectorTab;
  collapsedGroups: string[];
  hiddenIds: string[];
  setActiveNav: (nav: NavSection) => void;
  setViewMode: (mode: ViewMode) => void;
  toggleTheme: () => void;
  setThemeId: (id: string) => void;
  setSelectedGroup: (group: string) => void;
  setSelectedProjectId: (projectId: string) => void;
  setSelectedTagId: (tagId: string) => void;
  setStatusFilter: (filter: StatusFilter) => void;
  setOnlyChangedOrSync: (val: boolean) => void;
  setSearchQuery: (q: string) => void;
  setSort: (field: SortField) => void;
  selectItem: (id: string | null) => void;
  setInspectorTab: (tab: InspectorTab) => void;
  toggleGroup: (group: string) => void;
  toggleHidden: (id: string) => void;
  reset: () => void;
}

const INITIAL_STATE = {
  activeNav: "all" as NavSection,
  viewMode: loadSavedView(),
  themeId: loadSavedThemeId(),
  selectedGroup: "all",
  selectedProjectId: "all",
  selectedTagId: "all",
  statusFilter: "all" as StatusFilter,
  onlyChangedOrSync: false,
  searchQuery: "",
  sortField: "name" as SortField,
  sortAsc: true,
  selectedItemId: null as string | null,
  inspectorTab: "overview" as InspectorTab,
  collapsedGroups: [] as string[],
  hiddenIds: loadHiddenIds(),
};

export const useDashboardStore = create<DashboardUiState>((set) => ({
  ...INITIAL_STATE,
  setActiveNav: (activeNav) => set({ activeNav }),
  setViewMode: (viewMode) => {
    try {
      window.localStorage.setItem("spidergit-view", viewMode);
    } catch {
      // Ignore storage errors.
    }
    set({ viewMode });
  },
  setThemeId: (id) => {
    const theme = getTheme(id);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, theme.id);
    } catch {
      // Ignore storage errors.
    }
    set({ themeId: theme.id });
  },
  // The header switch keeps its old meaning: flip to the other mode, landing on that mode's
  // first theme. The full list of twenty lives in Settings > Appearance.
  toggleTheme: () =>
    set((state) => {
      const next = counterpartTheme(state.themeId).id;
      try {
        window.localStorage.setItem(THEME_STORAGE_KEY, next);
      } catch {
        // Ignore storage errors.
      }
      return { themeId: next };
    }),
  setSelectedGroup: (selectedGroup) => set({ selectedGroup }),
  setSelectedProjectId: (selectedProjectId) => set({ selectedProjectId }),
  setSelectedTagId: (selectedTagId) => set({ selectedTagId }),
  setStatusFilter: (statusFilter) => set({ statusFilter }),
  setOnlyChangedOrSync: (onlyChangedOrSync) => set({ onlyChangedOrSync }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  setSort: (field) =>
    set((state) => ({
      sortField: field,
      sortAsc: state.sortField === field ? !state.sortAsc : true,
    })),
  selectItem: (selectedItemId) => set({ selectedItemId }),
  setInspectorTab: (inspectorTab) => set({ inspectorTab }),
  toggleGroup: (group) =>
    set((state) => ({
      collapsedGroups: state.collapsedGroups.includes(group)
        ? state.collapsedGroups.filter((g) => g !== group)
        : [...state.collapsedGroups, group],
    })),
  toggleHidden: (id) =>
    set((state) => {
      const next = state.hiddenIds.includes(id)
        ? state.hiddenIds.filter((x) => x !== id)
        : [...state.hiddenIds, id];
      try {
        window.localStorage.setItem("spidergit-hidden", JSON.stringify(next));
      } catch {
        // Ignore storage errors.
      }
      return { hiddenIds: next };
    }),
  reset: () =>
    set({
      ...INITIAL_STATE,
      viewMode: "grid",
      themeId: DEFAULT_THEME_ID,
      selectedGroup: "all",
      selectedProjectId: "all",
      selectedTagId: "all",
      statusFilter: "all",
      hiddenIds: [],
    }),
}));
