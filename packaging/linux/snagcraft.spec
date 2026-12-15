Name:           snagcraft
Version:        %{version}
Release:        1%{?dist}
Summary:        Snagit-style screenshot and annotation editor
License:        MIT
URL:            https://github.com/scorpionlegend/snagcraft
Source0:        snagcraft-%{version}.tar.gz
BuildArch:      x86_64
Requires:       libxcb, libX11, libwayland-client, libgbm, mesa-libGL, alsa-lib

%description
SnagCraft is a screenshot and annotation editor for Linux: capture a region,
full screen, window or scrolling area; annotate with arrows, callouts, steps
and stamps; record to GIF or MP4; OCR and smart-redact; organize captures in a
library; and export to PNG, JPG, PDF, SNAGX and more.

%prep
%setup -q -n snagcraft-%{version}

%build
# Binary is built by CI beforehand and shipped in the tarball.

%install
install -Dm755 snagcraft %{buildroot}%{_bindir}/snagcraft
install -Dm644 com.scorpionlegend.snagcraft.desktop %{buildroot}%{_datadir}/applications/com.scorpionlegend.snagcraft.desktop
install -Dm644 com.scorpionlegend.snagcraft.png %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/com.scorpionlegend.snagcraft.png

%files
%license LICENSE
%{_bindir}/snagcraft
%{_datadir}/applications/com.scorpionlegend.snagcraft.desktop
%{_datadir}/icons/hicolor/512x512/apps/com.scorpionlegend.snagcraft.png

%changelog
* Mon Dec 14 2026 SnagCraft Contributors <13607758+scorpionlegend@users.noreply.github.com> - 0.1.1-1
- Initial RPM packaging with .deb and .flatpak siblings
