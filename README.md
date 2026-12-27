# STLT Launcher

A lightweight, unofficial launcher for your Epic Games library on Windows, by **tensu**.

**[Download the latest version](https://github.com/lethalityftw/STLT-Launcher/releases/latest)**: run `STLT-Launcher-Setup.exe`. Windows may warn you because it is unsigned (**More info > Run anyway**).

![STLT Launcher library](screenshot.png)

## Features
- Library with cover art, search, favorites and DLC
- Downloads with speed, time left, pause and resume
- Optional cloud save sync with local backups
- Weekly free games, desktop shortcuts and multiple accounts
- Tray icon and download notifications
- Closes itself when a game starts (can be turned off)
- One-click updates

## Sign in
Click **Open Epic sign-in**, sign in, then paste the `authorizationCode` value into the launcher.

## Please note
This project is not affiliated with or endorsed by Epic Games. Some games, including ones with anti-cheat, may not work, and no unofficial launcher can promise there is no account risk.

## Build from source
Put Legendary's Windows exe in the project folder as `legendary.exe`, then run:

```
cargo build --release
```

## Credits and license
Sign-in, downloads and launching use [Legendary](https://github.com/legendary-gl/legendary) (GPL-3.0). STLT Launcher is licensed under GPL-3.0; see `LICENSE`.
