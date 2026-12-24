#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export Z0_LOG_DIR="$work/log"
mkdir -p "$Z0_LOG_DIR"
source ./h-manifest.conf
jq -n '{hs:[150000000,140000000],ar:[23,2],uptime:10,timestamp:(now|floor),hs_units:"hs",bus_numbers:[35,45],temp:[65,72],fan:[null,47]}' > "$CUSTOM_LOG_BASENAME.json"
source ./h-stats.sh
jq -e '.fan==[0,47] and .hs==[150000000,140000000] and .ar==[23,2]' <<< "$stats" >/dev/null
[[ $khs == 290000 ]]
echo 'HiveOS h-stats null-to-zero and measured-fan tests passed'
root=$(cd .. && pwd)
