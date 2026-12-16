#!/usr/bin/env bash
# Build and exercise the package in a disposable container for the target OS.
set -euo pipefail
cat /etc/os-release
export PATH=/opt/rust/bin:$PATH
version=$(awk -F'"' '/^version =/{print $2; exit}' Cargo.toml)
if command -v apt-get >/dev/null; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update
    apt-get install --no-install-recommends -y gcc g++ libc6-dev python3 pkg-config make
else
    dnf -y install gcc gcc-c++ python3 rpm-build pkgconf-pkg-config make
fi
rustc --version
cargo build --release --offline --locked
cargo test --release --offline --locked --tests
mkdir -p dist
work=$(mktemp -d)
root="$work/root"
install -Dm755 target/release/bitraster "$root/usr/lib/bitraster/bitraster"
cp -r samples "$root/usr/lib/bitraster/"
install -d "$root/usr/bin" "$root/usr/share/"{licenses/bitraster,applications,icons/hicolor/256x256/apps}
ln -s ../lib/bitraster/bitraster "$root/usr/bin/bitraster"
cp LICENSE assets/OFL.txt "$root/usr/share/licenses/bitraster/"
cp packaging/io.github.xueweiwujxw.BitRaster.desktop "$root/usr/share/applications/"
python3 scripts/icon.py 256 "$root/usr/share/icons/hicolor/256x256/apps/bitraster.png"
if command -v apt-get >/dev/null; then
    mkdir -p "$root/DEBIAN"
    cat > "$root/DEBIAN/control" <<CONTROL
Package: bitraster
Version: $version-1
Architecture: amd64
Section: utils
Priority: optional
Maintainer: BitRaster contributors <xueweiwujxw@users.noreply.github.com>
Homepage: https://github.com/xueweiwujxw/BitRaster
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= $(objdump -T target/release/bitraster | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1 | cut -d_ -f2)), libgcc-s1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libgl1, libgl1-mesa-dri, libglx-mesa0, libegl1, libegl-mesa0, libwayland-client0, libwayland-cursor0, libwayland-egl1
Description: Desktop bitstream viewer and frame analyzer
 Explore binary captures, search bit sequences and inspect field trends.
CONTROL
    dpkg-deb --root-owner-group --build "$root" "dist/bitraster_${version}-1_${DISTRO}_amd64.deb"
    dpkg-deb --info dist/*.deb
    apt-get install --no-install-recommends -y ./dist/*.deb
else
    rpmbuild -bb --define "_topdir $work/build" --define "stage $root" \
        --define "app_version $version" packaging/bitraster.spec
    cp "$work"/build/RPMS/x86_64/*.rpm "dist/bitraster-$version-1.$DISTRO.x86_64.rpm"
    rpm -qip dist/*.rpm
    dnf -y install ./dist/*.rpm
fi
test -x /usr/bin/bitraster
test -s /usr/share/applications/io.github.xueweiwujxw.BitRaster.desktop
export XDG_RUNTIME_DIR="$work/run" LIBGL_ALWAYS_SOFTWARE=1
mkdir -m700 "$XDG_RUNTIME_DIR"
(cd /tmp && timeout 90s /usr/bin/bitraster --smoke-test)
mkdir -p "$HOME/.config/bitraster"
marker=$(mktemp "$HOME/.config/bitraster/preserve.XXXXXX")
if command -v apt-get >/dev/null; then
    apt-get -y remove bitraster
else
    rpm -e bitraster
fi
test ! -L /usr/bin/bitraster
test ! -e /usr/lib/bitraster/bitraster
test -f "$marker"
rm "$marker"
echo "Uninstalled, preferences retained"
ls -lh dist
