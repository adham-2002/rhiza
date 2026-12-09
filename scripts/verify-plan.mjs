import { spawnSync } from "node:child_process";
import process from "node:process";

const PLAN_SUITES = {
  "01": [
    {
      name: "typecheck",
      command: "pnpm",
      args: ["typecheck"],
    },
    {
      name: "lint",
      command: "pnpm",
      args: ["lint"],
    },
    {
      name: "vitest-01",
      command: "pnpm",
      args: ["exec", "vitest", "run", "apps/desktop/src/App.test.tsx"],
    },
    {
      name: "integration-01",
      command: "pnpm",
      args: ["test:integration"],
    },
    {
      name: "cargo-fmt",
      command: "cargo",
      args: ["fmt", "--all", "--", "--check"],
    },
    {
      name: "cargo-clippy",
      command: "cargo",
      args: ["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    },
    {
      name: "cargo-test",
      command: "cargo",
      args: ["test", "--workspace", "--locked"],
    },
    {
      name: "ts-binding-drift",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "--features", "ts-bindings", "--locked"],
    },
  ],
  "02": [
    {
      name: "cargo-fmt",
      command: "cargo",
      args: ["fmt", "--all", "--", "--check"],
    },
    {
      name: "cargo-clippy-storage",
      command: "cargo",
      args: [
        "clippy",
        "-p",
        "spidergit-domain",
        "-p",
        "spidergit-storage",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
      ],
    },
    {
      name: "cargo-test-storage",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "-p", "spidergit-storage", "--locked"],
    },
    {
      name: "ts-binding-drift",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "--features", "ts-bindings", "--locked"],
    },
  ],
  "03": [
    {
      name: "cargo-fmt",
      command: "cargo",
      args: ["fmt", "--all", "--", "--check"],
    },
    {
      name: "cargo-clippy-runner",
      command: "cargo",
      args: [
        "clippy",
        "-p",
        "spidergit-git",
        "-p",
        "spidergit-application",
        "-p",
        "spidergit-desktop",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
      ],
    },
    {
      name: "cargo-test-runner",
      command: "cargo",
      args: ["test", "-p", "spidergit-git", "-p", "spidergit-application", "--locked"],
    },
  ],
  "04": [
    {
      name: "typecheck",
      command: "pnpm",
      args: ["typecheck"],
    },
    {
      name: "lint",
      command: "pnpm",
      args: ["lint"],
    },
    {
      name: "vitest-04",
      command: "pnpm",
      args: ["exec", "vitest", "run", "apps/desktop/src/features/roots/RootPicker.test.tsx"],
    },
    {
      name: "cargo-fmt",
      command: "cargo",
      args: ["fmt", "--all", "--", "--check"],
    },
    {
      name: "cargo-clippy-discovery",
      command: "cargo",
      args: [
        "clippy",
        "-p",
        "spidergit-domain",
        "-p",
        "spidergit-git",
        "-p",
        "spidergit-storage",
        "-p",
        "spidergit-application",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
      ],
    },
    {
      name: "cargo-test-discovery",
      command: "cargo",
      args: [
        "test",
        "-p",
        "spidergit-domain",
        "-p",
        "spidergit-git",
        "-p",
        "spidergit-application",
        "--locked",
      ],
    },
    {
      name: "ts-binding-drift",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "--features", "ts-bindings", "--locked"],
    },
  ],
  "05": [
    {
      name: "cargo-fmt",
      command: "cargo",
      args: ["fmt", "--all", "--", "--check"],
    },
    {
      name: "cargo-clippy-status",
      command: "cargo",
      args: [
        "clippy",
        "-p",
        "spidergit-domain",
        "-p",
        "spidergit-git",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
      ],
    },
    {
      name: "cargo-test-status",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "-p", "spidergit-git", "--locked"],
    },
    {
      name: "ts-binding-drift",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "--features", "ts-bindings", "--locked"],
    },
  ],
  "06": [
    {
      name: "typecheck",
      command: "pnpm",
      args: ["typecheck"],
    },
    {
      name: "lint",
      command: "pnpm",
      args: ["lint"],
    },
    {
      name: "vitest-06",
      command: "pnpm",
      args: ["test"],
    },
    {
      name: "cargo-fmt",
      command: "cargo",
      args: ["fmt", "--all", "--", "--check"],
    },
    {
      name: "cargo-clippy-workspace",
      command: "cargo",
      args: ["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    },
    {
      name: "cargo-test-workspace",
      command: "cargo",
      args: ["test", "--workspace", "--locked"],
    },
    {
      name: "ts-binding-drift",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "--features", "ts-bindings", "--locked"],
    },
  ],
  "07": [
    {
      name: "cargo-fmt",
      command: "cargo",
      args: ["fmt", "--all", "--", "--check"],
    },
    {
      name: "cargo-clippy-org",
      command: "cargo",
      args: [
        "clippy",
        "-p",
        "spidergit-domain",
        "-p",
        "spidergit-storage",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
      ],
    },
    {
      name: "cargo-test-org",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "-p", "spidergit-storage", "--locked"],
    },
  ],
  "08": [
    { name: "cargo-fmt", command: "cargo", args: ["fmt", "--all", "--", "--check"] },
    {
      name: "cargo-clippy-providers",
      command: "cargo",
      args: [
        "clippy",
        "-p",
        "spidergit-providers",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
      ],
    },
    {
      name: "cargo-test-providers",
      command: "cargo",
      args: ["test", "-p", "spidergit-providers", "--locked"],
    },
  ],
  "09": [
    {
      name: "cargo-test-github",
      command: "cargo",
      args: ["test", "-p", "spidergit-providers", "github", "--locked"],
    },
  ],
  10: [
    {
      name: "cargo-test-gitlab",
      command: "cargo",
      args: ["test", "-p", "spidergit-providers", "gitlab", "--locked"],
    },
  ],
  11: [
    { name: "cargo-fmt", command: "cargo", args: ["fmt", "--all", "--", "--check"] },
    {
      name: "cargo-clippy-reconcile",
      command: "cargo",
      args: [
        "clippy",
        "-p",
        "spidergit-domain",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
      ],
    },
    {
      name: "cargo-test-reconcile",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "--locked"],
    },
  ],
  12: [
    {
      name: "cargo-test-journal",
      command: "cargo",
      args: ["test", "-p", "spidergit-storage", "journal", "--locked"],
    },
  ],
  13: [
    {
      name: "cargo-test-clone",
      command: "cargo",
      args: ["test", "-p", "spidergit-git", "clone", "--locked"],
    },
  ],
  14: [
    {
      name: "cargo-test-secrets",
      command: "cargo",
      args: ["test", "-p", "spidergit-git", "secrets", "--locked"],
    },
    {
      name: "cargo-test-writes",
      command: "cargo",
      args: ["test", "-p", "spidergit-application", "--features", "writes", "writes", "--locked"],
    },
  ],
  15: [
    {
      name: "cargo-test-onboard",
      command: "cargo",
      args: ["test", "-p", "spidergit-git", "onboard", "--locked"],
    },
  ],
  16: [
    {
      name: "cargo-test-batch",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "batch", "--locked"],
    },
  ],
  17: [
    { name: "cargo-fmt", command: "cargo", args: ["fmt", "--all", "--", "--check"] },
    {
      name: "cargo-clippy-mcp",
      command: "cargo",
      args: ["clippy", "-p", "spidergit-mcp", "--all-targets", "--locked", "--", "-D", "warnings"],
    },
    {
      name: "cargo-test-mcp",
      command: "cargo",
      args: ["test", "-p", "spidergit-mcp", "-p", "spidergit-application", "mcp", "--locked"],
    },
  ],
  18: [
    {
      name: "cargo-test-search",
      command: "cargo",
      args: ["test", "-p", "spidergit-git", "search", "--locked"],
    },
    {
      name: "cargo-test-report",
      command: "cargo",
      args: ["test", "-p", "spidergit-application", "report", "--locked"],
    },
  ],
  19: [
    { name: "version-check", command: "node", args: ["scripts/check-release-versions.mjs"] },
    { name: "typecheck", command: "pnpm", args: ["typecheck"] },
    { name: "lint", command: "pnpm", args: ["lint"] },
    { name: "vitest", command: "pnpm", args: ["test"] },
    { name: "integration", command: "pnpm", args: ["test:integration"] },
    { name: "cargo-fmt", command: "cargo", args: ["fmt", "--all", "--", "--check"] },
    {
      name: "cargo-clippy-all",
      command: "cargo",
      args: ["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    },
    { name: "cargo-test-all", command: "cargo", args: ["test", "--workspace", "--locked"] },
    {
      name: "ts-binding-drift",
      command: "cargo",
      args: ["test", "-p", "spidergit-domain", "--features", "ts-bindings", "--locked"],
    },
  ],
};

const planId = process.argv[2];
if (!planId) {
  console.error("Usage: pnpm verify:plan <plan-id>");
  process.exit(1);
}

const suite = PLAN_SUITES[planId];
if (!suite || suite.length === 0) {
  console.error(`Plan "${planId}" is not registered or has an empty verification suite.`);
  process.exit(1);
}

for (const step of suite) {
  console.log(`\n==> [plan ${planId}] ${step.name}: ${step.command} ${step.args.join(" ")}`);
  const result = spawnSync(step.command, step.args, {
    stdio: "inherit",
    shell: process.platform === "win32",
  });

  if (result.error) {
    console.error(`Failed to launch "${step.command}": ${result.error.message}`);
    process.exit(1);
  }

  if (result.status !== 0) {
    console.error(`Step "${step.name}" failed with exit code ${result.status ?? 1}.`);
    process.exit(result.status ?? 1);
  }
}

console.log(`\n[plan ${planId}] All ${suite.length} verification steps passed.`);
