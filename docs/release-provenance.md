# Releases: how each one was made

This note exists so nobody has to guess where an installer came from.

## What is automated today

`.github/workflows/release.yml` runs when a tag is pushed. It builds the desktop app on a Windows
runner and attaches the NSIS installer to the GitHub release for that tag.

That workflow has been exercised once, on a throwaway pre-release tag (`v0.1.3-rc1`), which built
and attached an installer correctly. The tag and its release were deleted afterwards. The first tag
cut after this note is therefore the first real test of the automation end to end.

## How the published installers were actually made

Releases `v0.1.1` through `v0.1.6` were built by hand on a Windows 10 machine (build 19045) with
`pnpm tauri build`, installed over the previous version, launched, checked, and then uploaded to the
release page by hand. Each tag points at a commit on the branch that was merged to `main`, and each
release carries the installer that was built from that commit.

So: the tags and the code they name are the real history, and the binaries match that code, but the
binary for those releases was not produced by CI. That changes from the next tag onward.

## What a release is expected to contain

- A tag named `v<version>`, matching the version in `apps/desktop/src-tauri/tauri.conf.json`.
- The NSIS installer, `Rhiza_<version>_x64-setup.exe`, attached to the release.
- A CHANGELOG entry for that version.
- Release notes that say plainly what was and was not verified. The Windows 11 backdrop path is
  present but was not verified on a Windows 11 machine, so notes must not claim Windows 11 support.

## Known gaps, stated on purpose

- The installer is not code-signed, so Windows SmartScreen warns on first run. That is expected and
  is not a defect.
- No licence has been chosen yet, so the repository does not grant rights beyond what GitHub's terms
  provide. That is the owner's decision.
