# syntax=docker/dockerfile:1

FROM rust:1.83-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --no-create-home serving-siren
COPY --from=build /src/target/release/serving-siren /usr/local/bin/serving-siren
COPY --from=build /src/models/demo.model /opt/serving-siren/demo.model
USER 10001
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/serving-siren"]
CMD ["serve", "--model", "/opt/serving-siren/demo.model", "--addr", "0.0.0.0:8080"]
