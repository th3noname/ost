# Releasing OST

The maintainer's checklist for a release. The workflow that builds, signs
and publishes it is [release.yml](../.github/workflows/release.yml); how
its files are signed and checked is in
[release signing](security/release-signing.md).

1. **The version pull request.** On a branch from `main`:
   - set the version in `Cargo.toml`, `desktop/Cargo.toml`, both
     `desktop/packaging/aur/*/PKGBUILD` and a new `<release>` in
     `desktop/packaging/io.github.RandyNorthrup.ost.metainfo.xml`; let
     cargo record it in `Cargo.lock` and `fuzz/Cargo.lock` (a
     `cargo metadata --format-version 1 >/dev/null` in each workspace, after
     which `cargo metadata --locked` passes in both); and update the
     version the docs name (SECURITY.md's supported versions,
     docs/security/reproducible-builds.md, the OpenSSF page);
   - assemble the changelog from its fragments:

     ```sh
     python3 tools/ci/changelog.py assemble X.Y.Z --date YYYY-MM-DD
     ```

     It writes CHANGELOG.md's `## [X.Y.Z] - YYYY-MM-DD` section under
     Unreleased (Added, Changed, Deprecated, Removed, Fixed, Security;
     entries by pull request, then task; duplicates once), empties
     Unreleased and deletes the fragments in
     [changelog.d](../changelog.d/README.md). Read it through, then write
     the release's summary by hand: one paragraph right under the
     section's heading, above its first list or `###` heading, with any
     thanks. It is required: the release page opens with it, and
     release.yml's version job stops the release without one
     (`node tools/ci/changelog-summary.mjs X.Y.Z HEAD` shows it, or says
     what's missing).
     (`python3 tools/ci/changelog.py preview` shows the section first
     without changing anything.) CI refuses a version change while
     fragments are left.
2. **Merge it**, then run the release workflow as a dry run on that exact
   commit: `gh workflow run release.yml --ref main -f dry_run=true`. It
   builds every package without signing or publishing; install them and
   check they start.
3. **Tag the commit** with a signed annotated tag and push only that tag
   ([release signing, "Signed tags"](security/release-signing.md#signed-tags)):

   ```sh
   git tag -s vX.Y.Z -m "OST X.Y.Z" <commit>
   git -c gpg.ssh.allowedSignersFile=.github/release-tag-signers verify-tag vX.Y.Z
   git push origin refs/tags/vX.Y.Z
   ```

   The push starts release.yml, which checks the tag's signature, runs CI
   and fuzzing on the tagged commit, builds and attests every package and
   publishes the release. Release tags can't be moved or deleted, and a
   published release's files can't be changed.
4. **Afterwards:** verify the published files
   ([Verifying a download](../SECURITY.md#verifying-a-download)), put the
   changelog's section in the release's notes if they should carry it, and
   update the AUR packages (`desktop/packaging/update-aur.sh X.Y.Z`) when
   the workflow didn't.
