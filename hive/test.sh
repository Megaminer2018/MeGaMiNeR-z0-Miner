#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
root=$PWD
binary=${Z0_TEST_BINARY:-$root/target/release/z0-miner}
expected_binary_version=$(cargo metadata --manifest-path "$root/Cargo.toml" --no-deps --format-version 1 | jq -r '.packages[]|select(.name=="z0-miner")|.version')
sheet=$root/hive/megaminer-z0-flight-sheet.json
archive=${Z0_TEST_ARCHIVE:-"$root/dist/$(basename "$(jq -r .items[0].miner_config.install_url "$sheet")")"}
source "$root/hive/h-manifest.conf"
[[ ${archive##*/} == "$CUSTOM_ARCHIVE" ]]
(bash "$root/hive/test-package-contract.sh" "$archive")
archive_dir=$(cd "$(dirname "$archive")" && pwd)
(cd "$archive_dir" && sha256sum -c "${archive##*/}.sha256")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
template=$(jq -r .items[0].miner_config.template "$sheet")
CUSTOM_USER_CONFIG=$(jq -r .items[0].miner_config.user_config "$sheet")
[[ $template == '%WAL%.%WORKER_NAME%' && $CUSTOM_USER_CONFIG == '--algorithm Z0' ]]
export Z0_LOG_DIR=$work PATH="$work:$PATH"
export Z0_TEST_CAPTURE_FILE="$work/miner-xdg-paths"
# A named, harmless stand-in verifies the custom miner never signals other miners.
bash -c 'exec -a xmrig-coexistence-probe sleep 120' &
unrelated_pid=$!
trap 'kill "$unrelated_pid" 2>/dev/null || true; wait "$unrelated_pid" 2>/dev/null || true; rm -rf -- "$work"' EXIT
kill -0 "$unrelated_pid"
mkdir "$work/hive-config"
file="$work/hive-config/z0-wallet.txt"
install_fixture() {
    tar -xzf "$archive" -C "$work"
    cd "$work/$CUSTOM_NAME"
    source ./h-manifest.conf
    sha256sum -c z0-miner.sha256
    cmp z0-miner "$binary"
    [[ $(./z0-miner --version) == "z0-miner $expected_binary_version" ]]
    guide_version=${CUSTOM_VERSION%%_*}
    grep -Fq "$template" "docs/hiveos-flight-sheet-v${guide_version}.svg"
    grep -Fq -- "$CUSTOM_USER_CONFIG" "docs/hiveos-flight-sheet-v${guide_version}.svg"
    grep -Fq "$(jq -r .items[0].miner_config.install_url "$sheet")" "docs/hiveos-flight-sheet-v${guide_version}.svg"
    sed -i "s|file=/hive-config/|file=$work/hive-config/|" h-run.sh
    cat > z0-miner <<'STUB'
#!/usr/bin/env bash
printf '%s\n%s\n' "$XDG_CONFIG_HOME" "$XDG_STATE_HOME" > "$Z0_TEST_CAPTURE_FILE"
printf '%s\n' "$@"
STUB
    sha256sum z0-miner > z0-miner.sha256
}
cat > "$work/curl" <<'STUB'
#!/usr/bin/env bash
set -eu
case "${!#}" in
    https://pool.z0.network/api/register|https://pool.z0.network/api/miner)
        jq -e '.address=="z01fixture"' >/dev/null || exit 22 ;;
    https://pool.z0.network/api/miner/z0wfixture) ;;
    *) exit 22 ;;
esac
case ${FAULT:-} in
    refusal) echo '{"worker_id":"z0wfixture","address":"z01fixture","address_refused":"invalid"}' ;;
    mismatch) [[ ${!#} == */register ]] && echo '{"worker_id":"z0wother"}' || echo '{"worker_id":"z0wfixture","address":"z01fixture","address_refused":null}' ;;
    offline) exit 7 ;;
    *) echo '{"worker_id":"z0wfixture","address":"z01fixture","address_refused":null}' ;;
esac
STUB
chmod +x "$work/curl"
install_fixture
configure() {
    CUSTOM_TEMPLATE=${template//%WAL%/$1}
    CUSTOM_TEMPLATE=${CUSTOM_TEMPLATE//%WORKER_NAME%/example-rig}
    CUSTOM_USER_CONFIG=${2:---algorithm Z0}
    export CUSTOM_USER_CONFIG
    if command -v strace >/dev/null 2>&1; then
        strace -f -e trace=%file -o "$work/config-files.trace" \
          env CUSTOM_TEMPLATE="$CUSTOM_TEMPLATE" CUSTOM_USER_CONFIG="$CUSTOM_USER_CONFIG" \
          CUSTOM_CONFIG_FILENAME="$CUSTOM_CONFIG_FILENAME" bash -c 'source "$1"' _ "$PWD/h-config.sh" || return $?
        python3 "$root/hive/check-filesystem-trace.py" "$work/config-files.trace" "$work" "$PWD"
    else
        source ./h-config.sh
    fi
}
good() {
    if command -v strace >/dev/null 2>&1; then
        strace -f -e trace=%file -o "$work/runtime-files.trace" ./h-run.sh \
            | cmp - <(printf '%s\n' --engine cuda --account z0wfixture.example-rig "$@")
        python3 "$root/hive/check-filesystem-trace.py" "$work/runtime-files.trace" "$work" "$PWD"
    else
        ./h-run.sh | cmp - <(printf '%s\n' --engine cuda --account z0wfixture.example-rig "$@")
    fi
    cmp "$Z0_TEST_CAPTURE_FILE" <(printf '%s\n' "$(dirname "$CUSTOM_LOG_BASENAME")/state/config" "$(dirname "$CUSTOM_LOG_BASENAME")/state/data")
    kill -0 "$unrelated_pid" || { echo 'Unrelated XMRig probe exited during miner run' >&2; exit 1; }
}
blocked() {
    if ./h-run.sh >/dev/null 2>&1; then echo 'Unexpected launch' >&2; exit 1; fi
}
configure z01fixture
good
configure z0wfixture
good
configure Z0_PLACEHOLDER $'--algorithm Z0\n--z0-address z01fixture'
good
configure z01fixture '--algorithm Z0 --electricity-cost 0.08'
good --electricity-cost 0.08
for fault in refusal mismatch offline; do FAULT=$fault blocked; done
configure Z0_PLACEHOLDER
blocked
printf 'z01bad\n' > "$file"
blocked
printf 'z01fixture\r\n' > "$file"
good
cd "$work"
mv "$CUSTOM_NAME" old
install_fixture
configure Z0_PLACEHOLDER
good
cmp "$file" <(printf 'z01fixture\r\n')
printf 'z01fixture\nz01bad\n' > "$file"
blocked
for args in '--algorithm BTC' '--z0-address YOUR_FULL_Z0_ADDRESS' '--z0-address z01other' '--z0-address z01fixture --z0-address z01fixture' '--electricity-cost -0.01' '--electricity-cost NaN' '--electricity-cost 1e999' '--electricity-cost 0.08 --electricity-cost 0.09' '--electricity-cost'; do
    if configure z01fixture "$args" 2>/dev/null; then exit 1; fi
    blocked
done
if configure z01fixture 'Z0_ELECTRICITY_COST_PER_KWH=0.08' 2>/dev/null; then
    echo 'HiveOS wrapper unexpectedly accepted an environment assignment' >&2
    exit 1
fi
configure z01fixture
printf '\n' >> z0-miner
blocked
sha256sum z0-miner > z0-miner.sha256
exec 8> .miner.lock
flock -n 8
blocked
fixture() {
    jq -c --argjson delta "${2:-0}" '. + {timestamp:((now|floor)+$delta),uptime:10,hs_units:"hs",bus_numbers:[35,45],temp:[65,72],fan:[0,null]}' <<< "$1" > "$CUSTOM_LOG_BASENAME.json"
    if command -v strace >/dev/null 2>&1; then
        strace -f -e trace=%file -o "$work/stats-files.trace" \
          env CUSTOM_LOG_BASENAME="$CUSTOM_LOG_BASENAME" CUSTOM_VERSION="$CUSTOM_VERSION" \
          bash -c 'source "$1"' _ "$PWD/h-stats.sh"
        python3 "$root/hive/check-filesystem-trace.py" "$work/stats-files.trace" "$work" "$PWD"
    fi
    source ./h-stats.sh
}
fixture '{"hs":[150000000,140000000],"ar":[23,2]}'
[[ $khs == 290000 ]]
jq -e '.hs_units=="hs" and .hs==[150000000,140000000] and .bus_numbers==[35,45] and .temp==[65,72] and .fan==[0,0] and .uptime==10 and .ar==[23,2]' <<< "$stats" >/dev/null
for delta in -61 60; do
    fixture '{"hs":[1,2],"ar":[0,0]}' "$delta"
    [[ $khs == 0 && $stats == null ]]
done
for sample in '{"hs":[1,null],"ar":[1,0]}' '{"hs":[-1,2],"ar":[1,0]}' '{"hs":[1,2],"ar":["bad",0]}' '{"hs":[1],"ar":[1,0]}'; do
    fixture "$sample"
    [[ $khs == 0 && $stats == null ]]
done
echo 'Wallet, upgrade, validation, locking and stats tests passed'
kill -0 "$unrelated_pid" || { echo 'Unrelated-miner coexistence probe exited' >&2; exit 1; }
echo 'Filesystem write trace stayed in the isolated test root; unrelated-miner probe remained running.'
