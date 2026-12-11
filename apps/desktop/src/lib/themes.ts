// The theme registry. Every colour, radius, font, density and structural flag the app paints with
// lives here; components only ever read tokens (through CSS variables) or flags, so a theme is
// data and never a fork of the layout code.
//
// The twenty entries are generated from the rendered SpiderGit design mocks: each value was read
// from the mock's computed styles, so hexes, radii, row heights and shadows are the real ones.
// Designs that express a surface as {hex, alpha} arrive here as rgba(); designs that set state by
// text instead of colour carry the muted text colour, so nothing invents a hue the design does not
// use. A null shadow or background image is "none", never missing data.

export type ThemeMode = "dark" | "light";
export type ThemeViewMode = "grid" | "table" | "compact";
export type CardStyle = "flat" | "outlined" | "raised";
export type ActiveIndicator =
  | "border-top-accent"
  | "left-bar"
  | "ring"
  | "shadow"
  | "background-tint"
  | "text-colour"
  | "none";

export interface ThemeTokens {
  canvas: string;
  /** Base tint painted over an OS backdrop; equals canvas for opaque designs. */
  tint: string;
  chrome: string;
  card: string;
  table: string;
  input: string;
  group: string;
  hover: string;
  navActive: string;
  selected: string;
  border: string;
  borderStrong: string;
  text: string;
  textStrong: string;
  textMuted: string;
  textFaint: string;
  accent: string;
  accentHover: string;
  accentInk: string;
  badgeBg: string;
  danger: string;
  warn: string;
  ok: string;
  info: string;
  tag1: string;
  tag2: string;
  tag3: string;
  tag4: string;
}

export interface ThemeShape {
  /** Corner radius in pixels. */
  radius: number;
  /** Row height in pixels for table and list rows. */
  rowHeight: number;
  /** Card padding in pixels. */
  cardPadding: number;
  density: "compact" | "comfortable" | "roomy";
  cardBorderWidth: number;
  cardShadow: string;
  fontSans: string;
  fontMono: string;
  uppercaseLabels: boolean;
}

export interface ThemeFlags {
  /** View the dashboard opens in when this theme is selected. */
  defaultView: ThemeViewMode;
  cardStyle: CardStyle;
  /** Show the health minimap strip above the grid. */
  showMinimap: boolean;
  /** Grid columns the design uses. 1 means a single-column list. */
  columns: number;
  /** How the design marks the selected repo. */
  activeIndicator: ActiveIndicator;
  /** Measured card height in pixels for card designs; 0 for row and table designs. */
  cardMinHeight: number;
  /** "acrylic" asks the desktop runtime for a blurred OS backdrop behind a transparent window. */
  backdrop: "acrylic" | "none";
}

export interface ThemeDefinition {
  id: string;
  name: string;
  mode: ThemeMode;
  description: string;
  tokens: ThemeTokens;
  shape: ThemeShape;
  flags: ThemeFlags;
}

