# Release policy

- Completed changes must be committed, pushed, and released; do not leave completed fixes or features only in the working tree.
- Do not add assistant names, signatures, attribution, or Co-authored-by trailers to commits, release notes, or project files. Use the configured repository Git identity.
- Releases are manual: build with `scripts/build-appimage.sh`, then publish with `gh release create` and attach `dist/LinuxAppManager-x86_64.AppImage`. Do not add a CI release workflow.
- Validate the changes and the self-contained AppImage before publishing. Keep Cargo, AppDir and tool build artifacts on the project drive under `target/`.
- Install the released bundle on the local machine and verify the launcher works independently of the project drive. Preserve bundled libraries; never substitute a bare binary for the installed bundle.
- Do not investigate or change atlas unless requested.
