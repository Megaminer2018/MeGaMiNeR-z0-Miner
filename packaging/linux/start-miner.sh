#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
account=${Z0_ACCOUNT:-}
if [[ -z $account ]]; then
  echo 'Set Z0_ACCOUNT to your registered Z0 Worker ID and optional .rig suffix.' >&2
  echo 'Example: export Z0_ACCOUNT=z0wYourWorkerId.my-rig' >&2
  exit 2
fi
export LD_LIBRARY_PATH="$here/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$here/z0-miner" --engine cuda --network main --account "$account" "$@"
