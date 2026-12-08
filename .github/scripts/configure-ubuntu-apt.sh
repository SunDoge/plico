#!/usr/bin/env bash
set -euo pipefail

# Hosted runners can use direct cloud mirror URLs or a local mirror list.
# Keep the suites and signing key from the image and use Ubuntu's HTTPS archive.
sudo sed -Ei \
  -e 's@mirror\+file:/+etc/apt/apt-mirrors\.txt@https://archive.ubuntu.com/ubuntu@g' \
  -e 's@https?://([[:alnum:]-]+\.)*archive\.ubuntu\.com/ubuntu@https://archive.ubuntu.com/ubuntu@g' \
  -e 's@http://security\.ubuntu\.com/ubuntu@https://security.ubuntu.com/ubuntu@g' \
  /etc/apt/sources.list.d/ubuntu.sources

sudo tee /etc/apt/apt.conf.d/99-plico-ci-network >/dev/null <<'APT'
Acquire::Retries "2";
Acquire::http::Timeout "20";
Acquire::https::Timeout "20";
Acquire::Languages "none";
APT
