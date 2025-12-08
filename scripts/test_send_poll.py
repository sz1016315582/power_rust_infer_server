#!/usr/bin/env python3
"""
Improved test sender: sends /picAnalyse then polls the server for the specific requestId
until result appears or timeout. This helps when background processing or callbacks take longer.
"""
import requests, json, uuid, time

RUST_URL = 'http://localhost:9100/picAnalyse'
QUERY_URL = 'http://localhost:9100/picAnalyseRetNotify'
CALLBACK = 'http://localhost:8091/receive'

if __name__ == '__main__':
    reqid = 'req-' + uuid.uuid4().hex[:8]
    payload = {
        "requestId": reqid,
        "requestHostIp": "localhost",
        "requestHostPort": "8091",
        "callbackUrl": CALLBACK,
        "objectList": [
            {"objectId": "o1", "type": "hxq_gytps", "imagePathList": ["images/01.jpg"]}
        ]
    }

    print('Sending payload to', RUST_URL)
    r = requests.post(RUST_URL, json=payload)
    print('POST ->', r.status_code, r.text)

    # Poll for result
    timeout = 15
    interval = 1
    elapsed = 0
    print(f'Polling for result up to {timeout}s...')
    found = False
    while elapsed < timeout:
        try:
            resp = requests.post(QUERY_URL, json={"requestId": reqid}, timeout=3)
            if resp.status_code == 200:
                print('Result available:')
                print(json.dumps(resp.json(), indent=2, ensure_ascii=False))
                found = True
                break
            elif resp.status_code == 404:
                print(f'Not ready yet (404). waited {elapsed}s')
            else:
                print('Query returned', resp.status_code, resp.text)
        except Exception as e:
            print('Query error:', e)
        time.sleep(interval)
        elapsed += interval

    if not found:
        print('Timed out waiting for result. You should check:')
        print('- Is the Rust server running on port 9100?')
        print('- Is the callback receiver running on port 8091 and reachable?')
        print('- Check logs of both the Rust server and the callback receiver for errors.')

    print('Done.')
