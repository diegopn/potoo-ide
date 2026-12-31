%global debug_package %{nil}
%{!?potoo_repository:%global potoo_repository 0}

Name:           potoo-ide
Version:        %{potoo_version}
Release:        1%{?dist}
Summary:        Programming and pseudocode IDE for learning algorithms
License:        GPL-3.0-or-later
URL:            https://diegopn.github.io/potoo-site/
Requires:       gtk4 >= 4.20
Requires:       gtksourceview5
Requires:       fontconfig
Requires:       gstreamer1-plugins-base
Requires:       gstreamer1-plugins-good

%description
# BEGIN APPSTREAM DESCRIPTION
Potoo IDE is a desktop programming environment for students and teachers learning algorithms, pseudocode and introductory programming. Write and run programs, inspect their output and use contextual explanations while working through exercises.

What you can do

- Create a project by choosing a language profile, then organize its source files.
- Write code with syntax highlighting and use completion where the profile supports it.
- Run programs in the workspace and read diagnostics and learning guidance alongside the code.
- Step through execution and inspect values in profiles that support debugging.
- Explore visual exercises with the AP CSP robot simulator, AlgoBox plots or supported Potigol graphics.

Profiles include Portugol Studio 2.0, VisuAlg, G-Portugol, Portugol Mapler, Calango, Potigol, PSeInt, SL/SLE, AP CSP pseudocode, Glossa, Cambridge pseudocode, AlgoBox and LSE. AP CSP and Cambridge are educational pseudocode notations.

The interface is available in English, Brazilian Portuguese, Spanish, French, Russian, Arabic, German and Greek. Potoo IDE is distributed under GPL-3.0-or-later.
# END APPSTREAM DESCRIPTION

%prep

%build

%install
mkdir -p %{buildroot}
cp -a %{potoo_stage}/. %{buildroot}/

%files
%{_bindir}/potoo-ide
%{_datadir}/applications/io.github.diegopn.potooide.desktop
%{_datadir}/metainfo/io.github.diegopn.potooide.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/io.github.diegopn.potooide.svg
%{_datadir}/icons/hicolor/scalable/actions/potoo-*.svg
%{_datadir}/potoo-ide/
%{_datadir}/licenses/potoo-ide/
%if %{potoo_repository}
%config(noreplace) /etc/yum.repos.d/potoo-ide.repo
/etc/pki/rpm-gpg/RPM-GPG-KEY-potoo-ide
%endif
