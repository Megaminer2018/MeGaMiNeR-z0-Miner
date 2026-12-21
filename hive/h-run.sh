#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
source ./h-manifest.conf
exec 9> .miner.lock
flock -n 9 || { echo "Z0 miner already running" >&2; exit 1; }
fail() { echo "Z0: $*" >&2; exit 1; }
sha256sum --check --status z0-miner.sha256 || fail "Executable integrity check failed"
read -r identity < "$CUSTOM_CONFIG_FILENAME" || fail 'Missing or invalid flight sheet configuration'
wallet=${identity%%.*}
rig=rig
if [[ $identity == *.* ]]; then rig=${identity#*.}; fi
[[ $rig =~ ^[A-Za-z0-9_-]{1,32}$ ]] || fail 'Invalid worker name'
if [[ $wallet == @file ]]; then
    file=/hive-config/z0-wallet.txt
    [[ -r $file ]] || fail "Missing or unreadable $file"
    mapfile -t lines < "$file"
    [[ ${#lines[@]} == 1 ]] || fail "Expected one address in $file"
    wallet=${lines[0]%$'\r'}
    [[ $wallet == z01* ]] || fail "Expected a mainnet address in $file"
fi

# Only send the payout destination to the official pool over verified HTTPS.
api=https://pool.z0.network/api
request() {
    curl -q -fsS --connect-timeout 8 --max-time 20 --retry 2 "$@"
}
if [[ $wallet =~ ^z01[a-z0-9]+$ ]]; then
    payload=$(jq -nc --arg address "$wallet" '{address:$address}')
    post_address() {
        request -H 'Content-Type: application/json' --data-binary @- "$api/$1" <<< "$payload"
    }
    registration=$(post_address register) || fail 'Pool registration failed'
    worker=$(jq -er '.worker_id | strings' <<< "$registration") || fail 'Missing worker ID'
    record=$(post_address miner) || fail 'Payout address lookup failed'
elif [[ $wallet =~ ^z0w[a-z0-9]+$ ]]; then
    worker=$wallet
    record=$(request "$api/miner/$worker") || fail 'Unknown worker ID or pool unavailable'
else
    fail 'Invalid mainnet address or worker ID'
fi
[[ $worker =~ ^z0w[a-z0-9]+$ ]] || fail 'Invalid pool response'
jq -e --arg id "$worker" '
    .worker_id == $id and (.address | startswith("z01")) and
    has("address_refused") and .address_refused == null
' <<< "$record" >/dev/null || fail 'Pool did not confirm payable mainnet account'

mkdir -p "$(dirname "$CUSTOM_LOG_BASENAME")"
export CUDA_DEVICE_ORDER=PCI_BUS_ID
export LD_LIBRARY_PATH="$(pwd)/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export Z0_LOG_FILE="$CUSTOM_LOG_BASENAME.log"
export Z0_STATS_FILE="$CUSTOM_LOG_BASENAME.json"
: > "$Z0_STATS_FILE"
exec ./z0-miner --engine cuda --account "$worker.$rig"
