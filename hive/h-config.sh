#!/usr/bin/env bash
(
    set -eu
    umask 077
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
    if [[ -n $address ]]; then
        if [[ -z $identity ]]; then
            identity=$address
        elif [[ $identity == .* ]]; then
            identity=$address$identity
        elif [[ ${identity%%.*} != "$address" ]]; then
            echo "Conflicting Z0 payout destinations" >&2
            exit 1
        fi
    fi
    [[ $identity =~ ^(z01|z0w)[a-z0-9]+(\.[A-Za-z0-9_-]{1,32})?$ ]] || {
        echo 'Expected a Z0 address or registered worker ID and optional .worker suffix' >&2
        exit 1
    }
    printf '%s\n' "$identity" > "${CUSTOM_CONFIG_FILENAME:?}"
)
