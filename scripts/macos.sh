#!/usr/bin/env bash
set -euo pipefail
version=$(awk -F'"' '/^version =/{print $2; exit}' Cargo.toml)
arch=$(uname -m)
out="$PWD/dist/BitRaster-$version-macos-$arch.dmg"
app=BitRaster.app
receipt=io.github.xueweiwujxw.bitraster
work=$(mktemp -d)
mnt="$work/mnt"
kc="$work/signing.keychain-db"
cleanup() {
    if [[ -e "$kc" ]]; then security delete-keychain "$kc" || true; fi
    if [[ -L "$mnt/Applications" || -d "$mnt/$app" ]]; then
        hdiutil detach "$mnt" || return 1
    fi
    rm -rf "$work"
}
trap cleanup EXIT
if [[ ${1:-} != verify ]]; then
    bundle="$work/root/$app"
    mkdir -p "$bundle/Contents/"{MacOS,Resources} "$work/icon.iconset" dist
    cp target/release/bitraster "$bundle/Contents/MacOS/BitRaster"
    cp -R samples LICENSE README.md assets/OFL.txt "$bundle/Contents/Resources/"
    for n in 16 32 128 256 512; do
        python3 scripts/icon.py "$n" "$work/icon.iconset/icon_${n}x${n}.png"
        python3 scripts/icon.py "$((n*2))" "$work/icon.iconset/icon_${n}x${n}@2x.png"
    done
    iconutil -c icns "$work/icon.iconset" -o "$bundle/Contents/Resources/BitRaster.icns"
    cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$receipt</string>
<key>CFBundleExecutable</key><string>BitRaster</string>
<key>CFBundleName</key><string>BitRaster</string>
<key>CFBundleIconFile</key><string>BitRaster.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
    plutil -lint "$bundle/Contents/Info.plist"
    ln -s /Applications "$work/root/Applications"
    mode=${MACOS_SIGNING:-adhoc}
    case "$mode" in
        developer-id)
            : "${MACOS_CERTIFICATE_P12:?Missing Developer ID certificate}"
            : "${MACOS_CERTIFICATE_PASSWORD:?Missing certificate password}"
            : "${APPLE_API_KEY_P8:?Missing App Store Connect key}"
            : "${APPLE_API_KEY_ID:?Missing key ID}" "${APPLE_API_ISSUER_ID:?Missing issuer ID}"
            pass=$(openssl rand -hex 24)
            security create-keychain -p "$pass" "$kc"
            security set-keychain-settings -lut 1800 "$kc"
            security unlock-keychain -p "$pass" "$kc"
            printf '%s' "$MACOS_CERTIFICATE_P12" | /usr/bin/base64 -D > "$work/identity.p12"
            printf '%s' "$APPLE_API_KEY_P8" | /usr/bin/base64 -D > "$work/auth.p8"
            security import "$work/identity.p12" -k "$kc" -P "$MACOS_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
            security set-key-partition-list -S apple-tool:,apple: -s -k "$pass" "$kc" >/dev/null
            rm "$work/identity.p12"
            unset pass MACOS_CERTIFICATE_P12 MACOS_CERTIFICATE_PASSWORD APPLE_API_KEY_P8
            identity=$(security find-identity -v -p codesigning "$kc" | awk '/Developer ID Application:/ {print $2}')
            [[ $identity =~ ^[0-9A-Fa-f]{40}$ ]] || { echo 'Expected one Developer ID Application identity'; exit 1; }
            codesign --force --options runtime --timestamp --keychain "$kc" --sign "$identity" "$bundle"
            ;;
        adhoc)
            echo "Ad hoc signatures for app and DMG. This DMG is not notarized."
            codesign --force --sign - "$bundle"
            ;;
        *) echo 'Unknown MACOS_SIGNING mode'; exit 1 ;;
    esac
    codesign --verify --strict "$bundle"
    hdiutil create -ov -volname BitRaster -srcfolder "$work/root" -fs HFS+ -format UDZO "$out"
    if [[ $mode == developer-id ]]; then
        codesign --timestamp --identifier "$receipt.dmg" --keychain "$kc" --sign "$identity" "$out"
        security delete-keychain "$kc"
        codesign --verify --strict "$out"
        xcrun notarytool submit "$out" --key "$work/auth.p8" --key-id "$APPLE_API_KEY_ID" \
            --issuer "$APPLE_API_ISSUER_ID" --wait --timeout 20m --output-format json > "$work/result.json"
        rm "$work/auth.p8"
        unset APPLE_API_KEY_ID APPLE_API_ISSUER_ID
        status=$(plutil -extract status raw -o - "$work/result.json")
        [[ "$status" == Accepted ]] || { echo "Notarization failed: $status"; exit 1; }
        xcrun stapler staple "$out"
        xcrun stapler validate "$out"
        spctl --assess --type open --context context:primary-signature "$out"
        if [[ -n ${GITHUB_OUTPUT:-} ]]; then echo "notarized=true" >> "$GITHUB_OUTPUT"; fi
    else
        codesign --force --sign - --identifier "$receipt.dmg" "$out"
    fi
fi

# Verify the shipped image on every target. Copy out of the mounted volume
# and launch after ejecting to catch references back into the disk image.
codesign --verify --strict --verbose=2 "$out"
codesign --display --verbose=2 "$out"
hdiutil verify "$out"
mkdir -p "$mnt" "$work/Applications" "$work/profile/bitraster"
hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$out"
test "$(readlink "$mnt/Applications")" = /Applications
test -d "$mnt/$app"
test ! -L "$mnt/$app"
installed="$work/Applications/$app"
ditto "$mnt/$app" "$installed"
hdiutil detach "$mnt"
exe="$installed/Contents/MacOS/BitRaster"
lipo "$exe" -verify_arch "$arch"
codesign --verify --strict --verbose=2 "$installed"
codesign --display --verbose=2 "$installed"
test "$(plutil -extract CFBundleShortVersionString raw -o - "$installed/Contents/Info.plist")" = "$version"
touch "$work/profile/bitraster/keep"
(cd /tmp && XDG_CONFIG_HOME="$work/profile" "$exe" --smoke-test)
rm -rf "$installed"
test ! -e "$installed"
test -e "$work/profile/bitraster/keep"
echo "Mounted, copied, launched and removed BitRaster on $(sw_vers -productVersion) $arch"
