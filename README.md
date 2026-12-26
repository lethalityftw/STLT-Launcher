# STLT Launcher (by tensu)

## Get the .exe without installing anything
1. Create a GitHub repository and upload everything in this folder, including `.github`.
2. Open Actions > build > Run workflow.
3. Download the STLT-Launcher artifact: an installer and a portable exe.

If the build fails, copy the red error text and send it back for a fix.

## Build locally (Windows)
Install Rust, put legendary.exe (from the Legendary releases page) in this folder, run `cargo build --release`.

## Credits
Epic sign-in, downloads and launching use Legendary (GPL-3.0): https://github.com/legendary-gl/legendary
If you share the exe, share this source and credit too.
