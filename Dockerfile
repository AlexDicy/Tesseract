FROM scratch AS onnxruntime-amd64
ADD --checksum=sha256:bb169b7e374731730d2ae406fb39de7be4b315f413a9132efe896261c31bb503 \
    https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/onnxruntime-linux-x64-1.32.0.tgz /onnxruntime.tgz

FROM scratch AS onnxruntime-arm64
ADD --checksum=sha256:81a46251dd90da4122f4b9ceb4433f836fbc79ee1eddffca7c09033af81a1939 \
    https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/onnxruntime-linux-aarch64-1.32.0.tgz /onnxruntime.tgz

ARG TARGETARCH
FROM onnxruntime-${TARGETARCH} AS onnxruntime

FROM --platform=$BUILDPLATFORM node:26-slim AS web
WORKDIR /source
COPY web/package.json web/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci
COPY web .
COPY crates/core/src/filler_words.txt /crates/core/src/
RUN npm run build

FROM rust:1.97-slim-trixie AS build
# For the C++ library that reads barcodes.
RUN apt-get update && apt-get install --yes --no-install-recommends cmake g++ make \
    && rm -rf /var/lib/apt/lists/*
COPY --from=onnxruntime /onnxruntime.tgz /tmp/
RUN mkdir -p /image/lib /image/data /image/backups \
    && tar -xzf /tmp/onnxruntime.tgz -C /tmp \
    && cp /tmp/onnxruntime-linux-*/lib/libonnxruntime.so.1 /image/lib/libonnxruntime.so
WORKDIR /source
COPY . .
COPY --from=web /source/dist web/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/source/target \
    cargo build --release --locked --package tesseract-cli \
    && cp target/release/tesseract /image/

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /image/tesseract /usr/bin/
COPY --from=build /image/lib/ /usr/lib/tesseract/
COPY --from=build --chown=nonroot:nonroot /image/data /data
COPY --from=build --chown=nonroot:nonroot /image/backups /backups
# Returns the memory for a large photo to the system, instead of keeping about 80 MB of it.
ENV MALLOC_MMAP_THRESHOLD_=1048576 MALLOC_TRIM_THRESHOLD_=1048576
ENV ORT_DYLIB_PATH=/usr/lib/tesseract/libonnxruntime.so \
    TESSERACT_DATA_DIR=/data \
    TESSERACT_BACKUP_DIR=/backups \
    TESSERACT_LISTEN=0.0.0.0:8080
VOLUME ["/data", "/backups"]
EXPOSE 8080
HEALTHCHECK --start-period=30s CMD ["tesseract", "health"]
ENTRYPOINT ["tesseract"]
CMD ["serve"]
