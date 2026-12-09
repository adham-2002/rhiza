import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";

const tests = [];

function test(name, fn) {
  tests.push({ name, fn });
}

function assert(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

test("synthetic git fixture initializes with isolated HOME and synthetic identity", () => {
  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), "spidergit-fixture-"));
  const fakeHome = path.join(tmpRoot, "home");
  const repoDir = path.join(tmpRoot, "repo");
  fs.mkdirSync(fakeHome, { recursive: true });
  fs.mkdirSync(repoDir, { recursive: true });

  const env = {
    ...process.env,
    HOME: fakeHome,
    USERPROFILE: fakeHome,
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_TERMINAL_PROMPT: "0",
    GIT_AUTHOR_NAME: "SpiderGit Fixture",
    GIT_AUTHOR_EMAIL: "fixture@example.invalid",
    GIT_COMMITTER_NAME: "SpiderGit Fixture",
    GIT_COMMITTER_EMAIL: "fixture@example.invalid",
  };

  try {
    const init = spawnSync("git", ["init", "-b", "main"], {
      cwd: repoDir,
      env,
      encoding: "utf8",
    });
    assert(init.status === 0, `git init failed: ${init.stderr}`);

    fs.writeFileSync(path.join(repoDir, "README.txt"), "synthetic fixture\n", "utf8");

    const add = spawnSync("git", ["add", "README.txt"], { cwd: repoDir, env, encoding: "utf8" });
    assert(add.status === 0, `git add failed: ${add.stderr}`);

    const commit = spawnSync("git", ["commit", "-m", "fixture commit"], {
      cwd: repoDir,
      env,
      encoding: "utf8",
    });
    assert(commit.status === 0, `git commit failed: ${commit.stderr}`);

    const status = spawnSync("git", ["status", "--porcelain=v2", "--branch"], {
      cwd: repoDir,
      env,
      encoding: "utf8",
    });
    assert(status.status === 0, `git status failed: ${status.stderr}`);
    assert(status.stdout.includes("# branch.head main"), "expected main branch in status output");
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }
});

test("verify-plan rejects unknown plan IDs with nonzero exit", () => {
  const result = spawnSync(process.execPath, ["scripts/verify-plan.mjs", "99"], {
    encoding: "utf8",
  });
  assert(result.status !== 0, "expected nonzero exit code for unknown plan ID");
});

if (tests.length === 0) {
  console.error("Zero integration tests registered.");
  process.exit(1);
}

let passed = 0;
for (const entry of tests) {
  try {
    entry.fn();
    passed += 1;
    console.log(`PASS: ${entry.name}`);
  } catch (err) {
    console.error(`FAIL: ${entry.name}`);
    console.error(err instanceof Error ? err.message : String(err));
    process.exit(1);
  }
}

console.log(`Integration suite passed: ${passed}/${tests.length} tests.`);
