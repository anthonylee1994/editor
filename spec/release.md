# Release

A release is a version tag pushed to `origin`. GitHub Actions
(`.github/workflows/build.yml`) builds `ed.app` for macOS arm64 with
`release.sh` and publishes `ed-macos-arm64.zip` as a GitHub release named
after the tag, with generated notes.

## Steps

1. Make sure the work is ready: `cargo +nightly fmt --all`, `cargo lint` with
   no warnings, tests pass.
2. Bump `version` under `[workspace.package]` in the root `Cargo.toml`, then
   run `cargo check` so `Cargo.lock` picks it up. Minor bump (`2.16.0` →
   `2.17.0`) by default; patch for a fix-only release.
3. Commit on `main`. The bump goes in the same commit as the change it ships,
   with "bump version to x.y.z" in the message; a separate commit only when
   everything else is already committed.
4. Tag that commit `x.y.z`: a lightweight tag, no `v` prefix.
5. Push both: `git push origin main refs/tags/x.y.z`.
6. Check the Build run in the repository's Actions tab and report its result.

## Rules

- The tag must equal the `Cargo.toml` version exactly; the workflow fails
  otherwise. The app's bundle version comes from the same value.
- CI builds with `--locked`, so a `Cargo.lock` that was not updated with the
  bump fails the build.
- Only tags matching `x.y.z` publish. Manual and pull request runs of the
  workflow upload the zip as a workflow artifact instead.
- A tag that has been pushed is not moved or reused. If its build fails, fix
  it and release the next patch version.
- The build is unsigned; `install.sh` signs it locally.
