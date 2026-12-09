FROM debian:bookworm-slim

ARG DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        bash ca-certificates coreutils curl gawk git grep jq procps ripgrep sed \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --uid 1000 --shell /bin/bash agent

COPY assets/opencode-linux-arm64.tar.gz /tmp/opencode.tar.gz
RUN tar -xzf /tmp/opencode.tar.gz -C /usr/local/bin opencode \
    && chmod 0755 /usr/local/bin/opencode \
    && rm /tmp/opencode.tar.gz

COPY assets/contexture-aarch64-unknown-linux-musl /usr/local/bin/ctx
RUN chmod 0755 /usr/local/bin/ctx

COPY overlay /opt/sandbox/overlay
COPY models.json /opt/sandbox/models.json
COPY sandbox-init.sh /usr/local/bin/sandbox-init
COPY neutral-record.sh /usr/local/bin/neutral-record
RUN chmod 0755 /usr/local/bin/sandbox-init /usr/local/bin/neutral-record \
    && mkdir -p /sandbox/ws /out /home/agent/.cache/opencode \
    && cp /opt/sandbox/models.json /home/agent/.cache/opencode/models.json \
    && chown -R agent:agent /sandbox /out /home/agent

USER agent
WORKDIR /sandbox/ws
ENTRYPOINT ["/usr/local/bin/sandbox-init"]
CMD ["sleep", "infinity"]
