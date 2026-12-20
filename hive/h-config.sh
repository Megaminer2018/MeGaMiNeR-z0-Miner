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
    while (( ${#args[@]} )); do
        case "${args[0]}" in
            --algorithm) [[ ${args[1]:-} == Z0 ]] || exit 1 ;;
            --z0-address)
                [[ -z $address && ${args[1]:-} =~ ^z01[a-z0-9]+$ ]] || exit 1
                address=${args[1]}
                ;;
            *) echo "Unknown Z0 argument" >&2; exit 1 ;;
        esac
        args=("${args[@]:2}")
    done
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
