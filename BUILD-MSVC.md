# Building through GitHub — entirely in the browser

The build runs on a Microsoft-hosted Windows runner with a real MSVC toolchain.
Nothing has to be installed on your own machine: no Git, no Rust, no Visual
Studio. Everything happens in the GitHub web interface.

Four steps. Budget about fifteen minutes, half of which is waiting.

| | What | Where |
|---|---|---|
| 1 | Fork sbz-switch and adjust it | github.com |
| 2 | Create the SBSwitch repository | github.com |
| 3 | Run the build and collect the result | *Actions* tab |
| 4 | Add `Cargo.lock` (one-off) | github.com |

Extract both ZIP files first — `fork-complete` and `SBSwitch`. What you need in
each case is the **contents** of those folders, not the folders themselves.

---

## Step 1: The sbz-switch fork

SBSwitch pulls in the driver library through its own fork. That has to exist
first, otherwise the build cannot resolve the dependency.

### 1.1 Create the fork

On <https://github.com/mdonoughe/sbz-switch>, click **Fork** at the top right.

On the *Create a new fork* page:

- **Owner**: `NextBanana`
- **Repository name**: `sbz-switch`
- **"Copy the `master` branch only"**: the checkbox can stay as it is

Then **Create fork**.

If you have already created the fork, that is fine — it can be reused
regardless of how the checkbox was set.

### 1.2 Create the `sbswitch` branch

<https://github.com/NextBanana/sbz-switch/branches> → green **New branch**
button

- **New branch name**: `sbswitch`
- **Source**: repository `NextBanana/sbz-switch`, branch `master`
- **Create new branch**

That is all. Starting from `master` is correct here — its contents get replaced
completely in the next step.

<details>
<summary>Why not branch off the <code>v4.1.0</code> tag directly?</summary>

Because GitHub no longer offers that in the browser. The *New branch* dialog
only accepts branches as a source; tags and commits are not an option. There
used to be a workaround through the ref selector, which GitHub has since
closed.

Hence the detour via `master` plus a full upload. Verified: `master` contains
**no** file that `v4.1.0` lacks. Nothing foreign is left behind, and the result
is the same.
</details>

### 1.3 Upload the complete contents

Open:

```
https://github.com/NextBanana/sbz-switch/upload/sbswitch
```

Open the extracted `fork-complete` folder and drag **its contents** into the
browser window — the folders `.cargo`, `.github`, `.vscode`, `examples`, `src`
and every file next to them. Not the `fork-complete` folder itself, or
everything ends up one level too deep. Leave `_READ_ME.md` out.

Fastest route: open the folder in Explorer, press `Ctrl+A`, drag everything in
at once. There are 35 files; GitHub accepts up to 100 at a time.

Commit message, for example:

```
Bring branch to the v4.1.0 state with a decoupled library
```

Leave **Commit directly to the `sbswitch` branch** selected → **Commit changes**.

This overwrites every file coming from `master` and restores `src/hresult.rs`,
which `master` had deleted. Afterwards the branch consistently carries the
`v4.1.0` state plus the adjustments.

### 1.4 Verify — please do not skip this

Open:

```
https://github.com/NextBanana/sbz-switch/blob/sbswitch/src/hresult.rs
```

| Result | Meaning |
|---|---|
| The file is displayed | Correct. Step 1 is done. |
| **404 — file not found** | The upload did not arrive completely. Continue at *Repair*. |

`src/hresult.rs` only exists in the `v4.1.0` state; `master` removed it. That
makes it the most reliable test.

A second probe, if you want to be certain:

```
https://github.com/NextBanana/sbz-switch/blob/sbswitch/src/soundcore/core.rs
```

The top of the file must read `use slog::Logger;`. If it says
`use tracing::instrument;`, that file is still on the `master` state.

Do **not** check for `FORK.md` or the `[features]` section in `Cargo.toml` —
you upload those yourself, so they would be present even after an incomplete
upload.

What the changes actually do is described in `FORK.md`.

---

## Repair: branch still carrying master code

Symptom in the Actions log: dozens of errors such as

```
error[E0433]: cannot find module or crate `windows` in this scope
error[E0583]: file not found for module `hresult`
error: could not compile `sbz-switch` (lib) due to 67 previous errors
```

in files like `src/ctsndcr.rs` or `src/soundcore/parameter_iterator.rs`. The
`sbswitch` branch still contains code from `master`.

The branch does **not** have to be recreated. Only the complete upload is
missing:

**1.** Open <https://github.com/NextBanana/sbz-switch/upload/sbswitch>

