# Releasing (Rust edition)

The version lives in **one place**: `version = "X.Y.Z"` in `Cargo.toml`. The window title, About box and `build.bat` all read it. The Git tag must be `v` + that version (for example `v2.0.1`).

## Release steps

1. Change `version` in `Cargo.toml` (and the same numbers in `app.rc` so the exe's file properties match).
2. Add a `## [X.Y.Z]` section at the top of `CHANGELOG.md`: it becomes the release notes.
3. Run `cargo build` once so `Cargo.lock` picks up the new version, and commit `Cargo.lock` too (the builds use `--locked`).
4. Commit and push to `main`. The **CI** workflow runs the tests and a full build; wait for it to turn green.
5. Tag and push the tag:

   ```bat
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

   The **Release** workflow checks that the tag matches `Cargo.toml`, tests, builds, and publishes the GitHub Release with `KZReleaseTracker.exe`, its `.sha256` and the notes.
6. Download the exe from the release and run it once. The title bar must show the new version.

### Without GitHub Actions

Double-click `build.bat` (output in `dist\`), then *Releases > Draft a new release* on GitHub: tag `vX.Y.Z`, paste `dist\release-notes-vX.Y.Z.md`, attach `KZReleaseTracker.exe` and `KZReleaseTracker.exe.sha256`.

The **Build Windows exe** workflow (*Actions > Run workflow*) builds an exe as a downloadable artifact only; it never touches your Releases.

## Troubleshooting the build

| Message | Fix |
|---|---|
| `cargo not found` | Install Rust from https://rustup.rs, then open a new window |
| ``linker `link.exe` not found`` | Install *Build Tools for Visual Studio*, workload *Desktop development with C++* |
| `RC.EXE` / `could not embed the resources` | Same workload; tick a Windows 10/11 SDK |
| `the lock file needs to be updated` | Run `cargo build` once (without `--locked`) and commit `Cargo.lock` |
| Windows SmartScreen warns about the exe | The exe is not code-signed. Compare its SHA-256 with the one in the release notes |
