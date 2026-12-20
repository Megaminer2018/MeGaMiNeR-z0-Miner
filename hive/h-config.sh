#!/usr/bin/env bash
(
    set -eu
    umask 077
    [[ ${CUSTOM_TEMPLATE:-} =~ ^(z01|z0w)[a-z0-9]+(\.[A-Za-z0-9_-]{1,32})?$ ]] || {
        echo 'Expected a Z0 address or registered worker ID and optional .worker suffix' >&2
        exit 1
    }
    # This package has one algorithm. Never execute flight sheet arguments as shell code.
    [[ -z ${CUSTOM_USER_CONFIG:-} || $CUSTOM_USER_CONFIG =~ ^[[:space:]]*--algorithm[[:space:]]+Z0[[:space:]]*$ ]] || {
        echo 'Supported extra configuration is --algorithm Z0' >&2
        exit 1
    }
    printf '%s\n' "$CUSTOM_TEMPLATE" > "${CUSTOM_CONFIG_FILENAME:?}"
)