**2.** Drag in the **complete** contents of `fork-complete` — all 35 files, not
just a few. Open the folder in Explorer, `Ctrl+A`, drag.

**3.** Commit message, then **Commit changes**

**4.** Verify:

```
https://github.com/NextBanana/sbz-switch/blob/sbswitch/src/hresult.rs
```

Is the file displayed? Then you are good.

**5.** Re-run the build — in the SBSwitch repository under *Actions* → *build* →
**Run workflow**. Nothing needs changing in the SBSwitch repository itself.

> If you deleted the branch in the meantime: recreate it from `master` as in
> step 1.2 and continue here.

---

## Step 2: The SBSwitch repository

### 2.1 Create an empty repository

<https://github.com/new>

- **Repository name**: `SBSwitch`
- **Public**
- **Add a README file**, **Add .gitignore**, **Choose a license**: leave all
  three unticked

> Otherwise the upload will conflict — README, `.gitignore` and the licence
> files are already part of the package.

**Create repository**.

### 2.2 Upload the files

The empty repository page contains a line with the link **uploading an existing
file**. Click it, or go straight to:

```
https://github.com/NextBanana/SBSwitch/upload/main
```

Open the extracted `SBSwitch` folder and drag **its contents** into the window.
Besides the visible files that includes the folders `.github` and `.cargo` —
they start with a dot but are perfectly visible in Windows Explorer. Without
`.github` no build will run later.

Fastest route: open the `SBSwitch` folder in Explorer, `Ctrl+A`, drag everything
in at once.

Commit message, for example:

```
SBSwitch: initial release
```

→ **Commit changes**.

### 2.3 Verify

The repository file list should show this structure:

```
.cargo/     .github/     assets/     src/     tools/
Cargo.toml  build.rs     README.md   BUILD-MSVC.md
LICENSE-MIT LICENSE-APACHE  NOTICE   .gitignore
```

If `.github` is missing, the browser swallowed the folder — add it separately
via `Add file` → `Upload files`.

---

## Step 3: Run the build and collect the result

### 3.1 It is already running

The push from step 2 triggers the workflow on its own. **Actions** tab → a run
named *build* appears at the top.

To start one manually: **Actions** → **build** on the left → **Run workflow** on
the right → branch `main` → **Run workflow**.

> The very first time you open the tab, some accounts get an
> **I understand my workflows, go ahead and enable them** prompt. Confirm it.

### 3.2 What happens

| Job | Content | Duration |
|---|---|---|
| `check` | `cargo fmt --check` and Clippy with `-D warnings` | ~1–2 min |
| `build` | MSVC build for `i686-pc-windows-msvc`, checks, SHA256 | ~3–5 min |
| `release` | only on `main`: publish a release if the version is new | ~10 s |

The first run takes longest because all dependencies are compiled. After that
the cache kicks in.

### 3.3 Download the artifact

Open the finished run and scroll to the bottom. Under **Artifacts** you will
find **`sbswitch-windows-x86`**. Clicking it downloads a ZIP containing:

```
sbswitch.exe
sbswitch.exe.sha256
Cargo.lock
README.md
LICENSE-MIT, LICENSE-APACHE, NOTICE
```

GitHub keeps artifacts for 90 days.

---

## Step 4: Add `Cargo.lock` — one-off

This file records which commit of the fork and which versions of all
dependencies were used. Without it, Cargo resolves afresh on every run, and a
build today can differ from one in three months. Since you do not run Cargo
locally, it comes out of the build.

1. Extract `Cargo.lock` from the downloaded artifact
2. Open <https://github.com/NextBanana/SBSwitch/upload/main>
3. Drag the file in
4. Commit message: `Add Cargo.lock from the first build`
5. **Commit changes**

That triggers another build straight away, which should pass. From now on every
build is reproducible.

Only repeat this when you deliberately update dependencies or change the fork.

---

## Step 5: Releases happen on their own

You do not create releases by hand. Every push to `main` — a direct commit or a
merged pull request — runs the workflow, and if the version in `Cargo.toml` has
no release yet, the `release` job publishes one: tag `v<version>`, title
`SBSwitch <version>`, with `sbswitch.exe` and the SHA256 sum attached. Pushes
that keep the version (README edits, for example) only build.

To ship a new version, raise it in two files with the change (in the browser:
open the file → pencil icon → edit → commit):

- `Cargo.toml`: `version = "0.1.2"` — `build.rs` derives the version block of
  the `.exe` from it
- `assets/sbswitch.manifest`: `version="0.1.2.0"`

If the two disagree, the **Verify output** step stops the run before anything
is published. If program files changed but the version did not, the run stays
green and shows a yellow *No release* warning instead.