export const THEMES: ThemeDefinition[] = [
  {
    id: "01-paper",
    name: "Paper",
    mode: "light",
    description:
      "Light editorial: serif headlines and descriptions, hairline rules, oxblood accent, text-only navigation.",
    tokens: {
      canvas: "#F7F5EF",
      tint: "#F7F5EF",
      chrome: "#F3F0E8",
      card: "#F7F5EF",
      table: "#FBF9F3",
      input: "#FBF9F3",
      group: "#F3F0E8",
      hover: "#EAE8E2",
      navActive: "#FBF9F3",
      selected: "#E3D1C9",
      border: "#D9D2C2",
      borderStrong: "#A09A8E",
      text: "#1A1713",
      textStrong: "#1A1713",
      textMuted: "#6E685C",
      textFaint: "#8A8478",
      accent: "#8A2B1B",
      accentHover: "#712316",
      accentInk: "#FFFFFF",
      badgeBg: "#FBF9F3",
      danger: "#8A2B1B",
      warn: "#A8791F",
      ok: "#3E7A4E",
      info: "#8A2B1B",
      tag1: "#8A2B1B",
      tag2: "#3E7A4E",
      tag3: "#A8791F",
      tag4: "#6E685C",
    },
    shape: {
      radius: 0,
      rowHeight: 27,
      cardPadding: 12,
      density: "roomy",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 3,
      activeIndicator: "border-top-accent",
      cardMinHeight: 238,
      backdrop: "none",
    },
  },
  {
    id: "02-native",
    name: "Native",
    mode: "light",
    description:
      "macOS native: traffic lights, centred title, segmented control, grey sidebar, system blue accent.",
    tokens: {
      canvas: "#F5F5F7",
      tint: "#F5F5F7",
      chrome: "#F7F7F9",
      card: "#FFFFFF",
      table: "#FFFFFF",
      input: "#FFFFFF",
      group: "#F7F7F9",
      hover: "#E8E8EA",
      navActive: "#FFFFFF",
      selected: "#CBE1F8",
      border: "rgba(0, 0, 0, 0.08)",
      borderStrong: "#8A8A8E",
      text: "#1D1D1F",
      textStrong: "#1D1D1F",
      textMuted: "#3A3A3C",
      textFaint: "#8A8A8E",
      accent: "#0A84FF",
      accentHover: "#086CD1",
      accentInk: "#FFFFFF",
      badgeBg: "#FFFFFF",
      danger: "#C0121F",
      warn: "#FEBC2E",
      ok: "#28C840",
      info: "#0A84FF",
      tag1: "#0A84FF",
      tag2: "#28C840",
      tag3: "#FEBC2E",
      tag4: "#3A3A3C",
    },
    shape: {
      radius: 10,
      rowHeight: 25,
      cardPadding: 12,
      density: "roomy",
      cardBorderWidth: 0,
      cardShadow: "rgba(0, 0, 0, 0.04) 0px 1px 2px 0px",
      fontSans: "Inter, -apple-system, sans-serif",
      fontMono: "Inter, -apple-system, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "ring",
      cardMinHeight: 250,
      backdrop: "none",
    },
  },
  {
    id: "03-dense",
    name: "Dense",
    mode: "dark",
    description:
      "Dense pro tool: repos as 47px rows instead of cards, 11px type, compact chrome, dark slate.",
    tokens: {
      canvas: "#17181B",
      tint: "#17181B",
      chrome: "#1B1C20",
      card: "#17181B",
      table: "#141518",
      input: "#141518",
      group: "#1B1C20",
      hover: "#1E2024",
      navActive: "#1E2024",
      selected: "#1E2024",
      border: "#2B2D32",
      borderStrong: "#212327",
      text: "#C7CBD2",
      textStrong: "#C7CBD2",
      textMuted: "#9AA1AB",
      textFaint: "#6B7280",
      accent: "#4C9EF5",
      accentHover: "#6CAFF7",
      accentInk: "#0B0B0C",
      badgeBg: "#141518",
      danger: "#FF9A93",
      warn: "#D29922",
      ok: "#3FB950",
      info: "#4C9EF5",
      tag1: "#4C9EF5",
      tag2: "#3FB950",
      tag3: "#D29922",
      tag4: "#9AA1AB",
    },
    shape: {
      radius: 0,
      rowHeight: 47,
      cardPadding: 0,
      density: "comfortable",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "compact",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 1,
      activeIndicator: "left-bar",
      cardMinHeight: 0,
      backdrop: "none",
    },
  },
  {
    id: "04-table",
    name: "Table",
    mode: "light",
    description:
      "Cardless table-first: column headers, sortable-looking rows, light blue accent, repos you scan rather than cards you read.",
    tokens: {
      canvas: "#FFFFFF",
      tint: "#FFFFFF",
      chrome: "#FFFFFF",
      card: "#FCFDFE",
      table: "#F7F8FA",
      input: "#FBFCFD",
      group: "#FFFFFF",
      hover: "#F0F6FF",
      navActive: "#F0F6FF",
      selected: "#F0F6FF",
      border: "#E4E7EB",
      borderStrong: "#EEF1F4",
      text: "#1F2933",
      textStrong: "#1F2933",
      textMuted: "#9AA5B1",
      textFaint: "#9AA5B1",
      accent: "#2563EB",
      accentHover: "#1E51C1",
      accentInk: "#FFFFFF",
      badgeBg: "#FBFCFD",
      danger: "#B42318",
      warn: "#D97706",
      ok: "#12A150",
      info: "#2563EB",
      tag1: "#2563EB",
      tag2: "#12A150",
      tag3: "#D97706",
      tag4: "#9AA5B1",
    },
    shape: {
      radius: 0,
      rowHeight: 49,
      cardPadding: 0,
      density: "comfortable",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "table",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 1,
      activeIndicator: "left-bar",
      cardMinHeight: 0,
      backdrop: "none",
    },
  },
  {
    id: "05-bold",
    name: "Bold",
    mode: "dark",
    description:
      "Typography-led: 40px stat numbers, 23px repo names, two-column layout, uppercase mono labels, orange-red accent.",
    tokens: {
      canvas: "#0B0B0C",
      tint: "#0B0B0C",
      chrome: "#0B0B0C",
      card: "#0B0B0C",
      table: "#0B0B0C",
      input: "#0B0B0C",
      group: "#0B0B0C",
      hover: "#1A1A1B",
      navActive: "#0B0B0C",
      selected: "#371612",
      border: "#1E1E20",
      borderStrong: "#6E6E75",
      text: "#FFFFFF",
      textStrong: "#FFFFFF",
      textMuted: "#B6B6BC",
      textFaint: "#6E6E75",
      accent: "#FF4A2B",
      accentHover: "#FF6B51",
      accentInk: "#FFFFFF",
      badgeBg: "#0B0B0C",
      danger: "#FF8A72",
      warn: "#FFB020",
      ok: "#3ED598",
      info: "#FF4A2B",
      tag1: "#FF4A2B",
      tag2: "#3ED598",
      tag3: "#FFB020",
      tag4: "#B6B6BC",
    },
    shape: {
      radius: 0,
      rowHeight: 30,
      cardPadding: 18,
      density: "roomy",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 2,
      activeIndicator: "border-top-accent",
      cardMinHeight: 248,
      backdrop: "none",
    },
  },
  {
    id: "06-soft",
    name: "Soft",
    mode: "light",
    description:
      "Neumorphic: light grey-blue surface, extruded and inset shadows, pill chips, large radii, no borders anywhere.",
    tokens: {
      canvas: "#E8EBF1",
      tint: "#E8EBF1",
      chrome: "#E8EBF1",
      card: "#E8EBF1",
      table: "#E8EBF1",
      input: "#E8EBF1",
      group: "#E8EBF1",
      hover: "#DEE1E8",
      navActive: "#E8EBF1",
      selected: "#CFD7F3",
      border: "#39435A",
      borderStrong: "#8A96AE",
      text: "#39435A",
      textStrong: "#39435A",
      textMuted: "#7D89A3",
      textFaint: "#9AA5BC",
      accent: "#5B7CFA",
      accentHover: "#4B66CD",
      accentInk: "#FFFFFF",
      badgeBg: "#E8EBF1",
      danger: "#C4574B",
      warn: "#F2B24A",
      ok: "#35C99A",
      info: "#5B7CFA",
      tag1: "#5B7CFA",
      tag2: "#35C99A",
      tag3: "#F2B24A",
      tag4: "#7D89A3",
    },
    shape: {
      radius: 20,
      rowHeight: 27,
      cardPadding: 15,
      density: "roomy",
      cardBorderWidth: 0,
      cardShadow: "rgb(199, 205, 218) 8px 8px 18px 0px, rgb(255, 255, 255) -8px -8px 18px 0px",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "ring",
      cardMinHeight: 255,
      backdrop: "none",
    },
  },
  {
    id: "07-terminal",
    name: "Terminal",
    mode: "dark",
    description:
      "High-contrast console: amber on black, mono everywhere, bracketed states, prompt search, live git log pane.",
    tokens: {
      canvas: "#050505",
      tint: "#050505",
      chrome: "#080706",
      card: "#050505",
      table: "#0A0908",
      input: "#0A0908",
      group: "#080706",
      hover: "#0F0C06",
      navActive: "#0F0C06",
      selected: "#0F0C06",
      border: "#2A2216",
      borderStrong: "#14100A",
      text: "#D6D6D6",
      textStrong: "#D6D6D6",
      textMuted: "#9A9A9A",
      textFaint: "#5E5E5E",
      accent: "#FFB000",
      accentHover: "#FFBE2E",
      accentInk: "#0B0B0C",
      badgeBg: "#0A0908",
      danger: "#FF7B5A",
      warn: "#9A9A9A",
      ok: "#5BE38A",
      info: "#FFB000",
      tag1: "#FFB000",
      tag2: "#5BE38A",
      tag3: "#9A9A9A",
      tag4: "#9A9A9A",
    },
    shape: {
      radius: 0,
      rowHeight: 44,
      cardPadding: 0,
      density: "comfortable",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: '"JetBrains Mono", monospace',
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: false,
    },
    flags: {
      defaultView: "compact",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 1,
      activeIndicator: "left-bar",
      cardMinHeight: 0,
      backdrop: "none",
    },
  },
  {
    id: "08-minimal",
    name: "Minimal",
    mode: "light",
    description:
      "Linear/Vercel restraint: white, hairline borders, one dark primary button, everything else muted.",
    tokens: {
      canvas: "#FFFFFF",
      tint: "#FFFFFF",
      chrome: "#FFFFFF",
      card: "#FFFFFF",
      table: "#FFFFFF",
      input: "#FFFFFF",
      group: "#FFFFFF",
      hover: "#F0F0F0",
      navActive: "#FFFFFF",
      selected: "#D3D3D3",
      border: "#EAEAEA",
      borderStrong: "#F2F2F2",
      text: "#0A0A0A",
      textStrong: "#0A0A0A",
      textMuted: "#737373",
      textFaint: "#A3A3A3",
      accent: "#0A0A0A",
      accentHover: "#080808",
      accentInk: "#FFFFFF",
      badgeBg: "#FFFFFF",
      danger: "#B42318",
      warn: "#D97706",
      ok: "#16A34A",
      info: "#0A0A0A",
      tag1: "#0A0A0A",
      tag2: "#16A34A",
      tag3: "#D97706",
      tag4: "#737373",
    },
    shape: {
      radius: 8,
      rowHeight: 27,
      cardPadding: 13,
      density: "roomy",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: false,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 3,
      activeIndicator: "border-top-accent",
      cardMinHeight: 247,
      backdrop: "none",
    },
  },
  {
    id: "09-vivid",
    name: "Vivid",
    mode: "dark",
    description:
      "Colourful product style: aurora gradient background, per-card accent colours, pill tags, playful.",
    tokens: {
      canvas: "#120826",
      tint: "#120826",
      chrome: "#120826",
      card: "#120826",
      table: "rgba(0, 0, 0, 0.25)",
      input: "rgba(0, 0, 0, 0.25)",
      group: "#120826",
      hover: "#201633",
      navActive: "rgba(0, 0, 0, 0.25)",
      selected: "#25174D",
      border: "#F4F1FF",
      borderStrong: "rgba(244, 241, 255, 0.5)",
      text: "#F4F1FF",
      textStrong: "#F4F1FF",
      textMuted: "rgba(244, 241, 255, 0.8)",
      textFaint: "rgba(244, 241, 255, 0.5)",
      accent: "#7C5CFF",
      accentHover: "#9479FF",
      accentInk: "#FFFFFF",
      badgeBg: "rgba(0, 0, 0, 0.25)",
      danger: "#FFB3C0",
      warn: "#FBBF24",
      ok: "#34D399",
      info: "#FF6B9D",
      tag1: "#7C5CFF",
      tag2: "#34D399",
      tag3: "#FBBF24",
      tag4: "#FF6B9D",
    },
    shape: {
      radius: 18,
      rowHeight: 26,
      cardPadding: 14,
      density: "roomy",
      cardBorderWidth: 0,
      cardShadow: "rgba(0, 0, 0, 0.9) 0px 18px 40px -22px",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "ring",
      cardMinHeight: 268,
      backdrop: "none",
    },
  },
  {
    id: "10-retro",
    name: "Retro",
    mode: "dark",
    description:
      "Windows 95: bevelled chrome, teal desktop, pixel title, output console, hard 1px relief borders.",
    tokens: {
      canvas: "#008080",
      tint: "#008080",
      chrome: "#C0C0C0",
      card: "#008080",
      table: "#FFFFFF",
      input: "#FFFFFF",
      group: "#C0C0C0",
      hover: "#000080",
      navActive: "#000080",
      selected: "#000080",
      border: "#DFDFDF",
      borderStrong: "#C0C0C0",
      text: "#000000",
      textStrong: "#000000",
      textMuted: "#FFFFFF",
      textFaint: "#808080",
      accent: "#000080",
      accentHover: "#2E2E97",
      accentInk: "#FFFFFF",
      badgeBg: "#FFFFFF",
      danger: "#800000",
      warn: "#808000",
      ok: "#008000",
      info: "#000080",
      tag1: "#000080",
      tag2: "#008000",
      tag3: "#808000",
      tag4: "#FFFFFF",
    },
    shape: {
      radius: 0,
      rowHeight: 32,
      cardPadding: 0,
      density: "compact",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "compact",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 1,
      activeIndicator: "border-top-accent",
      cardMinHeight: 0,
      backdrop: "none",
    },
  },
  {
    id: "11-glass",
    name: "Glass",
    mode: "light",
    description:
      "Frosted translucent panels floating over a soft gradient; depth comes from blur and light, not borders.",
    tokens: {
      canvas: "#E9EDF8",
      tint: "#E9EDF8",
      chrome: "rgba(255, 255, 255, 0.52)",
      card: "rgba(255, 255, 255, 0.52)",
      table: "rgba(255, 255, 255, 0.52)",
      input: "rgba(255, 255, 255, 0.52)",
      group: "rgba(255, 255, 255, 0.52)",
      hover: "#DEE3EF",
      navActive: "rgba(255, 255, 255, 0.52)",
      selected: "#CFD9F8",
      border: "#39435A",
      borderStrong: "#8A96AE",
      text: "#39435A",
      textStrong: "#39435A",
      textMuted: "#7D89A3",
      textFaint: "#9AA5BC",
      accent: "#5B7CFA",
      accentHover: "#4B66CD",
      accentInk: "#FFFFFF",
      badgeBg: "rgba(255, 255, 255, 0.52)",
      danger: "#9B2C2C",
      warn: "#F2B24A",
      ok: "#35C99A",
      info: "#5B7CFA",
      tag1: "#5B7CFA",
      tag2: "#35C99A",
      tag3: "#F2B24A",
      tag4: "#7D89A3",
    },
    shape: {
      radius: 18,
      rowHeight: 27,
      cardPadding: 15,
      density: "roomy",
      cardBorderWidth: 0,
      cardShadow:
        "rgba(255, 255, 255, 0.9) 0px 1px 0px 0px inset, rgba(24, 45, 100, 0.28) 0px 14px 34px -12px",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "ring",
      cardMinHeight: 255,
      backdrop: "none",
    },
  },
  {
    id: "12-brutalist",
    name: "Brutalist",
    mode: "light",
    description:
      "Raw black frames, hard offset shadows, zero radius, uppercase repo names, hazard-stripe status bar.",
    tokens: {
      canvas: "#FFFDF2",
      tint: "#FFFDF2",
      chrome: "#FFFFFF",
      card: "#FFFFFF",
      table: "#FFFFFF",
      input: "#FFFFFF",
      group: "#FFFFFF",
      hover: "#F0EEE3",
      navActive: "#FFFFFF",
      selected: "#FFF9C6",
      border: "#000000",
      borderStrong: "#6E6E75",
      text: "#000000",
      textStrong: "#000000",
      textMuted: "#B6B6BC",
      textFaint: "#111111",
      accent: "#FFE800",
      accentHover: "#D1BE00",
      accentInk: "#0B0B0C",
      badgeBg: "#FFFFFF",
      danger: "#000000",
      warn: "#FFB020",
      ok: "#3ED598",
      info: "#FF4A2B",
      tag1: "#FFE800",
      tag2: "#3ED598",
      tag3: "#FFB020",
      tag4: "#FF4A2B",
    },
    shape: {
      radius: 0,
      rowHeight: 30,
      cardPadding: 18,
      density: "roomy",
      cardBorderWidth: 3,
      cardShadow: "rgb(0, 0, 0) 7px 7px 0px 0px",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 2,
      activeIndicator: "shadow",
      cardMinHeight: 274,
      backdrop: "none",
    },
  },
  {
    id: "13-enterprise",
    name: "Enterprise",
    mode: "light",
    description:
      "SAP/Oracle grey: 34px rows, 9.5px labels, bevelled square buttons, blue selection bar, maximum rows per screen.",
    tokens: {
      canvas: "#EFEFEF",
      tint: "#EFEFEF",
      chrome: "#F4F4F4",
      card: "#FFFFFF",
      table: "#FFFFFF",
      input: "#FFFFFF",
      group: "#F4F4F4",
      hover: "#E8F1FB",
      navActive: "#E8F1FB",
      selected: "#E8F1FB",
      border: "#A8A8A8",
      borderStrong: "#E0E0E0",
      text: "#1B1B1B",
      textStrong: "#1B1B1B",
      textMuted: "#9AA1AB",
      textFaint: "#6B7280",
      accent: "#0A5BA8",
      accentHover: "#084B8A",
      accentInk: "#FFFFFF",
      badgeBg: "#FFFFFF",
      danger: "#8C1D18",
      warn: "#D29922",
      ok: "#3FB950",
      info: "#0A5BA8",
      tag1: "#0A5BA8",
      tag2: "#3FB950",
      tag3: "#D29922",
      tag4: "#9AA1AB",
    },
    shape: {
      radius: 0,
      rowHeight: 56,
      cardPadding: 0,
      density: "roomy",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "compact",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 1,
      activeIndicator: "left-bar",
      cardMinHeight: 0,
      backdrop: "none",
    },
  },
  {
    id: "14-material",
    name: "Material",
    mode: "light",
    description:
      "Material 3: tonal lavender surfaces, pill buttons, filled purple primary, 18px radii, soft elevation.",
    tokens: {
      canvas: "#FEF7FF",
      tint: "#FEF7FF",
      chrome: "#FFFBFE",
      card: "#FFFBFE",
      table: "#FFFBFE",
      input: "#F3EDF7",
      group: "#FFFBFE",
      hover: "#F0EAF2",
      navActive: "#F3EDF7",
      selected: "#E3D9EF",
      border: "#EAEAEA",
      borderStrong: "#F2F2F2",
      text: "#1D1B20",
      textStrong: "#1D1B20",
      textMuted: "#737373",
      textFaint: "#A3A3A3",
      accent: "#6750A4",
      accentHover: "#544286",
      accentInk: "#FFFFFF",
      badgeBg: "#F3EDF7",
      danger: "#8C1D18",
      warn: "#D97706",
      ok: "#16A34A",
      info: "#6750A4",
      tag1: "#6750A4",
      tag2: "#16A34A",
      tag3: "#D97706",
      tag4: "#737373",
    },
    shape: {
      radius: 18,
      rowHeight: 27,
      cardPadding: 13,
      density: "roomy",
      cardBorderWidth: 1,
      cardShadow: "rgba(0, 0, 0, 0.1) 0px 1px 2px 0px",
      fontSans: "Inter, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: false,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "border-top-accent",
      cardMinHeight: 266,
      backdrop: "none",
    },
  },
  {
    id: "15-bloomberg",
    name: "Bloomberg",
    mode: "dark",
    description:
      "Terminal data grid: black with amber and cyan values, mono everywhere, bordered cells, ticker status strip.",
    tokens: {
      canvas: "#000000",
      tint: "#000000",
      chrome: "#000000",
      card: "#000000",
      table: "#0F0F0F",
      input: "#0A0A0A",
      group: "#000000",
      hover: "#1F1B00",
      navActive: "#1F1B00",
      selected: "#1F1B00",
      border: "#262626",
      borderStrong: "#1A1A1A",
      text: "#FFB000",
      textStrong: "#FFB000",
      textMuted: "#7C7C7C",
      textFaint: "#6E6E6E",
      accent: "#FFB000",
      accentHover: "#FFBE2E",
      accentInk: "#0B0B0C",
      badgeBg: "#0A0A0A",
      danger: "#FF5A5A",
      warn: "#D97706",
      ok: "#12A150",
      info: "#FFB000",
      tag1: "#FFB000",
      tag2: "#12A150",
      tag3: "#D97706",
      tag4: "#7C7C7C",
    },
    shape: {
      radius: 0,
      rowHeight: 49,
      cardPadding: 0,
      density: "comfortable",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: '"JetBrains Mono", monospace',
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "table",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 1,
      activeIndicator: "left-bar",
      cardMinHeight: 0,
      backdrop: "none",
    },
  },
  {
    id: "16-editorial",
    name: "Editorial",
    mode: "light",
    description:
      "Warm cream paper, serif headlines, thin rules, two-column rhythm, abstract photo tiles on the repo cards.",
    tokens: {
      canvas: "#FAF8F4",
      tint: "#FAF8F4",
      chrome: "#FFFFFF",
      card: "#FFFFFF",
      table: "#FFFFFF",
      input: "#FBF9F3",
      group: "#FFFFFF",
      hover: "#EDEAE6",
      navActive: "#FBF9F3",
      selected: "#E6D3CD",
      border: "#D9D2C2",
      borderStrong: "#EDE7DB",
      text: "#1A1713",
      textStrong: "#1A1713",
      textMuted: "#6E685C",
      textFaint: "#8A8272",
      accent: "#8A2B1B",
      accentHover: "#712316",
      accentInk: "#FFFFFF",
      badgeBg: "#FBF9F3",
      danger: "#7E2C22",
      warn: "#A8791F",
      ok: "#3E7A4E",
      info: "#8A2B1B",
      tag1: "#8A2B1B",
      tag2: "#3E7A4E",
      tag3: "#A8791F",
      tag4: "#6E685C",
    },
    shape: {
      radius: 2,
      rowHeight: 27,
      cardPadding: 150,
      density: "roomy",
      cardBorderWidth: 1,
      cardShadow: "rgba(0, 0, 0, 0.04) 0px 1px 0px 0px",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "border-top-accent",
      cardMinHeight: 434,
      backdrop: "none",
    },
  },
  {
    id: "17-swiss",
    name: "Swiss",
    mode: "light",
    description:
      "Strict 12-column grid, one type scale, sparing red accent, hairline rules, everything flush left.",
    tokens: {
      canvas: "#FFFFFF",
      tint: "#FFFFFF",
      chrome: "#FFFFFF",
      card: "#FFFFFF",
      table: "#FFFFFF",
      input: "#FFFFFF",
      group: "#FFFFFF",
      hover: "#F7F7F7",
      navActive: "#F7F7F7",
      selected: "#F7F7F7",
      border: "#000000",
      borderStrong: "#000000",
      text: "#000000",
      textStrong: "#000000",
      textMuted: "#000000",
      textFaint: "#000000",
      accent: "#E4002B",
      accentHover: "#BB0023",
      accentInk: "#FFFFFF",
      badgeBg: "#FFFFFF",
      danger: "#000000",
      warn: "#000000",
      ok: "#000000",
      info: "#E4002B",
      tag1: "#E4002B",
      tag2: "#E4002B",
      tag3: "#000000",
      tag4: "#000000",
    },
    shape: {
      radius: 0,
      rowHeight: 27,
      cardPadding: 14,
      density: "roomy",
      cardBorderWidth: 1,
      cardShadow: "none",
      fontSans: "Inter, Helvetica, Arial, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: false,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 3,
      activeIndicator: "left-bar",
      cardMinHeight: 256,
      backdrop: "none",
    },
  },
  {
    id: "18-hud",
    name: "HUD",
    mode: "dark",
    description:
      "Sci-fi heads-up display: cyan wireframe, corner brackets, scanning grid, glowing stat gauges.",
    tokens: {
      canvas: "#04080E",
      tint: "#04080E",
      chrome: "rgba(0, 229, 255, 0.035)",
      card: "rgba(0, 229, 255, 0.035)",
      table: "rgba(0, 229, 255, 0.035)",
      input: "rgba(0, 229, 255, 0.035)",
      group: "rgba(0, 229, 255, 0.035)",
      hover: "#0D141B",
      navActive: "rgba(0, 229, 255, 0.035)",
      selected: "#033039",
      border: "rgba(0, 229, 255, 0.18)",
      borderStrong: "#4FB3CC",
      text: "#9FD8E6",
      textStrong: "#9FD8E6",
      textMuted: "rgba(244, 241, 255, 0.8)",
      textFaint: "#4FB3CC",
      accent: "#00E5FF",
      accentHover: "#2EEAFF",
      accentInk: "#0B0B0C",
      badgeBg: "rgba(0, 229, 255, 0.035)",
      danger: "#FF8A8A",
      warn: "#FBBF24",
      ok: "#34D399",
      info: "#00E5FF",
      tag1: "#00E5FF",
      tag2: "#34D399",
      tag3: "#FBBF24",
      tag4: "rgba(244, 241, 255, 0.8)",
    },
    shape: {
      radius: 0,
      rowHeight: 26,
      cardPadding: 14,
      density: "roomy",
      cardBorderWidth: 0,
      cardShadow: "rgba(0, 229, 255, 0.05) 0px 0px 30px 0px inset",
      fontSans: "Inter, sans-serif",
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "border-top-accent",
      cardMinHeight: 268,
      backdrop: "none",
    },
  },
  {
    id: "19-accessible",
    name: "Accessibility",
    mode: "light",
    description:
      "High-contrast light theme, 15px body text, 48px targets, thick focus rings, state shown in text and width, not colour alone.",
    tokens: {
      canvas: "#FFFFFF",
      tint: "#FFFFFF",
      chrome: "#FFFFFF",
      card: "#FFFFFF",
      table: "#F2F2F2",
      input: "#FFFFFF",
      group: "#FFFFFF",
      hover: "#E8F0FE",
      navActive: "#E8F0FE",
      selected: "#E8F0FE",
      border: "#111111",
      borderStrong: "#111111",
      text: "#111111",
      textStrong: "#111111",
      textMuted: "#222222",
      textFaint: "#333333",
      accent: "#0B4FBE",
      accentHover: "#09419C",
      accentInk: "#FFFFFF",
      badgeBg: "#FFFFFF",
      danger: "#8C1D18",
      warn: "#D97706",
      ok: "#12A150",
      info: "#0B4FBE",
      tag1: "#0B4FBE",
      tag2: "#12A150",
      tag3: "#D97706",
      tag4: "#222222",
    },
    shape: {
      radius: 0,
      rowHeight: 79,
      cardPadding: 0,
      density: "roomy",
      cardBorderWidth: 2,
      cardShadow: "none",
      fontSans: "Inter, sans-serif",
      fontMono: '"JetBrains Mono", monospace',
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "table",
      cardStyle: "outlined",
      showMinimap: true,
      columns: 1,
      activeIndicator: "left-bar",
      cardMinHeight: 0,
      backdrop: "none",
    },
  },
  {
    id: "20-warm",
    name: "Warm",
    mode: "light",
    description:
      "Cream and terracotta, soft rounded cards, generous spacing, calm unhurried hierarchy.",
    tokens: {
      canvas: "#E9DCC3",
      tint: "#E9DCC3",
      chrome: "#F7EEDC",
      card: "#E9DCC3",
      table: "#FBF5E7",
      input: "#FBF5E7",
      group: "#F7EEDC",
      hover: "rgba(255, 252, 242, 0.72)",
      navActive: "rgba(255, 252, 242, 0.72)",
      selected: "rgba(255, 252, 242, 0.72)",
      border: "#CBB794",
      borderStrong: "#D9D2C2",
      text: "#4A3728",
      textStrong: "#4A3728",
      textMuted: "#6B5540",
      textFaint: "#8C7355",
      accent: "#B99C74",
      accentHover: "#98805F",
      accentInk: "#0B0B0C",
      badgeBg: "#FBF5E7",
      danger: "#8A3B22",
      warn: "#A8791F",
      ok: "#3E7A4E",
      info: "#B99C74",
      tag1: "#B99C74",
      tag2: "#3E7A4E",
      tag3: "#A8791F",
      tag4: "#6B5540",
    },
    shape: {
      radius: 0,
      rowHeight: 27,
      cardPadding: 6,
      density: "roomy",
      cardBorderWidth: 0,
      cardShadow: "none",
      fontSans: '"Source Serif 4", serif',
      fontMono: "Inter, sans-serif",
      uppercaseLabels: true,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "flat",
      showMinimap: true,
      columns: 3,
      activeIndicator: "ring",
      cardMinHeight: 264,
      backdrop: "none",
    },
  },
  {
    id: "21-clear",
    name: "Clear",
    mode: "dark",
    description:
      "Transparent: the Windows 11 acrylic backdrop shows the desktop through the window, with a frost and tint you control in Settings.",
    tokens: {
      canvas: "rgba(11, 13, 16, 0.0)",
      tint: "#0B0D10",
      chrome: "rgba(11, 13, 16, 0.7)",
      card: "rgba(20, 23, 28, 0.7)",
      table: "rgba(20, 23, 28, 0.64)",
      input: "rgba(20, 23, 28, 0.74)",
      group: "rgba(20, 23, 28, 0.58)",
      hover: "rgba(35, 42, 51, 0.66)",
      navActive: "rgba(35, 42, 51, 0.72)",
      selected: "rgba(182, 224, 91, 0.18)",
      border: "rgba(35, 42, 51, 0.78)",
      borderStrong: "rgba(35, 42, 51, 1)",
      text: "#EDF1F7",
      textStrong: "#ffffff",
      textMuted: "#D2D9E3",
      textFaint: "#BCC4D0",
      accent: "#B6E05B",
      accentHover: "#C9EC7C",
      accentInk: "#10160A",
      badgeBg: "rgba(35, 42, 51, 0.8)",
      danger: "#f87171",
      warn: "#fbbf24",
      ok: "#4ade80",
      info: "#7dd3fc",
      tag1: "#c4b5fd",
      tag2: "#f9a8d4",
      tag3: "#fdba74",
      tag4: "#7dd3fc",
    },
    shape: {
      radius: 12,
      rowHeight: 34,
      cardPadding: 16,
      density: "comfortable",
      cardBorderWidth: 1,
      cardShadow: "0 1px 2px rgba(0, 0, 0, 0.25)",
      fontSans: '"Segoe UI Variable", "Segoe UI", Inter, system-ui, sans-serif',
      fontMono: '"JetBrains Mono", "Cascadia Code", Consolas, monospace',
      uppercaseLabels: false,
    },
    flags: {
      defaultView: "grid",
      cardStyle: "raised",
      showMinimap: true,
      columns: 3,
      activeIndicator: "ring",
      cardMinHeight: 200,
      backdrop: "acrylic",
    },
  },
];

