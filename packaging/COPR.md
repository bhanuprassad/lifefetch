# Publishing lifefetch on Fedora COPR

COPR (https://copr.fedorainfracloud.org) is Fedora's community build service. It builds RPMs from
`packaging/rpm/lifefetch.spec` and hosts a `dnf` repository, so users can run
`sudo dnf copr enable bhanuprassad/lifefetch` and get updates. You control it; there is no review gate.
This is also a good step toward an official Fedora package later.

## One-time setup

1. **Create a Fedora Account (FAS).** Go to https://accounts.fedoraproject.org and sign up. Verify the email.
   Accept the Fedora Project Contributor Agreement (FPCA) when asked (needed for COPR).
2. **Log in to COPR** at https://copr.fedorainfracloud.org using "Log in" (Fedora Account). Your COPR username is your FAS username
   (the project will be `<fas-username>/lifefetch`). The `dnf copr enable bhanuprassad/lifefetch` command in the README
   assumes your FAS username is `bhanuprassad`. If it differs, update the README snippet.
3. **Create the project**: *New Project* (https://copr.fedorainfracloud.org/coprs/add/).
   - Name: `lifefetch`
   - Description: "Gaming-HUD and neofetch-style CLI that estimates hardware EOL and local LLM fit."
   - Instructions: `sudo dnf copr enable bhanuprassad/lifefetch && sudo dnf install lifefetch`
   - Homepage / Contact: https://github.com/bhanuprassad/lifefetch
   - **Chroots**: tick the current Fedora releases for `x86_64` and `aarch64` (e.g. `fedora-rawhide`, plus the two newest
     stable releases, such as `fedora-43` and `fedora-42`; check the list on the form for what is current). Optionally
     `epel-9` / `epel-10` for RHEL-family distros.
   - Leave "Enable internet access during builds" **off**; lifefetch has no crate dependencies and builds offline.
   - Save.

## Add the package

Pick one:

**Option A: from SCM (recommended; enables auto-builds).**
Project → *Packages* → *New Package* → source type **SCM**:
- Clone URL: `https://github.com/bhanuprassad/lifefetch.git`
- Committish: `main` (or a tag such as `v0.2.1`)
- Spec file: `packaging/rpm/lifefetch.spec`
- Subdirectory: leave empty
- "Build SRPM with": leave the default (`rpkg`). If the SRPM step fails to fetch `Source0`, switch it to `make_srpm` or use Option B.
  The spec's `Source0` points at the GitHub release tarball for `v%{version}`, so the tag matching `Version:` must already exist.

**Option B: upload an SRPM.**
```bash
sudo dnf install rpm-build rpmdevtools
mkdir -p ~/rpmbuild/SOURCES ~/rpmbuild/SPECS
cp packaging/rpm/lifefetch.spec ~/rpmbuild/SPECS/
spectool -g -R ~/rpmbuild/SPECS/lifefetch.spec        # downloads Source0 (needs a published tag)
rpmbuild -bs ~/rpmbuild/SPECS/lifefetch.spec           # writes ~/rpmbuild/SRPMS/lifefetch-<ver>-1.<dist>.src.rpm
```
Then Project → *Builds* → *New Build* → *Upload* and pick the `.src.rpm`.
(Or with the CLI: `sudo dnf install copr-cli`, `copr-cli build lifefetch ~/rpmbuild/SRPMS/lifefetch-*.src.rpm`.)

## Releasing a new version

1. Tag and release in GitHub as usual (`vX.Y.Z`).
2. In `packaging/rpm/lifefetch.spec` bump `Version:`, reset `Release: 1%{?dist}`, and add a `%changelog` entry at the top.
3. Rebuild in COPR (Package → *Rebuild*, or the webhook below).

## Optional: auto-build on every tag

Project → *Settings* → *Integrations* shows a **webhook URL** for GitHub. In the GitHub repo →
*Settings* → *Webhooks* → *Add webhook*: paste the URL, content type `application/json`, and select
"Just the push event" (or tag creation). In COPR, set the package's SCM source to auto-rebuild on tag pushes
(Package → *Edit* → tick "Auto-rebuild"; for tag-only builds set the committish to the tag pattern you want).
Remember the spec's `Version:` must match the tag, so bump the spec before tagging, or COPR will rebuild the old version.

## Local check before submitting

```bash
rpmlint packaging/rpm/lifefetch.spec
fedpkg --release f42 mockbuild     # or: mock -r fedora-42-x86_64 --rebuild <srpm>
```
