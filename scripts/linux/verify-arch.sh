#!/usr/bin/env bash
# Verify a built Wren Arch Linux .pkg.tar.zst before it is uploaded to a release.
#
#   scripts/linux/verify-arch.sh target/dist/wren-0.1.0-1-x86_64.pkg.tar.zst 0.1.0 [--clean-install]
#
# Always: .PKGINFO fields (pkgname, arch, pkgver, declared Arch depends), the
# expected payload paths and executable mode on usr/bin/wren, and
# desktop-file-validate on usr/share/applications/wren.desktop when installed.
#
# --clean-install also installs the package with `pacman -U --noconfirm` into a
# fresh archlinux:latest container on x86_64 hosts and checks that every library
# the binary dlopens resolves there (Docker Hub's official archlinux:latest
# image is x86_64-only, so non-x86_64 hosts skip the container leg after the
# payload and metadata checks pass).
set -euo pipefail

die() { echo "error: $*" >&2; exit 1; }

[ "$#" -ge 2 ] || die "usage: $0 <wren-*.pkg.tar.zst> <release-version> [--clean-install]"
PKG="$1"
RELEASE_VERSION="$2"
CLEAN_INSTALL="${3:-}"
[ -z "${CLEAN_INSTALL}" ] || [ "${CLEAN_INSTALL}" = "--clean-install" ] || die "unknown option: ${CLEAN_INSTALL}"
[ -f "${PKG}" ] || die "${PKG} not found"

case "$(basename "${PKG}")" in
  wren-*-1-x86_64.pkg.tar.zst)  WANT_ARCH=x86_64 ;;
  wren-*-1-aarch64.pkg.tar.zst) WANT_ARCH=aarch64 ;;
  *) die "$(basename "${PKG}") is not named wren-<version>-1-<x86_64|aarch64>.pkg.tar.zst" ;;
esac

# nfpm's archlinux packager strips prerelease suffixes from .PKGINFO's pkgver
# when no epoch is set (0.1.0-rc1 -> pkgver = 0.1.0-1).
WANT_PKGVER="${RELEASE_VERSION%%-*}-1"

if command -v bsdtar >/dev/null 2>&1; then
  pkginfo="$(bsdtar -xOf "${PKG}" .PKGINFO)"
  mtree="$(bsdtar -xOf "${PKG}" .MTREE | gzip -dc)"
  file_list="$(bsdtar -tf "${PKG}")"
  verbose_list="$(bsdtar -tvf "${PKG}")"
else
  pkginfo="$(tar --zstd -xOf "${PKG}" .PKGINFO)"
  mtree="$(tar --zstd -xOf "${PKG}" .MTREE | gzip -dc)"
  file_list="$(tar --zstd -tf "${PKG}")"
  verbose_list="$(tar --zstd -tvf "${PKG}")"
fi

# Guard against nfpm `type: tree` leaking Go's fs.ModeDir bit (mode=20000000755)
# into .MTREE, which causes pacman to warn on every directory during install.
if grep -E 'mode=[0-9]{5,}' <<<"${mtree}" >/dev/null; then
  echo "error: .MTREE contains bogus directory/file mode bits:" >&2
  grep -E 'mode=[0-9]{5,}' <<<"${mtree}" >&2
  exit 1
fi

grep -qx 'pkgname = wren' <<<"${pkginfo}" || die ".PKGINFO missing 'pkgname = wren'"
grep -qx "pkgver = ${WANT_PKGVER}" <<<"${pkginfo}" || die ".PKGINFO pkgver mismatch (want '${WANT_PKGVER}')"
grep -qx "arch = ${WANT_ARCH}" <<<"${pkginfo}" || die ".PKGINFO arch mismatch (want '${WANT_ARCH}')"

for dep in glibc gcc-libs libxkbcommon libxkbcommon-x11 wayland libx11 libxcb libxcursor libxi libglvnd; do
  grep -qx "depend = ${dep}" <<<"${pkginfo}" || die ".PKGINFO missing 'depend = ${dep}'"
done
echo "OK: wren ${WANT_PKGVER} ${WANT_ARCH}"