/**
 * The design a fresh install opens on: Clear, so the window shows the desktop from first launch and
 * the background controls are live out of the box. Falls back to the first dark card grid, then to
 * the first registered theme, so the app still opens if Clear is ever removed.
 */
const DEFAULT_THEME: ThemeDefinition =
  THEMES.find((theme) => theme.id === "21-clear") ??
  THEMES.find((theme) => theme.mode === "dark" && theme.flags.defaultView === "grid") ??
  (THEMES[0] as ThemeDefinition);

export const DEFAULT_THEME_ID = DEFAULT_THEME.id;

/** Where the old two-way dark/light switch lands when a saved mode is all we have. */
export const LIGHT_THEME_ID: string = (
  THEMES.find((theme) => theme.mode === "light" && theme.flags.defaultView === "grid") ??
  DEFAULT_THEME
).id;

export const THEME_STORAGE_KEY = "spidergit-theme-id";

const TOKEN_VARS: ReadonlyArray<readonly [keyof ThemeTokens, string]> = [
  ["canvas", "--sg-canvas"],
  ["tint", "--sg-tint"],
  ["chrome", "--sg-chrome"],
  ["card", "--sg-card"],
  ["table", "--sg-table"],
  ["input", "--sg-input"],
  ["group", "--sg-group"],
  ["hover", "--sg-hover"],
  ["navActive", "--sg-nav-active"],
  ["selected", "--sg-selected"],
  ["border", "--sg-border"],
  ["borderStrong", "--sg-border-strong"],
  ["text", "--sg-text"],
  ["textStrong", "--sg-text-strong"],
  ["textMuted", "--sg-text-muted"],
  ["textFaint", "--sg-text-faint"],
  ["accent", "--sg-accent"],
  ["accentHover", "--sg-accent-hover"],
  ["accentInk", "--sg-accent-ink"],
  ["badgeBg", "--sg-badge-bg"],
  ["danger", "--sg-danger"],
  ["warn", "--sg-warn"],
  ["ok", "--sg-ok"],
  ["info", "--sg-info"],
  ["tag1", "--sg-tag-1"],
  ["tag2", "--sg-tag-2"],
  ["tag3", "--sg-tag-3"],
  ["tag4", "--sg-tag-4"],
];

