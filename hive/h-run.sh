#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
source ./h-manifest.conf
exec 9> .miner.lock
flock -n 9 || { echo "Z0 miner already running" >&2; exit 1; }
read -r identity < "$CUSTOM_CONFIG_FILENAME"
[[ $identity =~ ^((z01|z0w)[a-z0-9]+)(\.([A-Za-z0-9_-]{1,32}))?$ ]] || exit 1
address=${BASH_REMATCH[1]}
rig=${BASH_REMATCH[4]:-rig}
mkdir -p "$(dirname "$CUSTOM_LOG_BASENAME")"
export CUDA_DEVICE_ORDER=PCI_BUS_ID
export Z0_HIVE=1
payout=(--address "$address" --rig "$rig")
if [[ $address == z0w* ]]; then
    payout=(--account "$address.$rig")
fi
exec ./z0-miner --engine cuda "${payout[@]}" > >(tee "$CUSTOM_LOG_BASENAME.log") 2>&1
