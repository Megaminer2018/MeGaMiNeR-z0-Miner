#!/usr/bin/env bash
(
    set -eu
    umask 077
    # A failed flight sheet update must not restart with a previous payout.
    : > "${CUSTOM_CONFIG_FILENAME:?}"
    identity=${CUSTOM_TEMPLATE:-}
    readarray -t lines <<< "${CUSTOM_USER_CONFIG:-}"
    args=()
    for line in "${lines[@]}"; do
        read -r -a words <<< "$line"
        args+=("${words[@]}")
    done
    address=
    electricity_cost_seen=0
    while (( ${#args[@]} )); do
        case "${args[0]}" in
            --algorithm) [[ ${args[1]:-} == Z0 ]] || exit 1 ;;
            --electricity-cost)
                value=${args[1]:-}
                [[ $electricity_cost_seen == 0 ]] || exit 1
                [[ $value =~ ^([0-9]+([.][0-9]*)?|[.][0-9]+)([eE][+-]?[0-9]+)?$ ]] || exit 1
                awk -v value="$value" 'BEGIN { n=value+0; s=tolower(sprintf("%g",n)); if (n < 0 || n > 1000 || s ~ /inf|nan/) exit 1 }' || exit 1
                electricity_cost_seen=1
                ;;
            --z0-address)
                [[ -z $address && ${args[1]:-} =~ ^z01[a-z0-9]+$ ]] || exit 1
                address=${args[1]}
                ;;
            *) echo "Unknown Z0 argument" >&2; exit 1 ;;
        esac
        args=("${args[@]:2}")
    done
    pool=${CUSTOM_URL:-https://pool.z0.network}
    case "${pool%/}" in
        https://pool.z0.network) ;;
        *)
            [[ $pool != *[[:space:]]* && $pool != *'@'* && $pool != *'?'* && $pool != *'#'* && $pool != *'\'* ]] || exit 1
            case "$pool" in
                stratum+tcp://*|stratum+ssl://*) ;;
                http://*|https://*) [[ -z ${CUSTOM_PASS:-} ]] || exit 1 ;;
                *) echo 'Unsupported HiveOS pool URL' >&2; exit 1 ;;
            esac
            [[ -z $address && -n $identity && $identity != -* && $identity != *[[:space:]]* ]] || exit 1
            [[ ${CUSTOM_PASS:-} != *$'\n'* && ${CUSTOM_PASS:-} != *$'\r'* ]] || exit 1
            chmod 600 "$CUSTOM_CONFIG_FILENAME"
            printf '%s\n' '@pool-v1' "$pool" "$identity" "${CUSTOM_PASS:-}" > "$CUSTOM_CONFIG_FILENAME"
            exit 0
            ;;
    esac
    wallet=${identity%%.*}
    suffix=${identity#"$wallet"}
    [[ -z $suffix || $suffix =~ ^\.[A-Za-z0-9_-]{1,32}$ ]] || {
        echo 'Invalid Z0 worker name' >&2
        exit 1
    }
    case "$wallet" in
        ''|Z0_PLACEHOLDER|x|placeholder) wallet=${address:-@file} ;;
        *)
            [[ $wallet =~ ^(z01|z0w)[a-z0-9]+$ ]] || exit 1
            [[ -z $address || $address == "$wallet" ]] || {
                echo 'Conflicting Z0 payout destinations' >&2
                exit 1
            }
            ;;
    esac
    printf '%s\n' "$wallet$suffix" > "$CUSTOM_CONFIG_FILENAME"
)
