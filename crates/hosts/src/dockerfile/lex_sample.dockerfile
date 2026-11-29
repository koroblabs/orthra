# syntax=docker/dockerfile:1
# escape=\
# A comment here
FROM golang:1.22 AS builder
# Another comment.
WORKDIR /app
RUN go build ./...

FROM scratch as runtime
COPY --from=builder /app /app
# The last comment.
ARG VERSION
