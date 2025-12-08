#!/usr/bin/env python3
"""
Simple callback receiver for testing the Rust server's notify flow.
Run this first; it listens on port 8091 and prints any POST bodies it receives.
"""
from flask import Flask, request, jsonify
import logging

app = Flask(__name__)
logging.basicConfig(level=logging.INFO)

@app.route("/receive", methods=["POST"])
def receive():
    data = request.get_json(silent=True)
    app.logger.info("Received callback JSON: %s", data)
    # You can inspect headers or body here and return meaningful status
    return jsonify({"status": "ok", "received": True}), 200

if __name__ == '__main__':
    # Listen on 0.0.0.0 to be reachable by other processes on the host
    app.run(host='0.0.0.0', port=8091)