/** The CSS custom properties a theme paints with, as a plain map. */
export function themeCssVars(theme: ThemeDefinition): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const [key, cssVar] of TOKEN_VARS) {
    vars[cssVar] = theme.tokens[key];
  }
  vars["--sg-card-shadow"] = theme.shape.cardShadow;
  vars["--sg-radius"] = `${theme.shape.radius}px`;
  vars["--sg-row-h"] = `${theme.shape.rowHeight}px`;
  vars["--sg-card-pad"] = `${theme.shape.cardPadding}px`;
  vars["--sg-card-border"] = `${theme.shape.cardBorderWidth}px`;
  vars["--sg-font-sans"] = theme.shape.fontSans;
  vars["--sg-font-mono"] = theme.shape.fontMono;
  vars["--sg-cols"] = String(theme.flags.columns);
  vars["--sg-card-min-h"] =
    theme.flags.cardMinHeight > 0 ? `${theme.flags.cardMinHeight}px` : "180px";
  return vars;
}

export function getTheme(id: string | null | undefined): ThemeDefinition {
  return THEMES.find((theme) => theme.id === id) ?? DEFAULT_THEME;
}

/** The first theme in the other mode, used by the header's quick dark/light switch. */
export function counterpartTheme(id: string): ThemeDefinition {
  const current = getTheme(id);
  const other: ThemeMode = current.mode === "dark" ? "light" : "dark";
  return (
    THEMES.find((theme) => theme.mode === other && theme.flags.defaultView === "grid") ??
    THEMES.find((theme) => theme.mode === other) ??
    DEFAULT_THEME
  );
}

