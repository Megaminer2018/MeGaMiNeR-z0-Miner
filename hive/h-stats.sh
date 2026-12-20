#!/usr/bin/env bash
source "$(dirname "${BASH_SOURCE[0]}")/h-manifest.conf"
z0_stats() {
    local file="$CUSTOM_LOG_BASENAME.log" sample gpu
    [[ -f $file ]] && (( $(date +%s) - $(stat -c %Y "$file") < 60 )) || return 1
    sample=$(tail -100 "$file" | sed -n 's/^Z0_HIVE //p' | tail -1)
    [[ -n $sample ]] || return 1
    gpu=$(nvidia-smi --query-gpu=pci.bus_id,temperature.gpu,fan.speed --format=csv,noheader,nounits |
        LC_ALL=C sort | while IFS=, read -r pci temp fan; do
            pci=${pci#*:}
            printf '%d,%s,%s\n' "0x${pci:0:2}" "$temp" "$fan"
        done)
    jq -ce --arg gpu "$gpu" --arg ver "$CUSTOM_VERSION" '
        ($gpu | split("\n") | map(split(",") | map(try tonumber catch null))) as $g |
        def valid_counter: type=="number" and isfinite and .>=0;
        select((.hs|type)=="array" and (.hs|length)>0 and (.hs|length)==($g|length)
          and all(.hs[]; valid_counter) and (.uptime|valid_counter)
          and (.timestamp|valid_counter) and (now - .timestamp)<60 and .timestamp<=now
          and (.ar|type)=="array" and (.ar|length)==2 and all(.ar[]; valid_counter)) |
        del(.timestamp) + {algo:"qpow",ver:$ver,hs_units:"hs",
          bus_numbers:($g|map(.[0])),temp:($g|map(.[1])),fan:($g|map(.[2]))}
    ' <<< "$sample"
}
if stats=$(z0_stats); then
    khs=$(jq -r '.hs|add/1000' <<< "$stats")
else
    stats=null
    khs=0
fi
