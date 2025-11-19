#!/bin/bash

echo "🔥 MURO Benchmark Suite"
echo "======================="
echo ""

# Check for required tools
command -v wrk >/dev/null 2>&1 || { echo "wrk is required but not installed. Install from: https://github.com/wg/wrk"; exit 1; }

TARGET_URL="${1:-http://localhost:8080}"
DURATION="${2:-30s}"
THREADS="${3:-4}"
CONNECTIONS="${4:-100}"

echo "Configuration:"
echo "  Target: $TARGET_URL"
echo "  Duration: $DURATION"
echo "  Threads: $THREADS"
echo "  Connections: $CONNECTIONS"
echo ""

# Test 1: Basic throughput
echo "Test 1: Basic Throughput Test"
echo "------------------------------"
wrk -t$THREADS -c$CONNECTIONS -d$DURATION $TARGET_URL
echo ""

# Test 2: High concurrency
echo "Test 2: High Concurrency (1000 connections)"
echo "-------------------------------------------"
wrk -t8 -c1000 -d30s $TARGET_URL
echo ""

# Test 3: Sustained load
echo "Test 3: Sustained Load (2 minutes)"
echo "----------------------------------"
wrk -t$THREADS -c$CONNECTIONS -d2m $TARGET_URL
echo ""

# Test 4: POST requests with payload
echo "Test 4: POST Requests with Payload"
echo "----------------------------------"
wrk -t$THREADS -c$CONNECTIONS -d30s -s scripts/post.lua $TARGET_URL
echo ""

echo "Benchmark complete!"
