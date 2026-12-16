%global debug_package %{nil}
Name: bitraster
Version: %{app_version}
Release: 1%{?dist}
Summary: Desktop bitstream viewer and frame analyzer
License: MIT AND OFL-1.1
URL: https://github.com/xueweiwujxw/BitRaster
Requires: libX11.so.6()(64bit), libX11-xcb.so.1()(64bit), libXcursor.so.1()(64bit)
Requires: libXi.so.6()(64bit), libXrandr.so.2()(64bit), libxkbcommon.so.0()(64bit)
Requires: libxkbcommon-x11.so.0()(64bit), libGL.so.1()(64bit), libEGL.so.1()(64bit)
Requires: libwayland-client.so.0()(64bit), libwayland-cursor.so.0()(64bit), libwayland-egl.so.1()(64bit)
Requires: libEGL_mesa.so.0()(64bit), libGLX_mesa.so.0()(64bit), mesa-dri-drivers

%description
Explore binary captures, search bit sequences and inspect field trends.

%install
mkdir -p %{buildroot}
cp -a %{stage}/usr %{buildroot}/

%files
/usr/bin/bitraster
/usr/lib/bitraster
/usr/share/applications/io.github.xueweiwujxw.BitRaster.desktop
/usr/share/icons/hicolor/256x256/apps/bitraster.png
/usr/share/licenses/bitraster
