# Setting up the computer and GitHub for the agent

Only the owner does this, once. Afterwards the agent works in its own Linux, sees only this repository, and has its own name on GitHub.

## 1. A Linux of its own

In PowerShell. The disk is on `D:`, and other distributions stay as they are:

    wsl --install Ubuntu-26.04 --name aimport --location D:\wsl\aimport --no-launch
    wsl -d aimport -u root

Then, as root in there:

    apt update && apt install -y build-essential pkg-config libwebkit2gtk-4.1-dev librsvg2-dev python3 git gh curl unzip openssl
    useradd -m -s /bin/bash agent
    cp -r /mnt/d/Projects/aimport/decompiled /ref
    chown -R root:root /ref && chmod -R u=rwX,go=rX /ref
    printf '[automount]\nenabled=false\n[interop]\nenabled=false\nappendWindowsPath=false\n[user]\ndefault=agent\n' > /etc/wsl.conf
    exit

Restart it with `wsl --terminate aimport`, then `wsl -d aimport`. `agent` has no password and is in no group that may use `sudo`. To change something as root later, start it from Windows with `-u root`. After an update of a game, mount the drive there by hand (`mount -t drvfs D: /mnt/d`), copy the new folder to `/ref`, and unmount it.

As `agent`, in the home folder:

    curl -fsSL https://sh.rustup.rs | sh -s -- -y --target wasm32-unknown-unknown
    curl -fsSL https://bun.com/install | bash -s bun-v1.5.0
    curl -fsSL https://claude.ai/install.sh | bash
    . ~/.cargo/env && rustup component add llvm-tools && cargo install --locked cargo-llvm-cov cargo-mutants
    git clone https://github.com/Bassel-Bakr/aimport.git

## 2. A name of its own on GitHub

GitHub does not let anybody approve their own pull request, and nobody can tell two people apart who share an account. So the agent is a GitHub App.

1. Open <https://github.com/settings/apps/new>. Name: `aimport-agent` or another free one. Homepage: the address of the repository. Take the tick away from *Webhook: Active*.
2. *Repository permissions*: **Contents**, **Issues** and **Pull requests** to *Read and write*. Leave everything else, above all *Administration* and *Workflows*.
3. *Only on this account*, then *Create GitHub App*. Write the *App ID* into the Linux, into `/home/agent/.config/aimport-agent.id`.
4. *Generate a private key*. Put the file into the Linux as `/home/agent/.config/aimport-agent.pem`, owned by `agent` with mode 600, and delete the download.
5. *Install App*, choose the account, *Only select repositories*, and there only `aimport`.

Do not sign in with `gh auth login` in that Linux, because that would be your own account.

## 3. Rules of the repository

*Settings → Rules → Rulesets → New branch ruleset*, for the default branch and enforced:

- *Restrict deletions* and *Block force pushes*
- *Require a pull request before merging*: one approval, *Dismiss stale approvals*, *Require review from Code Owners*
- *Allowed merge methods*: only *Squash*

*Bypass list*: only *Repository admin*, with *For pull requests only*. That is you, and you need it for your own pull requests, which nobody else can approve. The agent is no admin. Required status checks stay off, because all checks run on your computer (`docs/checks.md`).
