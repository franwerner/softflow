#!/usr/bin/env bash
# Softflow: prepares a WSL2 Ubuntu distro as a Docker host (ADR 0008, flow setup-windows-host.md).
# Run as root: wsl -d Ubuntu -u root -- bash setup-ubuntu.sh <user> [stage]
#   stage "base"     (default): user, /etc/wsl.conf, packages. Then restart the distro.
#   stage "services": sshd on port 2222 (keys only), docker + ssh enabled under systemd.
# Idempotent: safe to run again.
set -euo pipefail

USER_NAME=${1:?usage: setup-ubuntu.sh <user> [base|services]}
STAGE=${2:-base}
. /etc/os-release
echo "distro: $PRETTY_NAME, stage: $STAGE"

if [[ $STAGE == base ]]; then
    id "$USER_NAME" >/dev/null 2>&1 || useradd --create-home --shell /bin/bash "$USER_NAME"
    cat > /etc/wsl.conf <<EOF
[boot]
systemd=true

[user]
default=$USER_NAME
EOF
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq docker.io docker-compose-v2 openssh-server >/dev/null
    usermod -aG docker "$USER_NAME"
    install -d -m 700 -o "$USER_NAME" -g "$USER_NAME" "/home/$USER_NAME/.ssh"
    install -d -o "$USER_NAME" -g "$USER_NAME" "/home/$USER_NAME/proyectos"
    echo "base OK: restart the distro (wsl --terminate Ubuntu) and run the services stage"
    exit 0
fi

if [[ $STAGE == services ]]; then
    cat > /etc/ssh/sshd_config.d/softflow.conf <<EOF
# Softflow: SSH for remote sf/docker access, keys only.
Port 2222
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
EOF
    # Ubuntu uses socket activation on port 22 by default; use the plain service instead.
    systemctl disable --now ssh.socket >/dev/null 2>&1 || true
    systemctl enable --now docker >/dev/null
    systemctl enable ssh >/dev/null
    systemctl restart ssh
    echo "docker: $(systemctl is-active docker), ssh: $(systemctl is-active ssh)"
    ss -ltn | grep -E ':2222\b' || { echo "sshd is not listening on 2222" >&2; exit 1; }
    echo "services OK"
    exit 0
fi

echo "unknown stage: $STAGE" >&2
exit 2
