import { create } from "zustand";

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
  | "providers"
  | "mcp"
  | "settings";
export type ViewMode = "table" | "grid" | "compact";
export type ThemeMode = "dark" | "light";
export type StatusFilter = "all" | "dirty" | "ahead" | "behind" | "stashes" | "issues";

export type SortField = "name" | "branch" | "status";
export type InspectorTab = "overview" | "changes" | "history" | "remotes" | "notes";

function loadSavedTheme(): ThemeMode {
  try {
    const saved = window.localStorage.getItem("spidergit-theme");
    if (saved === "light" || saved === "dark") return saved;
  } catch {
    // Ignore storage errors in tests.
  }
  return "dark";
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
  theme: ThemeMode;
  selectedGroup: string;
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
  setSelectedGroup: (group: string) => void;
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
  theme: loadSavedTheme(),
  selectedGroup: "all",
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
  toggleTheme: () =>
    set((state) => {
      const next: ThemeMode = state.theme === "dark" ? "light" : "dark";
      try {
        window.localStorage.setItem("spidergit-theme", next);
      } catch {
        // Ignore storage errors.
      }
      return { theme: next };
    }),
  setSelectedGroup: (selectedGroup) => set({ selectedGroup }),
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
      theme: "dark",
      selectedGroup: "all",
      statusFilter: "all",
      hiddenIds: [],
    }),
}));
