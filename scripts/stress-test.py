#!/usr/bin/env python3
"""
MURO Stress Test Script
Generates various attack patterns to test protection mechanisms
"""

import asyncio
import aiohttp
import time
import random
import argparse
from typing import List, Dict
import statistics

class MuroStressTest:
    def __init__(self, target_url: str, concurrency: int = 100):
        self.target_url = target_url
        self.concurrency = concurrency
        self.results = []

    async def make_request(self, session: aiohttp.ClientSession, path: str = "/",
                          headers: Dict = None, payload: str = None) -> Dict:
        """Make a single HTTP request"""
        start = time.time()
        try:
            method = 'POST' if payload else 'GET'
            async with session.request(method, f"{self.target_url}{path}",
                                      headers=headers, data=payload,
                                      timeout=aiohttp.ClientTimeout(total=10)) as resp:
                await resp.read()
                elapsed = time.time() - start
                return {
                    'status': resp.status,
                    'time': elapsed,
                    'success': True
                }
        except Exception as e:
            return {
                'status': 0,
                'time': time.time() - start,
                'success': False,
                'error': str(e)
            }

    async def legitimate_traffic_test(self, duration: int = 60):
        """Simulate legitimate user traffic"""
        print(f"\n🟢 Test 1: Legitimate Traffic ({duration}s)")
        print("-" * 50)

        paths = ['/', '/api/users', '/api/products', '/about', '/contact']
        user_agents = [
            'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36',
            'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36',
            'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36',
        ]

        async with aiohttp.ClientSession() as session:
            start_time = time.time()
            tasks = []

            while time.time() - start_time < duration:
                path = random.choice(paths)
                headers = {'User-Agent': random.choice(user_agents)}

                task = self.make_request(session, path, headers)
                tasks.append(task)

                if len(tasks) >= self.concurrency:
                    results = await asyncio.gather(*tasks)
                    self.results.extend(results)
                    tasks = []

                await asyncio.sleep(random.uniform(0.1, 0.5))

            if tasks:
                results = await asyncio.gather(*tasks)
                self.results.extend(results)

        self.print_results()

    async def http_flood_test(self, duration: int = 30):
        """Simulate HTTP flood attack"""
        print(f"\n🔴 Test 2: HTTP Flood Attack ({duration}s)")
        print("-" * 50)

        async with aiohttp.ClientSession() as session:
            start_time = time.time()
            tasks = []

            while time.time() - start_time < duration:
                task = self.make_request(session, '/')
                tasks.append(task)

                if len(tasks) >= self.concurrency * 2:
                    results = await asyncio.gather(*tasks)
                    self.results.extend(results)
                    tasks = []

            if tasks:
                results = await asyncio.gather(*tasks)
                self.results.extend(results)

        self.print_results()

    async def malicious_payload_test(self):
        """Test WAF with malicious payloads"""
        print(f"\n🟡 Test 3: Malicious Payload Test")
        print("-" * 50)

        payloads = [
            ("SQL Injection", "?id=1' OR '1'='1"),
            ("XSS", "?q=<script>alert('xss')</script>"),
            ("Path Traversal", "../../etc/passwd"),
            ("Command Injection", "?cmd=; ls -la"),
        ]

        async with aiohttp.ClientSession() as session:
            for name, payload in payloads:
                result = await self.make_request(session, payload)
                status = "✅ BLOCKED" if result['status'] == 403 else "❌ ALLOWED"
                print(f"{name}: {status} (HTTP {result['status']})")

    async def bot_traffic_test(self, duration: int = 30):
        """Simulate bot traffic"""
        print(f"\n🤖 Test 4: Bot Traffic ({duration}s)")
        print("-" * 50)

        bot_agents = [
            'curl/7.68.0',
            'python-requests/2.28.0',
            'Scrapy/2.7.0',
            'wget/1.20.3',
        ]

        async with aiohttp.ClientSession() as session:
            start_time = time.time()
            tasks = []

            while time.time() - start_time < duration:
                headers = {'User-Agent': random.choice(bot_agents)}
                task = self.make_request(session, '/', headers)
                tasks.append(task)

                if len(tasks) >= self.concurrency:
                    results = await asyncio.gather(*tasks)
                    self.results.extend(results)
                    tasks = []

                # Consistent timing (bot behavior)
                await asyncio.sleep(0.1)

            if tasks:
                results = await asyncio.gather(*tasks)
                self.results.extend(results)

        self.print_results()

    def print_results(self):
        """Print test results"""
        if not self.results:
            return

        successful = [r for r in self.results if r['success']]
        failed = [r for r in self.results if not r['success']]

        status_codes = {}
        for r in successful:
            status = r['status']
            status_codes[status] = status_codes.get(status, 0) + 1

        response_times = [r['time'] for r in successful]

        print(f"\nTotal Requests: {len(self.results)}")
        print(f"Successful: {len(successful)}")
        print(f"Failed: {len(failed)}")
        print(f"\nStatus Codes:")
        for code, count in sorted(status_codes.items()):
            print(f"  {code}: {count}")

        if response_times:
            print(f"\nResponse Times:")
            print(f"  Min: {min(response_times):.3f}s")
            print(f"  Max: {max(response_times):.3f}s")
            print(f"  Avg: {statistics.mean(response_times):.3f}s")
            print(f"  Median: {statistics.median(response_times):.3f}s")

        self.results = []  # Clear for next test

async def main():
    parser = argparse.ArgumentParser(description='MURO Stress Test')
    parser.add_argument('--url', default='http://localhost:8080',
                       help='Target URL (default: http://localhost:8080)')
    parser.add_argument('--concurrency', type=int, default=100,
                       help='Concurrent requests (default: 100)')
    parser.add_argument('--duration', type=int, default=30,
                       help='Test duration in seconds (default: 30)')

    args = parser.parse_args()

    print("=" * 50)
    print("MURO Stress Test Suite")
    print("=" * 50)
    print(f"\nTarget: {args.url}")
    print(f"Concurrency: {args.concurrency}")
    print(f"Duration: {args.duration}s")

    tester = MuroStressTest(args.url, args.concurrency)

    # Run tests
    await tester.legitimate_traffic_test(args.duration)
    await asyncio.sleep(2)

    await tester.http_flood_test(args.duration)
    await asyncio.sleep(2)

    await tester.malicious_payload_test()
    await asyncio.sleep(2)

    await tester.bot_traffic_test(args.duration)

    print("\n" + "=" * 50)
    print("✅ All tests complete!")
    print("=" * 50)

if __name__ == '__main__':
    asyncio.run(main())
