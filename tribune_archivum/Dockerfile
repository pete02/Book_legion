FROM rust:1-trixie AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:trixie-slim
COPY --from=builder /app/target/release/tribune_archivum /usr/local/bin/tribune_archivum
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["tribune_archivum"]
CMD ["serve"]