-- POST request script for wrk

wrk.method = "POST"
wrk.body = '{"test": "data", "timestamp": "' .. os.time() .. '"}'
wrk.headers["Content-Type"] = "application/json"
