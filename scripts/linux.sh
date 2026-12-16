#!/usr/bin/env bash
# Run inside a disposable distro image with the Rust sysroot mounted read-only.
set -euo pipefail
cat /etc/os-release
if command -v apt-get >/dev/null; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update
  apt-get install --no-install-recommends -y gcc libc6-dev python3 python3-tk fonts-dejavu-core tar gzip
else
  dnf -y install gcc python3 python3-tkinter dejavu-sans-fonts dejavu-sans-mono-fonts tar gzip
fi
export PATH=/opt/rust/bin:$PATH
rustc --version
python3 -I -c "import tkinter; print(tkinter.TkVersion)"
cargo test --offline --locked --tests
cargo build --offline --locked --release
target/release/bitraster --smoke-test
mkdir BitRaster
cp -r target/release/bitraster samples LICENSE README.md BitRaster/
tar -czf "BitRaster-$DISTRO-x64.tar.gz" BitRaster
