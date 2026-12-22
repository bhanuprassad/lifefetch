# Spec for building lifefetch from the GitHub release tarball (Fedora COPR / mock).
# lifefetch has no crate dependencies (pure Rust std), so the build is fully offline.

# The release profile in Cargo.toml sets strip = true, so there is no debug info to split out.
%global debug_package %{nil}

Name:           lifefetch
Version:        0.2.6
Release:        1%{?dist}
Summary:        Terminal HUD for hardware era, gaming and local LLM fit

License:        MIT
URL:            https://github.com/bhanuprassad/lifefetch
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz#/%{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
Recommends:     pciutils

%description
lifefetch is a fast, zero-dependency, gaming-HUD and neofetch-style CLI that
reports hardware era and battery wear and estimates gaming capability
and local LLM memory requirements. It reads
hardware details directly from the kernel and DMI and needs no root access.

%prep
%autosetup -n %{name}-%{version}

%build
cargo build --release --locked --offline

%check
cargo test --release --locked --offline

%install
install -Dpm 0755 target/release/%{name} %{buildroot}%{_bindir}/%{name}

%files
%license LICENSE
%doc README.md
%{_bindir}/%{name}

%changelog
* Mon Dec 21 2026 Bhanu Pilleti <bhanuprassad@users.noreply.github.com> - 0.2.6-1
- Add bandwidth-based tokens/sec estimates, MoE model support and updatable catalog
- Add --models/--update-models flags and make --context enable --caps

* Sat Dec 12 2026 Bhanu Pilleti <bhanuprassad@users.noreply.github.com> - 0.2.5-1
- Fix unified memory, gaming scores, battery estimates and chassis detection
- Show platform date confidence and allow a custom Apple Silicon memory budget

* Fri Dec 11 2026 Bhanu Pilleti <bhanuprassad@users.noreply.github.com> - 0.2.4-1
- Reframe hardware era & lifecycle (Prime/Mature/Late Cycle/Veteran), 9y desktop window, separate physical wear, and add --roast flag

* Thu Dec 10 2026 Bhanu Pilleti <bhanuprassad@users.noreply.github.com> - 0.2.3-1
- Add per-card multi-GPU detection, grouped GPU display, and pooled-VRAM LLM fit

* Thu Dec 10 2026 Bhanu Pilleti <bhanuprassad@users.noreply.github.com> - 0.2.2-1
- Add .deb/.rpm packaging metadata, release workflow, and bump to 0.2.2

* Thu Dec 10 2026 Bhanu Pilleti <bhanuprassad@users.noreply.github.com> - 0.2.1-1
- Initial RPM packaging for COPR (built from the v0.2.1 release tarball)
