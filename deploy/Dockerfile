FROM ghcr.io/xtls/xray-core@sha256:9812e382e229e9ed63fd179bf1a4e3fe244c12ff3ae4fd8128745d79c87575ab AS core
FROM alpine@sha256:469c9ea410b9215eaee7976ba6c0639039b444be8e5d638f7abbada189971eb2
COPY --from=core /usr/local/bin/xray /usr/local/bin/xray
COPY --from=core /usr/local/share/xray /usr/local/share/xray
COPY run.sh /run.sh
ENTRYPOINT ["/bin/sh", "/run.sh"]
