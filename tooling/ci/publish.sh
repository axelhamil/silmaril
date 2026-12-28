#!/usr/bin/env bash
# Uploads the archives of a tag to its release. For the version on main, also makes it the latest release, which
# install.sh downloads, and points the packages at it. Runs on a checkout of main.
set -euo pipefail

tag=${1:?usage: publish.sh <tag> <directory>}
dist=${2:?usage: publish.sh <tag> <directory>}

gh release upload "$tag" "$dist"/silmaril-*.tar.gz "$dist/SHA256SUMS" --clobber

if [ "v$(packaging/version.sh)" != "$tag" ]; then
  echo "$tag is not the version on main, the packages stay as they are"
  exit 0
fi

# release-please creates a pre-release, so that "latest" never points at a release without its archives.
gh release edit "$tag" --prerelease=false --latest

tooling/ci/update-packages.sh "$tag" "$dist/SHA256SUMS"
if git diff --quiet; then exit 0; fi

git config user.name "github-actions[bot]"
git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git add Formula/silmaril.rb packaging/aur/silmaril-bin/PKGBUILD packaging/aur/silmaril-bin/.SRCINFO
git commit -m "chore(packaging): point the packages at ${tag#v}"
git push origin HEAD:refs/heads/main
