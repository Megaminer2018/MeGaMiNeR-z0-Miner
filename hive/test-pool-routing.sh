#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
mkdir "$work/miner" "$work/bin"
cd "$work/miner"
cp "$root"/{h-config.sh,h-run.sh,h-manifest.conf} .
source ./h-manifest.conf
export CUSTOM_CONFIG_FILENAME CUSTOM_URL CUSTOM_TEMPLATE CUSTOM_PASS CUSTOM_USER_CONFIG
export Z0_LOG_DIR="$work/log" PATH="$work/bin:$PATH" TRACE="$work/requests"
cat > "$work/bin/curl" <<'EOF'
#!/usr/bin/env bash
echo called >> "$TRACE"
exit 97
EOF
cat > z0-miner <<'EOF'
#!/usr/bin/env bash
set -eu
case "$CUSTOM_URL" in
    stratum+*) [[ ${Z0_STRATUM_PASSWORD:-} == 'x $ literal' ]] ;;
    *) [[ ! -v Z0_STRATUM_PASSWORD ]] ;;
esac
[[ ! -v Z0_POOL_TOKEN && ! -v Z0_ADDRESS ]]
printf '%s\n' "$@"
EOF
chmod +x z0-miner "$work/bin/curl"
sha256sum z0-miner > z0-miner.sha256
CUSTOM_TEMPLATE='issued-worker.rig1'
CUSTOM_PASS='x $ literal'
CUSTOM_USER_CONFIG='--algorithm Z0'
for CUSTOM_URL in stratum+tcp://example.invalid:23335 stratum+ssl://second.invalid:8845; do
    bash ./h-config.sh
    [[ $(stat -c %a wallet) == 600 ]]
    Z0_POOL_TOKEN=official-only Z0_ADDRESS=z01fixture bash ./h-run.sh > "$work/args"
    diff -u <(printf '%s\n' --engine cuda --pool "$CUSTOM_URL" --account "$CUSTOM_TEMPLATE") "$work/args"
    [[ ! -e "$TRACE" ]]
done
CUSTOM_PASS=
for CUSTOM_URL in https://example.invalid/z0 https://other.invalid/z0/solo/; do
    for CUSTOM_TEMPLATE in z01fixture.Rig4 z01fixture issued-worker.Rig4; do
        bash ./h-config.sh
        Z0_POOL_TOKEN=old Z0_ADDRESS=z01other Z0_STRATUM_PASSWORD=old bash ./h-run.sh > "$work/args"
        case "$CUSTOM_TEMPLATE" in
            z01fixture.Rig4) expected=(--pool-site "$CUSTOM_URL" --address z01fixture --rig Rig4) ;;
            z01fixture) expected=(--pool-site "$CUSTOM_URL" --address z01fixture) ;;
            *) expected=(--pool "$CUSTOM_URL" --account "$CUSTOM_TEMPLATE") ;;
        esac
        diff -u <(printf '%s\n' --engine cuda "${expected[@]}") "$work/args"
        [[ ! -e "$TRACE" ]]
    done
done
CUSTOM_TEMPLATE=z01fixture.bad.extra
bash ./h-config.sh
if bash ./h-run.sh > "$work/args"; then exit 1; fi
CUSTOM_URL=http://example.invalid
CUSTOM_TEMPLATE=z01fixture.Rig4
bash ./h-config.sh
if bash ./h-run.sh > "$work/args"; then exit 1; fi
CUSTOM_URL=stratum+tcp://third.invalid:23335
if bash ./h-run.sh > "$work/args"; then exit 1; fi
printf '%s\n' z0wfixture.rig > wallet
if bash ./h-run.sh > "$work/args"; then exit 1; fi
[[ ! -e "$TRACE" ]]
CUSTOM_URL='unsupported://example.invalid'
if bash ./h-config.sh; then exit 1; fi
[[ ! -s wallet && ! -e "$TRACE" ]]
echo "Independent HiveOS routes preserved; no wrapper-level registration requests"
