#!/usr/bin/env python3
"""
Simple test sender: submits a /picAnalyse request to the Rust server
and waits briefly, then queries /picAnalyseRetNotify to show stored result
and callback status.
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
    print(json.dumps(payload, indent=2, ensure_ascii=False))
    r = requests.post(RUST_URL, json=payload)
    print('POST ->', r.status_code, r.text)

    # Wait a moment for the server to generate result and call back
    print('Waiting for callback to happen (2s)...')
    time.sleep(2)

    print('Querying stored results:')
    r2 = requests.get(QUERY_URL)
    print(r2.status_code)
    try:
        print(json.dumps(r2.json(), indent=2, ensure_ascii=False))
    except Exception:
        print(r2.text)