---

## Editing files in the browser

For a single change: open the file in the repository, pencil icon at the top
right, edit, **Commit changes** at the bottom.

For several files at once the built-in editor is far more comfortable: press the
**`.`** key anywhere in the repository. That opens github.dev, a full VS Code in
the browser, with a file tree and search. Changes are committed through the
source control icon on the left. No download, no installation.

---

## What the CI checks

The build aborts rather than shipping a broken `.exe` if any of these fail:

**The fork consistently carries the `v4.1.0` state.** Two things are checked:
that `src/hresult.rs` is present, and that no source file references the crates
`windows` or `tracing`. The second also catches an incomplete upload. This runs
before the actual build and aborts with a comprehensible message instead of
letting the compiler spit out dozens of follow-on errors.

**The architecture is 32-bit** (PE machine `0x14C`). The important one. The
Creative COM library `CtSndCr.dll` is 32-bit and cannot be loaded from a 64-bit
process.

**The subsystem is GUI** (`2`). Otherwise a console window would pop up on every
start.

**The version block is present.** If `build.rs` cannot find the resource
compiler `rc.exe`, the build still succeeds, but the `.exe` would end up with
neither an icon nor version information.

**No absolute build path survived.** Rust writes the source path of every crate
into the binary. For dependencies those are absolute and point into
`CARGO_HOME` — on Windows `C:\Users\<name>\.cargo\...`, so a locally built
`.exe` would carry the build machine's user name. A step before the build
rewrites them with `--remap-path-prefix`, and this check makes sure it worked.

On top of that, `check` runs `cargo fmt --check` and Clippy with `-D warnings`.
The shipped state passes both without a single warning.

---

## When something goes wrong

**`failed to load source for dependency 'sbz-switch'`**
The fork from step 1 is missing, private, or the branch is named something other
than `sbswitch`. Check:
<https://github.com/NextBanana/sbz-switch/tree/sbswitch>

**"The sbz-switch fork does not consistently carry the v4.1.0 state"**
This comes from the *Verify fork state* step. It also lists which files still
carry the `master` state. See the *Repair* section.

**`can't find crate for regex`** or errors in `parse_guid`
During the upload in step 1.3, `src/media/mod.rs` or `src/lib.rs` did not make
it — most likely the `src` folder was not included. Check whether
<https://github.com/NextBanana/sbz-switch/blob/sbswitch/src/media/mod.rs>
contains a `mod parse_guid_tests` section. If not, repeat the upload.

**Nothing shows up in the Actions tab**
The `.github` folder was left out during the upload. Add it via `Add file` →
`Upload files`; it has to produce `.github/workflows/build.yml`.

**The `check` job is red but the code looks fine**
Almost always formatting. The log shows exactly which places `cargo fmt --check`
objects to, with line numbers; fix them in the browser and commit again.

**The `Publish release` step fails with `403`**
The repository lacks write permission for Actions:
**Settings** → **Actions** → **General** → *Workflow permissions* →
**Read and write permissions** → **Save**.

**The upload aborts or files are missing**
GitHub's uploader takes at most 100 files at once. We are below that, but if the
browser plays up: drag in two batches, folders first, then the loose files.

---

## Appendix: with a local toolchain

Not needed for the above; listed for completeness.

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools `
  --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id Rustlang.Rustup
# open a new console
rustup target add i686-pc-windows-msvc

git clone https://github.com/NextBanana/SBSwitch.git
cd SBSwitch
cargo build --release --target i686-pc-windows-msvc
```

The Windows SDK has to be part of the Build Tools installation — that is where
`rc.exe` for the icon, manifest and version block comes from. Result:
`target\i686-pc-windows-msvc\release\sbswitch.exe`

32-bit is mandatory. A plain `cargo build --release` builds 64-bit, and
`sbz-switch` stops that deliberately with a clear error message.

---

## MSVC versus the mingw build

The bundled `sbswitch.exe` is cross-compiled on Linux with mingw-w64.
Functionally identical: same source, same behaviour, same configuration file.
Only the linker and the C runtime binding differ.

| | mingw (bundled) | MSVC (from CI) |
|---|---|---|
| Linker | `ld` from mingw-w64 | `link.exe` |
| C runtime | `msvcrt.dll` | Universal CRT |
| Resource compiler | `windres` | `rc.exe` |
| Heuristic false positives | more common | rarer |

The two `.exe` files therefore have different checksums. That is expected.

Neither build is code-signed. SmartScreen shows "Windows protected your PC" on
first launch; *More info* → *Run anyway* gets past it. After a few starts it
stops complaining. The only real cure is a code signing certificate.
