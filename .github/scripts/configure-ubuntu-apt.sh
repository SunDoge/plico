#!/usr/bin/env bash
set -euo pipefail

# Hosted runners can use different cloud mirrors across jobs. Keep the Ubuntu
# suites and signing key from the image, and fetch their packages over HTTPS.
sudo sed -Ei \
  -e 's@https?://([[:alnum:]-]+\.)*archive\.ubuntu\.com/ubuntu@https://archive.ubuntu.com/ubuntu@g' \
  -e 's@http://security\.ubuntu\.com/ubuntu@https://security.ubuntu.com/ubuntu@g' \
  /etc/apt/sources.list.d/ubuntu.sources

sudo tee /etc/apt/apt.conf.d/99-plico-ci-network >/dev/null <<'APT'
Acquire::Retries "2";
Acquire::http::Timeout "20";
Acquire::https::Timeout "20";
APT
