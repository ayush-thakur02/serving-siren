# serving-siren serving notes

## 1. Request lifecycle

1. The accept loop receives a TCP connection and dispatches it to a fixed four-worker
   thread pool.
2. The worker parses the request line, headers, and a bounded body.
3. The router selects an endpoint.
4. `/v1/predict` validates the JSON input vector, submits it to the batcher, and waits for
   the response.
5. The worker writes an HTTP response with `Connection: close` and returns.

## 2. Dynamic batching

The batcher owns a channel and one worker thread. Each request sends:

```text
{ input: Vec<f32>, response: Sender<Result<Vec<f32>>> }
```

The worker:

1. Blocks for the first job.
2. Collects more jobs until `max_batch` or `max_wait` expires.
3. Calls `ToyModel::predict_batch` once.
4. Sends each result back to its waiting request.

This trades a small queueing delay for larger model calls. The Go-style "max wait" is
implemented with `recv_timeout` on the remaining deadline.

## 3. HTTP subset

Supported:

- request line `METHOD PATH HTTP/1.1`;
- headers with `name: value`;
- `Content-Length` bodies up to 64 KiB;
- one response per connection.

Not supported:

- chunked transfer encoding;
- keep-alive;
- pipelining;
- TLS;
- URL query parsing;
- multipart forms.

Malformed requests receive a 400 JSON response. Unknown routes receive 404.

## 4. JSON subset

The parser supports null, booleans, finite numbers, strings with common escapes, arrays,
and objects. Unicode `\u` escapes are not decoded; this is documented as a limitation.
The response serializer emits finite numbers, escaped strings, arrays, and objects.

## 5. Metrics

`/metrics` exposes counters for requests, predictions, errors, batches, batched items, and
the largest observed batch. These are process-local atomics rendered in Prometheus text
format. There are no histograms or exemplars in the first release.

## 6. Health and readiness

- `/healthz` returns `ok` if the process is handling requests.
- `/readyz` returns `ready`. It does not currently check model or worker health beyond the
  server being alive.

## 7. Deployment security

- Container runs as UID/GID 10001, non-root.
- Root filesystem is read-only; `/tmp` is a tmpfs in Compose.
- All Linux capabilities are dropped and privilege escalation is disabled.
- Plain Kubernetes mounts the model from a read-only ConfigMap, not a host path.
- No secrets are baked into images or manifests.
- Service is ClusterIP; exposure is a separate operator decision.
- Liveness/readiness probes and a PDB are included.
- CPU/memory requests and limits are set.

## 8. Limitations and risks

- The toy model does not represent an LLM or GPU workload.
- No authentication or rate limiting; do not expose directly to the public internet.
- Batch worker failure is not restarted automatically.
- Server shutdown drains in-flight handlers through the thread pool drop, but there is no
  request deadline.
- Metrics are not persisted.
