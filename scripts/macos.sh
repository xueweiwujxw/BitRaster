#!/usr/bin/env bash
set -euo pipefail
bundle=BitRaster.app/Contents
mkdir -p "$bundle/MacOS"
cp target/release/bitraster "$bundle/MacOS/"
cp -R samples "$bundle/MacOS/"
cp LICENSE README.md "$bundle/"
cat > "$bundle/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.xueweiwujxw.bitraster</string>
<key>CFBundleExecutable</key><string>BitRaster-launch</string>
<key>CFBundleName</key><string>BitRaster</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
cat > "$bundle/MacOS/BitRaster-launch" <<'LAUNCH'
#!/bin/bash
cd "$(dirname "$0")" || exit 1
for py in "${BITRASTER_PYTHON:-}" /Library/Frameworks/Python.framework/Versions/Current/bin/python3 /opt/homebrew/bin/python3 /usr/local/bin/python3 /usr/bin/python3; do
  if [ -x "$py" ] && "$py" -I -c 'import tkinter' 2>/dev/null; then
    export BITRASTER_PYTHON="$py"
    exec ./bitraster "$@"
  fi
done
if [ "${1:-}" != "--smoke-test" ]; then
  osascript -e 'display alert "BitRaster needs Python 3 with Tk" message "Install the Python 3 package from python.org, then open BitRaster again."'
fi
exit 1
LAUNCH
chmod +x "$bundle/MacOS/BitRaster-launch"
plutil -lint "$bundle/Info.plist"
"$bundle/MacOS/BitRaster-launch" --smoke-test
ditto -c -k --keepParent BitRaster.app "BitRaster-$1-$(uname -m).zip"
