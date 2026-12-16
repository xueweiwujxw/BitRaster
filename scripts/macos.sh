#!/usr/bin/env bash
set -euo pipefail
version=$(awk -F'"' '/^version =/{print $2; exit}' Cargo.toml)
arch=$(uname -m)
out="dist/BitRaster-$version-macos-$arch.pkg"
app=BitRaster.app
receipt=io.github.xueweiwujxw.bitraster
if [[ ${1:-} != verify ]]; then
    work=$(mktemp -d)
    bundle="$work/root/Applications/$app"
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
    codesign --force --sign - "$bundle"
    pkgbuild --analyze --root "$work/root" "$work/components.plist"
    /usr/libexec/PlistBuddy -c 'Set :0:BundleIsRelocatable false' "$work/components.plist"
    pkgbuild --root "$work/root" --identifier "$receipt" --version "$version" \
        --component-plist "$work/components.plist" --install-location / "$work/component.pkg"
    cat > "$work/distribution.xml" <<XML
<installer-gui-script minSpecVersion="2">
<title>BitRaster $version</title>
<options customize="never" hostArchitectures="$arch"/>
<allowed-os-versions><os-version min="15.0"/></allowed-os-versions>
<choices-outline><line choice="bitraster"/></choices-outline>
<choice id="bitraster" visible="false"><pkg-ref id="$receipt"/></choice>
<pkg-ref id="$receipt" version="$version">component.pkg</pkg-ref>
</installer-gui-script>
XML
    productbuild --distribution "$work/distribution.xml" --package-path "$work" "$out"
fi
sudo installer -pkg "$out" -target /
pkgutil --pkg-info "$receipt"
codesign --verify --strict "/Applications/$app"
(cd /tmp && "/Applications/$app/Contents/MacOS/BitRaster" --smoke-test)
echo "Installed GUI passed on $(sw_vers -productVersion) $arch"
if [[ ${GITHUB_ACTIONS:-} == true ]]; then
    mkdir -p "$HOME/.config/bitraster"
    marker=$(mktemp "$HOME/.config/bitraster/check.XXXXXX")
    sudo mv "/Applications/$app" "$RUNNER_TEMP/uninstalled-$app"
    sudo pkgutil --forget "$receipt"
    test ! -e "/Applications/$app" && test -e "$marker"
    rm "$marker"
fi
