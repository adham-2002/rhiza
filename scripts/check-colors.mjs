// Fails when a colour literal appears anywhere outside the token layer.
//
// The token layer is src/lib/themes.ts (the theme registry) and src/styles/tokens.css (the values
// the page wears before the first paint). Everything else in the app must read --sg-* tokens, so a
// theme switch actually repaints the whole window instead of only the parts someone remembered.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";

const SRC = join("apps", "desktop", "src");
const EXTRA_FILES = [join("apps", "desktop", "index.html")];
const ALLOWED = new Set([join("lib", "themes.ts"), join("styles", "tokens.css")]);
const EXTENSIONS = [".ts", ".tsx", ".css", ".html"];
const PATTERNS = [
  { label: "hex colour", re: /#[0-9a-fA-F]{3}(?:[0-9a-fA-F]{3})?(?:[0-9a-fA-F]{2})?\b/ },
  { label: "rgb()/rgba()", re: /\brgba?\(/ },
  { label: "hsl()/hsla()", re: /\bhsla?\(/ },
];
// #root, #app and friends are selectors, not colours: a hex match must contain a digit.
const SELECTOR = /^#[a-zA-Z]/;

function walk(dir, out = []) {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) walk(full, out);
    else if (EXTENSIONS.some((ext) => entry.endsWith(ext))) out.push(full);
  }
  return out;
}

const files = [...walk(SRC), ...EXTRA_FILES];
const offenders = [];
for (const file of files) {
  const rel = relative(SRC, file);
  if (ALLOWED.has(rel)) continue;
  const lines = readFileSync(file, "utf8").split(/\r?\n/);
  lines.forEach((line, index) => {
    for (const { label, re } of PATTERNS) {
      const match = line.match(re);
      if (!match) continue;
      if (label === "hex colour" && SELECTOR.test(match[0])) continue;
      if (label === "hex colour" && !/\d/.test(match[0])) continue;
      offenders.push(`${file.split(sep).join("/")}:${index + 1}: ${label}: ${line.trim()}`);
    }
  });
}

if (offenders.length > 0) {
  console.error("Colour literals outside the token layer:");
  for (const offender of offenders) console.error("  " + offender);
  console.error(
    `\n${offenders.length} finding(s). Read a token (var(--sg-*)) or add the value to src/lib/themes.ts.`,
  );
  process.exit(1);
}
console.log(`Colour check passed: ${files.length} files, no literals outside the token layer.`);
