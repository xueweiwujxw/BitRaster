#!/usr/bin/env bash
set -euo pipefail
expected="v$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')"
[[ "$TAG" == "$expected" ]] || { echo "Version mismatch: $TAG vs $expected"; exit 1; }
cd packages
shopt -s nullglob
version=${TAG#v}
packages=("BitRaster-$version-windows-x64-setup.exe" "BitRaster-$version-windows-arm64-setup.exe"
          "BitRaster-$version-macos-arm64.pkg" "BitRaster-$version-macos-x86_64.pkg")
for os in 22.04 24.04 26.04 26.10; do packages+=("bitraster_${version}-1_ubuntu-${os}_amd64.deb"); done
for os in fedora-44 fedora-45 rocky-8 rocky-9 rocky-10; do packages+=("bitraster-${version}-1.${os}.x86_64.rpm"); done
for f in "${packages[@]}"; do
    test -s "$f" || { echo "Missing installer: $f"; exit 1; }
    file "$f"
done
sha256sum "${packages[@]}" > SHA256SUMS
# All release assets must be the exact bytes produced by the tested jobs.
gh api "repos/$GH_REPO/actions/runs/$BUILD/artifacts" --paginate \
    --jq '.artifacts[] | select(.expired == false) | [.digest, .name] | @tsv' > build-digests.tsv
while read -r hash filename; do
    grep -Fxq "$(printf 'sha256:%s\t%s' "$hash" "$filename")" build-digests.tsv || {
        echo "Unverified artifact: $filename"
        exit 1
    }
done < SHA256SUMS
gh release create "$TAG" --target "$GITHUB_SHA" --title "BitRaster $TAG" \
    --notes "Windows 请下载 setup.exe，macOS 选择对应芯片的 PKG，Ubuntu 使用 DEB，Fedora 和 Rocky Linux 使用对应版本的 RPM。安装后在帮助菜单打开遥测示例。Windows 安装程序未签名，macOS 安装包未经开发者签名或公证。

All desktops share a Rust and egui interface. Install the package for your OS and CPU. Windows installers are unsigned. macOS packages are unsigned and have not been notarized. [Install guide]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/README.md) · [Verified build]($GITHUB_SERVER_URL/$GH_REPO/actions/runs/$BUILD)" \
    "${packages[@]}" SHA256SUMS
