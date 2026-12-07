# GarudieTime Installer

The installer for [GarudieTime](https://github.com/GarudaHacks), the coding time tracker for Garuda Hacks participants.

It writes `~/.wakatime.cfg` with your API key and your GarudieTime server, saves any existing config to `~/.wakatime.cfg.backup-<time>` first, installs editor plugins for the editors it finds, and sends one test heartbeat.

## Usage

Copy the command from your GarudieTime setup page. It looks like this:

```sh
curl -fsSL https://raw.githubusercontent.com/feblcsack/garudietime-setup/main/install.sh | bash -s -- YOUR_API_KEY https://YOUR_GARUDIETIME_HOST/api/hackatime/v1
```

On Windows (PowerShell):

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/feblcsack/garudietime-setup/main/install.ps1))) -ApiKey YOUR_API_KEY -ApiUrl https://YOUR_GARUDIETIME_HOST/api/hackatime/v1
```

The API URL is required, so heartbeats only go to the server you chose.

## Supported tools

- VS Code, Cursor, Trae, Windsurf, Antigravity and VSCodium
- JetBrains IDEs
- Zed
- Xcode
- Terminal (bash, zsh, fish)

The editor plugins are existing WakaTime-compatible plugins. They read `api_url` from `~/.wakatime.cfg`, so they send to GarudieTime.

In VS Code or Cursor, do not use the extension's "Hackatime Login" button. It signs in to a different server, and the installer has already connected you.

## Going back

After the hackathon, copy your backup over `~/.wakatime.cfg`, or delete `~/.wakatime.cfg` if you had none.

## Releases

Pushing a `v*` tag builds macOS, Linux and Windows binaries and publishes a GitHub release. Windows binaries are not code-signed, so Windows SmartScreen may warn on first run.

## Licence

AGPL-3.0. See [LICENSE](LICENSE). This is a version of hackatime-setup modified for Garuda Hacks in December 2026.
