#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
source ./h-manifest.conf
exec 9> .miner.lock
flock -n 9 || { echo "Z0 miner already running" >&2; exit 1; }
fail() { echo "Z0: $*" >&2; exit 1; }
valid_electricity_cost() {
    [[ $1 =~ ^([0-9]+([.][0-9]*)?|[.][0-9]+)([eE][+-]?[0-9]+)?$ ]] || return 1
    awk -v value="$1" 'BEGIN { n=value+0; s=tolower(sprintf("%g",n)); if (n < 0 || n > 1000 || s ~ /inf|nan/) exit 1 }'
}
sha256sum --check --status z0-miner.sha256 || fail "Executable integrity check failed"
read -r identity < "$CUSTOM_CONFIG_FILENAME" || fail 'Missing or invalid flight sheet configuration'
extra_args=()
configured_address=
electricity_cost_seen=0
readarray -t config_lines <<< "${CUSTOM_USER_CONFIG:-}"
for line in "${config_lines[@]}"; do
    read -r -a words <<< "$line"
    while (( ${#words[@]} )); do
        case "${words[0]}" in
            --algorithm)
                [[ ${words[1]:-} == Z0 ]] || fail 'Unsupported algorithm'
                ;;
            --electricity-cost)
                [[ $electricity_cost_seen == 0 ]] || fail 'Duplicate --electricity-cost value'
                [[ -n ${words[1]:-} ]] && valid_electricity_cost "${words[1]}" || fail 'Invalid --electricity-cost value'
                extra_args+=(--electricity-cost "${words[1]}")
                electricity_cost_seen=1
                ;;
            --z0-address)
                [[ ${words[1]:-} =~ ^z01[a-z0-9]+$ ]] || fail 'Invalid --z0-address value'
                configured_address=${words[1]}
                ;;
            *) fail 'Unknown Z0 argument' ;;
        esac
        words=("${words[@]:2}")
    done
done
pool_args=()
if [[ $identity == @pool-v1 ]]; then
    mapfile -t fields < "$CUSTOM_CONFIG_FILENAME"
    [[ ${#fields[@]} == 4 && -n ${fields[2]} && -z $configured_address ]] || fail 'Invalid independent pool configuration'
    [[ -z ${CUSTOM_URL:-} || ${CUSTOM_URL%/} == "${fields[1]%/}" ]] || fail 'Pool changed; regenerate the flight sheet configuration'
    pool_args=(--pool "${fields[1]}" --account "${fields[2]}")
    unset Z0_ADDRESS Z0_POOL_TOKEN Z0_STRATUM_PASSWORD
    case "${fields[1]}" in
        stratum+tcp://*|stratum+ssl://*) export Z0_STRATUM_PASSWORD=${fields[3]} ;;
        http://*|https://*)
            [[ -z ${fields[3]} ]] || fail 'Unexpected discovery password'
            # A payout address must be registered by the selected site. Pool-issued
            # accounts stay opaque and must never be registered a second time.
            if [[ ${fields[2]} == z01* ]]; then
                [[ ${fields[1]} == https://* ]] || fail 'Use HTTPS for payout registration'
                [[ ${fields[2]} =~ ^(z01[a-z0-9]+)(\.([A-Za-z0-9_-]{1,32}))?$ ]] ||
                    fail 'Invalid payout address or worker name'
                pool_args=(--pool-site "${fields[1]}" --address "${BASH_REMATCH[1]}")
                if [[ -n ${BASH_REMATCH[3]:-} ]]; then
                    pool_args+=(--rig "${BASH_REMATCH[3]}")
                fi
            fi
            ;;
        *) fail 'Unsupported independent pool protocol' ;;
    esac
else
    [[ -z ${CUSTOM_URL:-} || ${CUSTOM_URL%/} == https://pool.z0.network ]] || fail 'Independent flight sheet requires its generated pool configuration'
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
    [[ -z $configured_address || $wallet == "$configured_address" ]] || fail 'Wallet does not match --z0-address'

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

    pool_args=(--account "$worker.$rig")
fi
mkdir -p "$(dirname "$CUSTOM_LOG_BASENAME")"
export CUDA_DEVICE_ORDER=PCI_BUS_ID
export LD_LIBRARY_PATH="$(pwd)/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
# The HiveOS installer deletes the miner directory on replacement. Keep state
# under the declared miner-specific log directory, which custom-get preserves.
state_root="$(dirname "$CUSTOM_LOG_BASENAME")/state"
export XDG_CONFIG_HOME="$state_root/config"
export XDG_STATE_HOME="$state_root/data"
# CUDA JIT cache and native helper scratch belong to this miner installation.
export CUDA_CACHE_PATH="$PWD/.cuda-cache" TMPDIR="$PWD/.tmp" XDG_CACHE_HOME="$PWD/.cache"
mkdir -p "$CUDA_CACHE_PATH" "$TMPDIR" "$XDG_CACHE_HOME"
mkdir -p "$XDG_CONFIG_HOME/megaminer" "$XDG_STATE_HOME/megaminer-z0"
# Migrate in-place upgrades when the former directory is still present. Never
# overwrite a checkpoint or theme already stored at the persistent location.
if [[ -f .config/megaminer/z0-color.txt && ! -e $XDG_CONFIG_HOME/megaminer/z0-color.txt ]]; then
    cp -n .config/megaminer/z0-color.txt "$XDG_CONFIG_HOME/megaminer/"
fi
for checkpoint in .local/state/megaminer-z0/*.clock; do
    [[ -f $checkpoint ]] || continue
    [[ -e $XDG_STATE_HOME/megaminer-z0/${checkpoint##*/} ]] || cp -n "$checkpoint" "$XDG_STATE_HOME/megaminer-z0/"
done
export Z0_LOG_FILE="$CUSTOM_LOG_BASENAME.log"
export Z0_STATS_FILE="$CUSTOM_LOG_BASENAME.json"
: > "$Z0_STATS_FILE"
exec ./z0-miner --engine cuda "${pool_args[@]}" "${extra_args[@]}"
