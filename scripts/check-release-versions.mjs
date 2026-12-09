import fs from "node:fs";
import process from "node:process";

const rootPkg = JSON.parse(fs.readFileSync("package.json", "utf8"));
const desktopPkg = JSON.parse(fs.readFileSync("apps/desktop/package.json", "utf8"));
const tauriConf = JSON.parse(fs.readFileSync("apps/desktop/src-tauri/tauri.conf.json", "utf8"));
const cargoToml = fs.readFileSync("Cargo.toml", "utf8");
const cargoVersionMatch = cargoToml.match(/\[workspace\.package\][\s\S]*?version\s*=\s*"([^"]+)"/);

if (!cargoVersionMatch) {
  console.error("Could not locate [workspace.package] version in Cargo.toml");
  process.exit(1);
}

const versions = {
  "package.json": rootPkg.version,
  "apps/desktop/package.json": desktopPkg.version,
  "apps/desktop/src-tauri/tauri.conf.json": tauriConf.version,
  "Cargo.toml": cargoVersionMatch[1],
};

const unique = new Set(Object.values(versions));
if (unique.size !== 1) {
  console.error("Version mismatch across release manifests:", versions);
  process.exit(1);
}

console.log(`Release version verified consistent across all manifests: ${rootPkg.version}`);
