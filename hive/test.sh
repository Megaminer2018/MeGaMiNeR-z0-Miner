#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
sheet=hive/megaminer-z0-flight-sheet.json
archive="dist/$(basename "$(jq -r .items[0].miner_config.install_url "$sheet")")"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
tar -xzf "$archive" -C "$work"
template=$(jq -r .items[0].miner_config.template "$sheet")
CUSTOM_USER_CONFIG=$(jq -r .items[0].miner_config.user_config "$sheet")
[[ $template == '%WAL%.%WORKER_NAME%' && $CUSTOM_USER_CONFIG == '--algorithm Z0' ]]
cd "$work/megaminer-z0"
export Z0_LOG_DIR=$work
source ./h-manifest.conf
cat > z0-miner <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@"
STUB
for wallet in z01fixture z0wfixture; do
    CUSTOM_TEMPLATE=${template//%WAL%/$wallet}
    CUSTOM_TEMPLATE=${CUSTOM_TEMPLATE//%WORKER_NAME%/DEV02-A}
    source ./h-config.sh
    args=(--address "$wallet" --rig DEV02-A)
    if [[ $wallet == z0w* ]]; then args=(--account "$wallet.DEV02-A"); fi
    ./h-run.sh | cmp - <(printf '%s\n' --engine cuda "${args[@]}")
done
CUSTOM_USER_CONFIG='--algorithm BTC'
if source ./h-config.sh 2>/dev/null; then exit 1; fi
CUSTOM_USER_CONFIG='--algorithm Z0'
CUSTOM_TEMPLATE='z01fixture.bad;worker'
if source ./h-config.sh 2>/dev/null; then exit 1; fi
echo 'Flight sheet tests passed'
CUSTOM_TEMPLATE=.DEV02
CUSTOM_USER_CONFIG=$'--algorithm Z0\n--z0-address z01fixture'
source ./h-config.sh
./h-run.sh | cmp - <(printf '%s\n' --engine cuda --address z01fixture --rig DEV02)
CUSTOM_TEMPLATE=z01other.DEV02
if source ./h-config.sh 2>/dev/null; then exit 1; fi
CUSTOM_TEMPLATE=.DEV02
CUSTOM_USER_CONFIG='--z0-address YOUR_FULL_Z0_ADDRESS'
if source ./h-config.sh 2>/dev/null; then exit 1; fi
exec 8> .miner.lock
flock -n 8
if ./h-run.sh 2>/dev/null; then exit 1; fi
echo 'Address and duplicate-start tests passed'