/** Split a CSS colour into channels, or null when it is not one of the shapes themes use. */
function colorChannels(value: string): [number, number, number, number] | null {
  const text = value.trim();
  const hex = text.startsWith("#") ? text.slice(1) : null;
  if (hex && (hex.length === 3 || hex.length === 6)) {
    const full =
      hex.length === 3
        ? hex
            .split("")
            .map((c) => c + c)
            .join("")
        : hex;
    const r = parseInt(full.slice(0, 2), 16);
    const g = parseInt(full.slice(2, 4), 16);
    const b = parseInt(full.slice(4, 6), 16);
    if (![r, g, b].every((n) => Number.isFinite(n))) return null;
    return [r, g, b, 1];
  }
  const rgba = text.match(/^rgba?\(([^)]+)\)$/i);
  const body = rgba?.[1];
  if (body) {
    const parts = body.split(",").map((part) => Number(part.trim()));
    const r = parts[0] ?? 0;
    const g = parts[1] ?? 0;
    const b = parts[2] ?? 0;
    const a = parts[3] ?? 1;
    if ([r, g, b].every((n) => Number.isFinite(n))) return [r, g, b, a];
  }
  return null;
}

function toHex(r: number, g: number, b: number): string {
  const channel = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, "0");
  return `#${channel(r)}${channel(g)}${channel(b)}`;
}

