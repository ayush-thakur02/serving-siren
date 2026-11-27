# syntax=docker/dockerfile:1

FROM rust:1.83-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --no-create-home tinyserve
COPY --from=build /src/target/release/tinyserve /usr/local/bin/tinyserve
COPY --from=build /src/models/demo.model /opt/tinyserve/demo.model
USER 10001
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/tinyserve"]
CMD ["serve", "--model", "/opt/tinyserve/demo.model", "--addr", "0.0.0.0:8080"]
