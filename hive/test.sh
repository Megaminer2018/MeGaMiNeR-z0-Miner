#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
binary=$PWD/target/release/z0-miner
sheet=hive/megaminer-z0-flight-sheet.json
archive="$PWD/dist/$(basename "$(jq -r .items[0].miner_config.install_url "$sheet")")"
source hive/h-manifest.conf
[[ ${archive##*/} == "$CUSTOM_ARCHIVE" ]]
(bash hive/test-package-contract.sh "$archive")
(cd dist && sha256sum -c "${archive##*/}.sha256")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
template=$(jq -r .items[0].miner_config.template "$sheet")
CUSTOM_USER_CONFIG=$(jq -r .items[0].miner_config.user_config "$sheet")
[[ $template == '%WAL%.%WORKER_NAME%' && $CUSTOM_USER_CONFIG == '--algorithm Z0' ]]
export Z0_LOG_DIR=$work PATH="$work:$PATH"
mkdir "$work/hive-config"
file="$work/hive-config/z0-wallet.txt"
install_fixture() {
    tar -xzf "$archive" -C "$work"
    cd "$work/$CUSTOM_NAME"
    source ./h-manifest.conf
    sha256sum -c z0-miner.sha256
    cmp z0-miner "$binary"
    [[ $(./z0-miner --version) == "z0-miner ${CUSTOM_VERSION/_/-}" ]]
    grep -Fq "$template" docs/hiveos-flight-sheet-v3.0.1.svg
    grep -Fq -- "$CUSTOM_USER_CONFIG" docs/hiveos-flight-sheet-v3.0.1.svg
    grep -Fq "$(jq -r .items[0].miner_config.install_url "$sheet")" docs/hiveos-flight-sheet-v3.0.1.svg
    sed -i "s|file=/hive-config/|file=$work/hive-config/|" h-run.sh
    cat > z0-miner <<'STUB'
#!/usr/bin/env bash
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
    CUSTOM_TEMPLATE=${CUSTOM_TEMPLATE//%WORKER_NAME%/DEV02-A}
    CUSTOM_USER_CONFIG=${2:---algorithm Z0}
    source ./h-config.sh
}
good() {
    ./h-run.sh | cmp - <(printf '%s\n' --engine cuda --account z0wfixture.DEV02-A)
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
for args in '--algorithm BTC' '--z0-address YOUR_FULL_Z0_ADDRESS' '--z0-address z01other' '--z0-address z01fixture --z0-address z01fixture'; do
    if configure z01fixture "$args" 2>/dev/null; then exit 1; fi
    blocked
done
configure z01fixture
printf '\n' >> z0-miner
blocked
sha256sum z0-miner > z0-miner.sha256
exec 8> .miner.lock
flock -n 8
blocked
fixture() {
    jq -c --argjson delta "${2:-0}" '. + {timestamp:((now|floor)+$delta),uptime:10,hs_units:"hs",bus_numbers:[35,45],temp:[65,72],fan:[0,null]}' <<< "$1" > "$CUSTOM_LOG_BASENAME.json"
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
