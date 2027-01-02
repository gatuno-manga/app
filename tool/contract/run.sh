#!/usr/bin/env bash
# Runs the contract test: the crates of the app against a real api in containers of its own.
#
#   tool/contract/run.sh [--record] [ref]
#
# `ref` is a tag, branch or commit of gatuno-manga/api (default: the file `api-version` beside
# this script). The image is built from the source once and kept for the next run; everything else has a name of this run, takes a free
# port on loopback and is removed at the end, whatever happened. No .env file is read or written:
# every value is test data below. `--record` writes the answers the fixtures of the crates come
# from into crates/testkit/recorded/ in place of running the test.
set -euo pipefail

record=false
if [ "${1:-}" = --record ]; then
    record=true
    shift
fi
here=$(cd "$(dirname "$0")" && pwd)
ref=${1:-$(cat "$here/api-version")}
root=$(cd "$here/../.." && pwd)
run=gatuno-contract-$$
image=gatuno-contract-api:${ref//\//-}
logs=$root/target/contract

# The admin of the api, the key of its storage and the password of its database, all of this run.
secret="Contract#$(od -An -N12 -tx1 /dev/urandom | tr -d ' \n')"
admin=admin@example.com

cleanup() {
    local status=$?
    trap - EXIT
    if [ "$status" -ne 0 ]; then
        mkdir -p "$logs"
        docker logs "$run-api" >"$logs/api.log" 2>&1 || true
        echo "contract: failed; the log of the api is $logs/api.log" >&2
    fi
    docker ps -aq --filter "label=$run" | xargs -r docker rm -fv >/dev/null 2>&1 || true
    docker network rm "$run" >/dev/null 2>&1 || true
    exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

start() { # start <name> <docker run arguments>
    local name=$1
    shift
    docker run -dq --name "$run-$name" --label "$run" --network "$run" --network-alias "$name" "$@" >/dev/null
}

port_of() { docker port "$run-$1" "$2" | head -n1 | sed 's/.*://'; }

if ! docker image inspect "$image" >/dev/null 2>&1; then
    echo "contract: building the api at $ref (several minutes, once)"
    DOCKER_BUILDKIT=1 docker build -q -t "$image" -f Dockerfile.prod \
        "https://github.com/gatuno-manga/api.git#$ref" >/dev/null
fi

echo "contract: starting the api at $ref"
docker network create --label "$run" "$run" >/dev/null
start mysql -e MYSQL_ROOT_PASSWORD="$secret" -e MYSQL_DATABASE=gatuno -e MYSQL_USER=gatuno \
    -e MYSQL_PASSWORD="$secret" mysql:8.4 --mysql-native-password=ON --authentication-policy=mysql_native_password
start redis redis:7.4-alpine
start kafka -e KAFKA_NODE_ID=1 -e KAFKA_PROCESS_ROLES=broker,controller \
    -e KAFKA_LISTENERS=INTERNAL://0.0.0.0:9092,CONTROLLER://0.0.0.0:9093 \
    -e KAFKA_ADVERTISED_LISTENERS=INTERNAL://kafka:9092 -e KAFKA_CONTROLLER_LISTENER_NAMES=CONTROLLER \
    -e KAFKA_LISTENER_SECURITY_PROTOCOL_MAP=INTERNAL:PLAINTEXT,CONTROLLER:PLAINTEXT \
    -e KAFKA_INTER_BROKER_LISTENER_NAME=INTERNAL -e KAFKA_CONTROLLER_QUORUM_VOTERS=1@localhost:9093 \
    -e KAFKA_OFFSETS_TOPIC_REPLICATION_FACTOR=1 -e KAFKA_TRANSACTION_STATE_LOG_REPLICATION_FACTOR=1 \
    -e KAFKA_TRANSACTION_STATE_LOG_MIN_ISR=1 -e KAFKA_GROUP_INITIAL_REBALANCE_DELAY_MS=0 \
    -e KAFKA_NUM_PARTITIONS=1 apache/kafka:4.0.2
start meilisearch -e MEILI_NO_ANALYTICS=true getmeili/meilisearch:v1.12
start storage -p 127.0.0.1::9000 -e RUSTFS_VOLUMES=/data -e RUSTFS_ADDRESS=0.0.0.0:9000 \
    -e RUSTFS_ACCESS_KEY=contract -e RUSTFS_SECRET_KEY="$secret" rustfs/rustfs:latest@sha256:2b7ab5b97481d4670de29826b09999ec809ad94e1825cec39642023477742620
# The broker asks the api who may connect and subscribe, as in the compose file of the api.
docker create -q --name "$run-broker" --label "$run" --network "$run" --network-alias broker \
    -p 127.0.0.1::1883 emqx/emqx:5.8.0 >/dev/null
docker cp -q "$here/emqx.hocon" "$run-broker:/opt/emqx/data/configs/cluster.hocon"
docker start "$run-broker" >/dev/null

storage=http://127.0.0.1:$(port_of storage 9000)
broker=$(port_of broker 1883)
# It stops when a topic of Kafka does not exist yet, which its first try creates: `on-failure`, as
# in its compose file. An access token lives for 20 s, so the test meets expired ones.
start api -p 127.0.0.1::3000 --restart on-failure:10 -e NODE_ENV=production \
    -e DB_TYPE=mysql -e DB_HOST=mysql -e DB_PORT=3306 -e DB_NAME=gatuno -e DB_USER=gatuno -e DB_PASS="$secret" \
    -e REDIS_HOST=redis -e KAFKA_HOST=kafka -e NANOMQ_HOST=broker -e NANOMQ_PUBLIC_PORT="$broker" \
    -e API_URL=http://localhost -e APP_URL=http://localhost -e ALLOWED_URL=http://localhost \
    -e JWT_ACCESS_EXPIRATION=20s -e JWT_ACCESS_SECRET="$secret-access" -e JWT_REFRESH_SECRET="$secret-refresh" \
    -e MFA_ENCRYPTION_SECRET="$secret-mfa" -e USERADMIN_EMAIL="$admin" -e USERADMIN_PASSWORD="$secret" \
    -e RUSTFS_ENDPOINT=http://storage:9000 -e RUSTFS_PUBLIC_URL="$storage" \
    -e RUSTFS_ACCESS_KEY_ID=contract -e RUSTFS_SECRET_ACCESS_KEY="$secret" \
    -e BOOK_UPDATE_ENABLED=false -e IMAGE_REPROCESSING_ENABLED=false -e HEALTH_READINESS_HEAP_LIMIT_MB=2000 \
    "$image"

# The published port changes when the container starts again.
ready() { curl -sf -o /dev/null "http://127.0.0.1:$(port_of api 3000 2>/dev/null)/api/health/readiness"; }
# The first start can answer and then stop on that missing topic, so it has to answer twice.
for _ in $(seq 120); do
    if ready && sleep 3 && ready; then break; fi
    sleep 1
done
ready || { echo "contract: the api did not start" >&2; exit 1; }

docker run --rm -i --label "$run" --network "$run" -e SECRET="$secret" --entrypoint /usr/local/bin/node \
    "$image" - <"$here/seed.js"

export CONTRACT_API="http://127.0.0.1:$(port_of api 3000)/api"
export CONTRACT_BROKER="$broker" CONTRACT_ADMIN="$admin" CONTRACT_SECRET="$secret"
cd "$root"
if $record; then
    python3 -I "$here/record.py" "$ref" crates/testkit/recorded
else
    cargo test --locked -p gatuno-ffi --test contract -- --ignored --test-threads=1
fi
