#!/bin/sh
label=zz-scope-concluded
echo "HOOK $label point=$CTX_HOOK_POINT unit=$CTX_UNIT scope=${CTX_SCOPE:-none} form=${CTX_LOAD_FORM:-none} page=${CTX_LOAD_PAGE:-none}"
echo "$label point=$CTX_HOOK_POINT unit=$CTX_UNIT scope=${CTX_SCOPE:-none} form=${CTX_LOAD_FORM:-none} page=${CTX_LOAD_PAGE:-none}" >> marker.log
