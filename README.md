# serving-siren

A dependency-free HTTP inference server in Rust with dynamic batching, a toy linear model,
Prometheus metrics, graceful shutdown, and hardened Docker/Kubernetes/Helm deployment
manifests.

## Why this exists

Serving systems are often hidden behind a framework and a cluster. This project keeps the
request path visible:

- a small HTTP/1.1 parser and JSON parser written in-repo;
- a background batching worker with max batch size and max wait;
- latency-sensitive request/response plumbing with bounded bodies;
- Prometheus text metrics and health/readiness endpoints;
- Docker, Compose, plain Kubernetes, and a Helm chart with non-root/read-only defaults.

The model is a deterministic linear map. This is an inference-systems demonstration, not
a language model server.

## Architecture

```text
TcpListener -> thread pool -> HTTP parser -> router
                                   |
                                   v
                         dynamic batcher (max size / wait)
                                   |
                                   v
                            toy linear model
                                   |
                                   v
                     JSON response + metrics counters
```

Endpoints:

| Method | Path | Purpose |
|--------|------|---------|
| GET | `/healthz` | liveness |
| GET | `/readyz` | readiness |
| GET | `/metrics` | Prometheus text |
| GET | `/v1/info` | input/output dimensions |
| POST | `/v1/predict` | `{"input":[numbers]}` -> `{"output":[numbers]}` |

The server closes each connection after one request. Request lines are limited to 8 KiB,
headers to 32 entries, and bodies to 64 KiB.

## Build

Requirements: Rust 1.75 or newer. No external crates.

```bash
cargo build --release
cargo test
cargo run --release --bin bench
```

## Usage

```bash
# Create a deterministic model
cargo run --release -- gen-model --out demo.model --input-dim 8 --output-dim 4 --seed 42

# Serve it
cargo run --release -- serve --model demo.model --addr 127.0.0.1:8080 \
  --max-batch 8 --max-wait-ms 5

# Requests
curl -s http://127.0.0.1:8080/healthz
curl -s http://127.0.0.1:8080/v1/info
curl -s -X POST http://127.0.0.1:8080/v1/predict \
  -H 'Content-Type: application/json' \
  -d '{"input":[1,2,3,4,5,6,7,8]}'
curl -s http://127.0.0.1:8080/metrics
```

Example output is **illustrative** and was not produced by running the code:

```text
$ curl -s http://127.0.0.1:8080/v1/info
{"input_dim":8,"output_dim":4}

$ curl -s -X POST http://127.0.0.1:8080/v1/predict -d '{"input":[1,2,3,4,5,6,7,8]}'
{"output":[...]}
```

## Containers and Kubernetes

```bash
docker build -t serving-siren:0.1.0 .
docker run --rm -p 8080:8080 serving-siren:0.1.0
docker compose up --build
```

Kubernetes:

```bash
kubectl apply -f k8s/
```

Helm:

```bash
helm lint helm/serving-siren
helm template serving-siren helm/serving-siren
helm install serving-siren helm/serving-siren
```

These commands are documented for a future operator; they were not executed during
authoring. The image reference in plain manifests is a local `serving-siren:0.1.0`; publish it
to your registry before applying in a cluster.

Deployment defaults:

- non-root user `10001`, `runAsNonRoot`, no privilege escalation;
- read-only root filesystem, all capabilities dropped, `RuntimeDefault` seccomp;
- ClusterIP service only;
- CPU/memory requests and limits, liveness and readiness probes;
- model mounted from a read-only ConfigMap (no hostPath mounts, no secrets);
- PodDisruptionBudget `minAvailable: 1`;
- no service account token automount.

## Tests

```bash
cargo test
```

Coverage includes HTTP parsing and malformed requests, JSON round-trips, batcher output
shape, metrics rendering, health/404 responses, successful prediction, and bad-input
rejection. Tests were authored but not executed in the authoring environment; no pass
claim is made.

## Benchmarks

```bash
cargo run --release --bin bench
```

A sequential load generator runs 2,000 local POST requests and prints requests/sec plus
p50/p95 latency. It is a single-connection-at-a-time client, not a production load test.
No numbers are checked in.

## Limitations

- The model is a tiny linear map, not a neural network.
- HTTP/1.1 only, one request per connection, no TLS, no chunked encoding, no keep-alive.
- No authentication, rate limiting, or multi-tenant isolation.
- The thread pool size (4) and limits are fixed in code.
- JSON support is a minimal subset with ASCII-oriented string handling; no `\u` escapes.
- Batching uses a single worker and one model instance.
- Metrics are in-process counters, not a full observability stack.

## Future work

- Keep-alive and chunked request bodies.
- Configurable worker counts and per-route limits.
- Real model backends and request validation schemas.
- OpenTelemetry traces and structured logs.
- Autoscaling and PodDisruptionBudget tuning.

## Project status

Initial implementation. Source, tests, benchmarks, documentation, and deployment manifests
were authored without building, running, or deploying anything. CI compiles and tests on
push. All example outputs are illustrative.

## License

MIT. See [LICENSE](LICENSE).
