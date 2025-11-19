#!/bin/bash

echo "⚠️  MURO DDoS Protection Test"
echo "============================="
echo ""
echo "This script simulates various DDoS attacks to test MURO's protection."
echo "Only run this against your own infrastructure!"
echo ""

TARGET_URL="${1:-http://localhost:8080}"

read -p "Are you sure you want to proceed? (yes/no): " confirm
if [ "$confirm" != "yes" ]; then
    echo "Aborted."
    exit 0
fi

echo ""
echo "Target: $TARGET_URL"
echo ""

# Test 1: HTTP Flood
echo "Test 1: HTTP Flood Attack (10,000 requests)"
echo "-------------------------------------------"
seq 1 10000 | xargs -n1 -P100 curl -s -o /dev/null -w "%{http_code}\n" $TARGET_URL | \
    sort | uniq -c | sort -rn
echo ""

# Test 2: Slowloris simulation
echo "Test 2: Slow Request Attack"
echo "---------------------------"
for i in {1..50}; do
    (curl -X POST $TARGET_URL -H "Content-Length: 1000000" --limit-rate 1 -d @- < /dev/zero 2>&1 | head -1) &
done
wait
echo "Slow attack complete"
echo ""

# Test 3: SQL Injection attempts
echo "Test 3: WAF Test - SQL Injection Attempts"
echo "-----------------------------------------"
declare -a sqli_payloads=(
    "' OR '1'='1"
    "1; DROP TABLE users--"
    "' UNION SELECT NULL--"
    "admin'--"
)

for payload in "${sqli_payloads[@]}"; do
    response=$(curl -s -o /dev/null -w "%{http_code}" "${TARGET_URL}?id=${payload}")
    echo "Payload: $payload -> HTTP $response"
done
echo ""

# Test 4: XSS attempts
echo "Test 4: WAF Test - XSS Attempts"
echo "-------------------------------"
declare -a xss_payloads=(
    "<script>alert('xss')</script>"
    "javascript:alert(1)"
    "<img src=x onerror=alert(1)>"
)

for payload in "${xss_payloads[@]}"; do
    response=$(curl -s -o /dev/null -w "%{http_code}" "${TARGET_URL}?q=${payload}")
    echo "Payload: $payload -> HTTP $response"
done
echo ""

# Test 5: Path Traversal
echo "Test 5: WAF Test - Path Traversal"
echo "---------------------------------"
declare -a traversal_payloads=(
    "../../etc/passwd"
    "..%2F..%2Fetc%2Fpasswd"
    "....//....//etc/passwd"
)

for payload in "${traversal_payloads[@]}"; do
    response=$(curl -s -o /dev/null -w "%{http_code}" "${TARGET_URL}/${payload}")
    echo "Payload: $payload -> HTTP $response"
done
echo ""

# Test 6: Rate Limiting
echo "Test 6: Rate Limiting Test (100 requests in 1 second)"
echo "-----------------------------------------------------"
for i in {1..100}; do
    curl -s -o /dev/null -w "%{http_code}\n" $TARGET_URL &
done
wait | sort | uniq -c | sort -rn
echo ""

echo "✅ DDoS Protection Test Complete!"
echo ""
echo "Check MURO logs and metrics to verify protection mechanisms."
