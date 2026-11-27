#!/bin/sh
# Installs packages with apt-get on a runner of Linux. A short fault of the network of a mirror passes after a retry,
# and a real fault still fails after the last one.
set -eu
n=0
until sudo apt-get update -q -o Acquire::Retries=3; do
  n=$((n + 1))
  if [ "$n" -ge 4 ]; then
    echo "apt-get update failed $n times" >&2
    exit 1
  fi
  echo "apt-get update failed, try $n again in 5 seconds" >&2
  sleep 5
done
sudo apt-get install -y -q -o Acquire::Retries=3 --no-install-recommends "$@"
