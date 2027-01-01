# Setting up the computer and GitHub for the agent

Only the owner does this, once. Afterwards the agent works in its own Linux, sees only this repository, and has its own name on GitHub.

## 1. A Linux of its own

In PowerShell. The disk is on `D:`, and other distributions stay as they are:

    wsl --install CachyOS_Zen4 --name aimport --location D:\wsl\aimport --no-launch

**First as root.** The user `agent` does not exist yet, and root may do everything without a password:

    wsl -d aimport -u root

The line has to end with `#`. If it ends with `$`, you are in your own account, where each command would need `sudo`: type `sudo -i` once, and you are root until `exit`. Then:

    pacman -Syu --needed base-devel webkit2gtk-4.1 librsvg python git github-cli curl unzip openssl
    useradd -m -s /bin/bash agent
    printf '[boot]\nsystemd=true\n[automount]\nenabled=false\n[interop]\nenabled=false\nappendWindowsPath=false\n[user]\ndefault=agent\n' > /etc/wsl.conf
    exit

**The decompiled code of the games**, still as root and before the restart, because the drives are gone after it. If the folder `D:\Projects\aimport\decompiled` is there:

    cp -r /mnt/d/Projects/aimport/decompiled /ref
    chown -R root:root /ref && chmod -R u=rwX,go=rX /ref

If it is not there, leave these two lines out and go on. See "Without the decompiled code" below.

**Then as `agent`.** Back in PowerShell, the restart makes the settings count:

    wsl --terminate aimport
    wsl -d aimport

The line begins with `[agent@` now. `agent` has no password and is in no group that may use `sudo`. The account that the installer asks for is yours, and the agent never gets it. Give it a password that nobody can guess, because the agent could try `su` (`passwd admin` as root changes it). To change something as root later, start it from Windows with `-u root`.

As `agent`, after `cd ~`:

    curl -fsSL https://sh.rustup.rs | sh -s -- -y --target wasm32-unknown-unknown
    curl -fsSL https://bun.com/install | bash -s bun-v1.5.0
    curl -fsSL https://claude.ai/install.sh | bash
    echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.bashrc && . ~/.bashrc
    . ~/.cargo/env && rustup component add llvm-tools && cargo install --locked cargo-llvm-cov cargo-mutants
    git clone https://github.com/Bassel-Bakr/aimport.git

Then `cd aimport && claude`, and sign in with your Claude account. This Linux cannot open a browser, so copy the address into the one of Windows, and the code from there back into the terminal.

### Without the decompiled code

Everything else works without `/ref`: the app, all tests, `./check`, and each fix for which the docs already say what the game does. This is different:

- `./check` says `NOT CHECKED` at the code of the games, because it has nothing to compare with. Run `./check --pr` on a computer that has the folder before you merge.
- If the agent has to know something about a game that the docs do not say, it must not guess. It sets the issue to `blocked` and says what it needs, such as a function or a Blueprint.

**Making it** is only possible on Windows, with the installed games and Ghidra, and never by the agent. The result belongs into `D:\Projects\aimport\decompiled`, which Git ignores, with a folder for each version of a game, such as `kovaaks-272222f0`. `docs/game-functions.md` says what to do with a new version. It does not have to be complete: a single file that the agent has asked for is enough.

**Bringing it in later,** or a new version after an update of a game. Start the Linux with `wsl -d aimport -u root`, and there:

    mkdir -p /mnt/d /ref && mount -t drvfs D: /mnt/d
    cp -r /mnt/d/Projects/aimport/decompiled/. /ref/
    chown -R root:root /ref && chmod -R u=rwX,go=rX /ref
    umount /mnt/d

Then take `blocked` away from the issues that have waited for it, and set `ready` again.

## 2. A name of its own on GitHub

GitHub does not let anybody approve their own pull request, and nobody can tell two people apart who share an account. So the agent is a GitHub App.

1. Open <https://github.com/settings/apps/new>. Name: `aimport-agent` or another free one. Homepage: the address of the repository. Take the tick away from *Webhook: Active*, and leave all other addresses empty, also *Callback URL*, *Setup URL* and *Webhook URL*.
2. *Repository permissions*: **Contents**, **Issues** and **Pull requests** to *Read and write*. Leave everything else, above all *Administration* and *Workflows*.
3. *Only on this account*, then *Create GitHub App*. The *App ID* is a number at the top of the page that opens. As `agent`, in the Linux, with this number:

       mkdir -p -m 700 ~/.config && echo APP-ID > ~/.config/aimport-agent.id

4. *Credentials → Key pairs → New key* downloads the private key, a `.pem` file. Nobody can download it a second time. The Linux does not see the drives of Windows, so hand it over in PowerShell, with the real name of the file:

       Get-Content "$env:USERPROFILE\Downloads\KEY-FILE.pem" -Raw | wsl -d aimport -u root -- install -o agent -g agent -m 600 /dev/stdin /home/agent/.config/aimport-agent.pem

5. *Install App*, choose the account, *Only select repositories*, and there only `aimport`. Without this, the App can do nothing.
6. As `agent`, `openssl rsa -in ~/.config/aimport-agent.pem -check -noout` says `RSA key ok`. Then delete the download.

Do not sign in with `gh auth login` in that Linux, because that would be your own account. Instead, as `agent`, after `cd ~/aimport && git pull`:

    git config core.hooksPath .githooks
    git config user.name aimport-agent
    git config user.email aimport-agent@users.noreply.github.com
    git config credential.helper '!f() { echo username=x-access-token; echo "password=$(python3 "$(git rev-parse --show-toplevel)/scripts/workflow/github.py")"; }; f'
    python3 scripts/workflow/issues.py

The last line creates the labels, and says how many issues are open. If it says that there is no key of the agent, the file `.pem` is not in its place. *HTTP Error 401* means that the number or the key is wrong, and *404* that the App is not installed.

## 3. Rules of the repository

*Settings → Rules → Rulesets → New branch ruleset*, for the default branch and enforced:

- *Restrict deletions* and *Block force pushes*
- *Require a pull request before merging*: one approval, *Dismiss stale approvals*, *Require review from Code Owners*
- *Allowed merge methods*: only *Squash*

*Bypass list*: only *Repository admin*, with *For pull requests only*. That is you, and you need it for your own pull requests, which nobody else can approve. The agent is no admin. Required status checks stay off, because all checks run on your computer (`docs/checks.md`).

## 4. Start with Windows, if you like

`python3 scripts/watch.py` (`docs/workflow.md`) can open by itself when you sign in. In PowerShell, once:

    $action = New-ScheduledTaskAction -Execute wsl.exe -Argument '-d aimport --cd /home/agent/aimport -- bash -lic "python3 scripts/watch.py"'
    $trigger = New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME"
    $settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
    Register-ScheduledTask -TaskName "AimPort agent" -Action $action -Trigger $trigger -Settings $settings

Without `$settings`, Windows would end it after three days and not start it on battery. `bash -lic` reads the files that put `claude`, `cargo` and `bun` on the path. `Unregister-ScheduledTask -TaskName "AimPort agent"` takes it away again.

## 5. The hooks, last of all

After this, nobody but you can change the checks with Claude, so everything else has to be done before. `docs/checks.md` has the text for the settings. The guard against made-up numbers is only in your checkout on Windows until you add it too.
