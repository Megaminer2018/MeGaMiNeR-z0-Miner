#!/usr/bin/env bash
source "$(dirname "${BASH_SOURCE[0]}")/h-manifest.conf"
z0_stats() {
    local file="$CUSTOM_LOG_BASENAME.json"
    [[ -f $file ]] && (( $(date +%s) - $(stat -c %Y "$file") < 60 )) || return 1
    jq -ce --arg ver "$CUSTOM_VERSION" '
        def counter: type=="number" and isfinite and .>=0;
        def sensor: .==null or counter;
        (.hs|length) as $n |
        select(.hs_units=="hs" and $n>0 and
          all(.hs,.temp,.fan,.bus_numbers;type=="array" and length==$n) and
          all(.hs[],.bus_numbers[],.uptime,.timestamp;counter) and
          (.bus_numbers|unique|length)==$n and all(.temp[],.fan[];sensor) and
          (now - .timestamp)<60 and .timestamp<=now and
          (.ar|type)=="array" and (.ar|length)==2 and all(.ar[];counter)) |
        {hs,ar,uptime,temp,fan:(.fan|map(.//0)),bus_numbers,algo:"qpow",ver:$ver,hs_units:"hs"}
    ' "$file"
}
if stats=$(z0_stats); then
    khs=$(jq -r '.hs|add/1000' <<< "$stats")
else
    stats=null
    khs=0
fi
