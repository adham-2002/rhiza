import { spawnSync } from "node:child_process";
import process from "node:process";

const diff = spawnSync("git", ["diff", "--cached", "--name-only", "--diff-filter=ACMR"], {
  encoding: "utf8",
});

if (diff.status !== 0) {
  console.log("Not inside a Git worktree or no staged files available; skipping staged check.");
  process.exit(0);
}

const files = diff.stdout
  .split(/\r?\n/)
  .map((line) => line.trim())
  .filter(Boolean);

if (files.length === 0) {
  console.log("No staged files to check.");
  process.exit(0);
}

const jsTsFiles = files.filter((file) => /\.(ts|tsx|js|mjs|cjs)$/.test(file));
const formatFiles = files.filter(
  (file) =>
    /\.(ts|tsx|js|mjs|cjs|json|css|html|yml|yaml)$/.test(file) &&
    !file.startsWith("docs/") &&
    !file.startsWith(".claude/"),
);

if (jsTsFiles.length > 0) {
  const lint = spawnSync("pnpm", ["exec", "eslint", ...jsTsFiles], {
    stdio: "inherit",
    shell: process.platform === "win32",
  });
  if (lint.status !== 0) {
    process.exit(lint.status ?? 1);
  }
}

if (formatFiles.length > 0) {
  const fmt = spawnSync("pnpm", ["exec", "prettier", "--check", ...formatFiles], {
    stdio: "inherit",
    shell: process.platform === "win32",
  });
  if (fmt.status !== 0) {
    process.exit(fmt.status ?? 1);
  }
}

console.log(`Staged-file check passed for ${files.length} file(s).`);
