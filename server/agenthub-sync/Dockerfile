FROM python:3.12-alpine

WORKDIR /app
COPY agenthub_sync /app/agenthub_sync

RUN adduser -D -h /data agenthubsync \
    && mkdir -p /data \
    && chown -R agenthubsync:agenthubsync /data

USER agenthubsync

ENV AGENTHUB_SYNC_HOST=0.0.0.0 \
    AGENTHUB_SYNC_PORT=9446 \
    AGENTHUB_SYNC_DATA=/data \
    AGENTHUB_MAX_SKILL_MB=50 \
    AGENTHUB_MAX_TOTAL_MB=1024

EXPOSE 9446

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
  CMD python3 -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:9446/v1/health', timeout=3)"

CMD ["python3", "-m", "agenthub_sync"]