expect=(
  usr/bin/wren
  usr/share/applications/wren.desktop
  usr/share/icons/hicolor/scalable/apps/wren.svg
  usr/share/doc/wren/copyright
  usr/share/doc/wren/LICENSE
  usr/share/doc/wren/THIRD_PARTY_NOTICES.txt
  usr/share/doc/wren/DEPENDENCY_NOTICES.txt
  usr/share/doc/wren/third_party/inter/LICENSE.txt
  usr/share/doc/wren/third_party/jetbrains-mono/OFL.txt
)
for size in 16 24 32 48 64 128 256 512; do
  expect+=("usr/share/icons/hicolor/${size}x${size}/apps/wren.png")
done
for path in "${expect[@]}"; do
  grep -qx "${path}" <<<"${file_list}" || die "${path} is missing from the package"
done
awk '$NF == "usr/bin/wren" && $1 == "-rwxr-xr-x" { found = 1 } END { exit !found }' \
  <<<"${verbose_list}" || die "usr/bin/wren is not a 0755 file"
if awk '!/^(\.PKGINFO|\.MTREE|\.BUILDINFO|usr\/)/ { bad = 1 } END { exit !bad }' <<<"${file_list}"; then
  die "the package installs outside /usr"
fi
echo "OK: payload (${#expect[@]} expected paths)"

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT
if command -v bsdtar >/dev/null 2>&1; then
  bsdtar -xf "${PKG}" -C "${WORK}" usr/share/applications/wren.desktop
else
  tar --zstd -xf "${PKG}" -C "${WORK}" usr/share/applications/wren.desktop
fi
grep -qx 'Exec=wren' "${WORK}/usr/share/applications/wren.desktop" || die "desktop entry lacks Exec=wren"
grep -qx 'Icon=wren' "${WORK}/usr/share/applications/wren.desktop" || die "desktop entry lacks Icon=wren"
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "${WORK}/usr/share/applications/wren.desktop"
  echo "OK: desktop-file-validate"
else
  echo "note: desktop-file-validate not installed; skipped"
fi

if [ "${CLEAN_INSTALL}" = "--clean-install" ]; then
  host_arch="$(uname -m)"
  if [ "${host_arch}" != "x86_64" ]; then
    echo "note: skipping archlinux:latest container check on ${host_arch} (official image is x86_64-only)"
    exit 0
  fi
  command -v docker >/dev/null 2>&1 || die "--clean-install needs docker"
  cp "${PKG}" "${WORK}/wren.pkg.tar.zst"
  # The sonames the release binary dlopens (winit, wgpu, xkbcommon-dl). Keep in
  # step with packaging/nfpm.yaml's overrides.archlinux.depends.
  sonames="libxkbcommon.so.0 libxkbcommon-x11.so.0 libwayland-client.so.0 libwayland-egl.so.1 libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 libEGL.so.1"
  docker run --rm -e SONAMES="${sonames}" \
    -v "${WORK}/wren.pkg.tar.zst:/tmp/wren.pkg.tar.zst:ro" archlinux:latest bash -euo pipefail -c '
      pacman -Sy --noconfirm >/dev/null
      rc=0
      install_out="$(pacman -U --noconfirm /tmp/wren.pkg.tar.zst 2>&1)" || rc=$?
      if [ "${rc}" -ne 0 ]; then
        echo "${install_out}" >&2
        exit "${rc}"
      fi
      if grep -q "warning: directory permissions differ" <<<"${install_out}"; then
        echo "${install_out}" >&2
        echo "error: pacman reported directory permission warnings during install" >&2
        exit 1
      fi
      pacman -Q wren >/dev/null
      test -x /usr/bin/wren
      cache="$(ldconfig -p)"
      missing=""
      for so in ${SONAMES}; do
        grep -q "^[[:space:]]*${so} " <<<"${cache}" || missing="${missing} ${so}"
      done
      if [ -n "${missing}" ]; then
        echo "error: not resolvable after clean pacman -U install:${missing}" >&2
        exit 1
      fi
      ldd /usr/bin/wren | grep -q "not found" && { ldd /usr/bin/wren; exit 1; }
      echo "OK: clean archlinux:latest install resolves every dlopened library"
    '
fi
