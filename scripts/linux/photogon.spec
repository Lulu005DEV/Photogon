# Packs the finished program; nothing is compiled here.
Name:           photogon
Version:        @VERSION@
Release:        1
Summary:        Edit pictures with layers, masks and adjustments
License:        GPL-3.0-only
URL:            https://github.com/Lulu005DEV/Photogon
# Loaded while it runs, so rpm cannot find these by itself.
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libXcursor.so.1()(64bit)
Requires:       libXi.so.6()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libxkbcommon-x11.so.0()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libEGL.so.1()(64bit)
Recommends:     libvulkan.so.1()(64bit)
Recommends:     xdg-desktop-portal
Recommends:     curl
Suggests:       libheif-tools

%define _build_id_links none
%define __strip /bin/true
%define _binary_payload w19.zstdio

%description
Photogon is a free image editor with layers, masks, adjustment layers, layer
styles, smart objects, brushes, text and shapes. It opens and saves PSD files,
develops raw photos and works at 8, 16 and 32 bits. Everything runs on your own
computer, without an account.

%install
cp -a @TREE@/. %{buildroot}/

%files
/usr/bin/photogon
/usr/share/applications/photogon.desktop
/usr/share/icons/hicolor/*/apps/photogon.*
/usr/share/metainfo/org.photogon.editor.metainfo.xml
/usr/share/mime/packages/photogon.xml
/usr/share/doc/photogon
