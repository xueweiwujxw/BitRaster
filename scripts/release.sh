#!/usr/bin/env bash
set -euo pipefail
expected="v$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')"
[[ "$TAG" == "$expected" ]] || { echo "Version mismatch: $TAG vs $expected"; exit 1; }
bash scripts/verify-provenance.sh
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
sha256sum "${packages[@]}" BitRaster-provenance.jsonl > SHA256SUMS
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
    0) mac_status="macOS 应用和 DMG 均已临时签名，未经公证。" ;;
    2) mac_status="macOS 应用和 DMG 已使用 Developer ID 签名，DMG 已公证。" ;;
    *) echo 'Inconsistent signing results across macOS architectures'; exit 1 ;;
esac
changes=""
if [[ $version == 0.4.0 ]]; then
    changes="## 协议模板与自定义误码率

- 从选区定义协议字段，支持变长帧、条件字段、计数器和自定义 CRC。可导入、导出 TOML 模板。
- 用 TX 文件、循环码型或 PRBS 比较指定字段。可分别配置采样参数，选择每帧复位、仅有效字段连续或整帧连续。
- 查看 BER、FER、分段、逐列、突发和锁定状态，点击错误位置跳回原始位图。

打开「帮助 → 打开协议与误码示例」，点击「运行比较」。示例中应有 65 / 237,568 个错误位、5 / 256 个错误帧。自定义模式按阈值判断锁定状态，发生位滑移时需另行对齐。

[协议与比较说明]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/docs/protocol.md) · [示例模板]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/samples/payload.toml)

## 安装和验证

"
fi
gh release create "$TAG" --target "$GITHUB_SHA" --title "BitRaster $TAG" \
    --notes "${changes}macOS 请打开对应芯片的 DMG，将 BitRaster 拖入 Applications。$mac_status Windows 应用、安装和卸载程序使用临时自签名证书，系统可能提示未知发布者。Ubuntu 使用 DEB，Fedora 和 Rocky Linux 使用对应版本的 RPM。

所有安装包均可通过 GitHub Actions 签名验证来源。[验证说明]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/docs/signing.md)

[安装说明]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/README.md) · [界面图册]($GITHUB_SERVER_URL/$GH_REPO/blob/$GITHUB_SHA/docs/gallery.md) · [构建验证]($GITHUB_SERVER_URL/$GH_REPO/actions/runs/$BUILD)" \
    "${packages[@]}" SHA256SUMS BitRaster-provenance.jsonl