/**
 * The colour the OS caption bar should wear for this theme: the theme's own opaque surface where it
 * has one, otherwise its translucent chrome flattened over its tint. Returns `#rrggbb` so the
 * runtime never has to understand alpha.
 */
export function captionBaseColor(tokens: ThemeTokens): string {
  const canvas = colorChannels(tokens.canvas);
  if (canvas && canvas[3] >= 0.9) return toHex(canvas[0], canvas[1], canvas[2]);
  const [tr, tg, tb] = colorChannels(tokens.tint) ?? ([12, 14, 18, 1] as const);
  const chrome = colorChannels(tokens.chrome);
  if (!chrome) return toHex(tr, tg, tb);
  const [cr, cg, cb, ca] = chrome;
  return toHex(cr * ca + tr * (1 - ca), cg * ca + tg * (1 - ca), cb * ca + tb * (1 - ca));
}

/** The caption text colour: the theme's own body text colour, readable on the base above. */
export function captionTextColor(tokens: ThemeTokens): string {
  return tokens.text;
}

/** Paint a theme onto a root element: the mode attribute plus every token variable. */
export function applyTheme(theme: ThemeDefinition, root?: HTMLElement | null): void {
  const target = root ?? (typeof document === "undefined" ? null : document.documentElement);
  if (!target) return;
  target.setAttribute("data-theme", theme.mode);
  target.setAttribute("data-theme-id", theme.id);
  target.setAttribute("data-theme-upper", theme.shape.uppercaseLabels ? "true" : "false");
  target.setAttribute("data-backdrop", theme.flags.backdrop === "acrylic" ? "on" : "off");
  for (const [name, value] of Object.entries(themeCssVars(theme))) {
    target.style.setProperty(name, value);
  }
}

/** Swatches for a theme tile: canvas, card, accent, text. */
export function themeSwatches(theme: ThemeDefinition): string[] {
  return [theme.tokens.canvas, theme.tokens.card, theme.tokens.accent, theme.tokens.text];
}
