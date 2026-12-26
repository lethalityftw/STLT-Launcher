# STLT Launcher

**Author:** tensu

---

## Quick Start (GitHub Actions)

You can compile the Windows executable automatically without installing any local development tools:

1. Create a new GitHub repository and upload all files from this directory (be sure to include the `.github` folder).
2. Go to **Actions** → **build** → **Run workflow**.
3. Once completed, download the **`STLT-Launcher`** artifact, which contains both the **installer** and the **portable `.exe`**.

> **Troubleshooting:** If the workflow fails, copy the red error text from the build logs and submit it for a fix.

## Build Locally (Windows)

To compile the launcher on your own machine:

1. Install [Rust](https://www.rust-lang.org/).
2. Download `legendary.exe` from the [Legendary releases](https://github.com/legendary-gl/legendary/releases) page and place it in the project root folder.
3. Run the following command:

```bash
cargo build --release
Credits & License

Epic Games sign-in, downloads, and game launching are powered by Legendary (GPL-3.0).

If you redistribute the compiled .exe, please include a link to this source code and provide proper attribution.
