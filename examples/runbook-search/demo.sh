#!/bin/sh
set -eu
cd "$(dirname "$0")"

base=http://127.0.0.1:8080
if [ ! -s .local/token ]; then
    echo 'Start ./run.sh in another terminal first.' >&2
    exit 1
fi
auth="Authorization: Bearer $(cat .local/token)"
api() {
    curl -sS --connect-timeout 5 -H "$auth" "$@"
}

status=$(api -X POST -o /dev/null -w '%{http_code}' "$base/api/v1/vector/collections/runbooks")
case "$status" in
    201|409) ;;
    *) echo "Could not create the runbooks collection (HTTP $status)." >&2; exit 1 ;;
esac

receipt=$(api -f -H 'Content-Type: application/octet-stream' --data-binary @samples/pickup.md \
    "$base/api/v1/upload?collection_id=runbooks&filename=pickup.md&pipeline=standard")
operation_id=$(printf '%s' "$receipt" | jq -er '.operation_id')
echo "Checking ingestion operation $operation_id" >&2
attempt=0
while :; do
    operation=$(api -f --max-time 5 "$base/api/v1/ingestion-operations/$operation_id")
    status=$(printf '%s' "$operation" | jq -er '.status')
    case "$status" in
        Succeeded) break ;;
        Failed) printf '%s' "$operation" | jq '.terminal_report.error' >&2; exit 1 ;;
        Accepted|Running) ;;
        *) echo "Unexpected ingestion status: $status" >&2; exit 1 ;;
    esac
    attempt=$((attempt + 1))
    if [ "$attempt" -ge 60 ]; then
        echo "Operation $operation_id is still pending. Run the demo again to resume." >&2
        exit 1
    fi
    sleep 1
done

query=${1:-Where do I reschedule a pickup?}
request=$(jq -n --arg query "$query" '{query: $query, collection_id: "runbooks", top_k: 3}')
results=$(api -f -H 'Content-Type: application/json' --data-binary "$request" "$base/api/v1/search")
printf '%s' "$results" | jq -r '.chunks[] | .indexed_chunk.chunk | "[\(.provenance.source_uri)]\n\(.text)"'
