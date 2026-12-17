#!/usr/bin/env bash
set -euo pipefail
expected="v$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')"
[[ "$TAG" == "$expected" ]] || { echo "Version mismatch: $TAG vs $expected"; exit 1; }
cd packages
shopt -s nullglob
version=${TAG#v}
packages=("BitRaster-$version-windows-x64-setup.exe" "BitRaster-$version-windows-arm64-setup.exe"
          "BitRaster-$version-macos-arm64.dmg" "BitRaster-$version-macos-x86_64.dmg")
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
# Read the per-build verification results, even if settings changed since the build.
gh api "repos/$GH_REPO/actions/runs/$BUILD/jobs" --paginate \
    --jq '.jobs[] | .steps[]? | select(.name == "Verify notarized DMG" and .conclusion == "success") | .name' > notarized.txt
case $(wc -l < notarized.txt) in
    0) mac_status="macOS 应用仅有临时签名，DMG 未经公证。" ;;
    2) mac_status="macOS 应用和 DMG 已使用 Developer ID 签名，DMG 已公证。" ;;
    *) echo 'Inconsistent signing results across macOS architectures'; exit 1 ;;
esac
changes=""
if [[ $version == 0.3.3 ]]; then
    changes="修复低倍率位图选区遮挡、二进制选区偏移和中英文对齐。误码率分析会在结果区显示失败原因、未比较的位数和首个错误位置。

"
fi
gh release create "$TAG" --target "$GITHUB_SHA" --title "BitRaster $TAG" \
    --notes "${changes}macOS 请打开对应芯片的 DMG，将 BitRaster 拖入 Applications。$mac_status Windows 安装程序未签名。Ubuntu 使用 DEB，Fedora 和 Rocky Linux 使用对应版本的 RPM。

[安装说明]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/README.md) · [界面图册]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/docs/gallery.md) · [构建验证]($GITHUB_SERVER_URL/$GH_REPO/actions/runs/$BUILD)" \
    "${packages[@]}" SHA256SUMS
