#!/usr/bin/env python3
"""ZB mirror: static files + signed OSS manifest, per-IP quota.

Routes:
  GET /update-signed.json  -> manifest whose file URLs are short-lived
                              presigned OSS links (quota-gated)
  GET /<file>              -> local static copy (quota-gated fallback)
"""
import json
import os
import re
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import unquote

try:
    import oss2
except ImportError:  # static mode only
    oss2 = None

ROOT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else '/opt/zb')
PORT = int(sys.argv[2] if len(sys.argv) > 2 else 8082)
CHUNK = 256 * 1024
RANGE_RE = re.compile(r'bytes=(\d*)-(\d*)')

WINDOW = 300
MAX_SESSIONS = 10
SESSION_GAP = 60
MAX_BYTES = 40 * 1024 * 1024
SIGN_TTL = 600

OSS_ENDPOINT = os.environ.get('ZB_OSS_ENDPOINT', 'https://oss-cn-beijing.aliyuncs.com')
OSS_BUCKET = os.environ.get('ZB_OSS_BUCKET', 'zbbin-launcher')
OSS_AK_ID = os.environ.get('ZB_OSS_AK_ID', '')
OSS_AK_SECRET = os.environ.get('ZB_OSS_AK_SECRET', '')

_quota = {}
_quota_lock = threading.Lock()
_oss_lock = threading.Lock()
_oss_bucket = None


def allow(ip, nbytes):
    now = time.time()
    with _quota_lock:
        rec = _quota.get(ip)
        if rec is None or now - rec['start'] > WINDOW:
            rec = {'start': now, 'sessions': 0, 'last': now, 'bytes': 0}
            _quota[ip] = rec
        if rec['sessions'] >= MAX_SESSIONS or rec['bytes'] + nbytes > MAX_BYTES:
            return False, max(1, int(rec['start'] + WINDOW - now))
        if now - rec['last'] > SESSION_GAP:
            rec['sessions'] += 1
        rec['last'] = now
        rec['bytes'] += nbytes
        return True, 0


def oss():
    global _oss_bucket
    with _oss_lock:
        if _oss_bucket is None:
            auth = oss2.Auth(OSS_AK_ID, OSS_AK_SECRET)
            _oss_bucket = oss2.Bucket(auth, OSS_ENDPOINT, OSS_BUCKET)
        return _oss_bucket


def signed_manifest():
    with open(os.path.join(ROOT, 'update-server.json')) as handle:
        manifest = json.load(handle)
    bucket = oss()
    for name, meta in manifest['files'].items():
        meta['url'] = bucket.sign_url('GET', name, SIGN_TTL)
    return manifest


class Handler(BaseHTTPRequestHandler):
    server_version = 'zb-static/1.2'

    def translate(self):
        path = unquote(self.path.split('?')[0])
        if path == '/':
            return None
        full = os.path.abspath(os.path.join(ROOT, path.lstrip('/')))
        if not full.startswith(ROOT + os.sep):
            return None
        return full if os.path.isfile(full) else None

    def do_HEAD(self):
        self.serve(True)

    def do_GET(self):
        self.serve(False)

    def reply(self, status, body, content_type='application/json', extra=None):
        self.send_response(status)
        self.send_header('Content-Type', content_type)
        self.send_header('Content-Length', str(len(body)))
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.end_headers()
        self.wfile.write(body)

    def serve(self, head_only):
        path = unquote(self.path.split('?')[0])
        ip = self.client_address[0]

        if path == '/update-signed.json':
            if not head_only:
                if oss2 is None or not OSS_AK_ID or not OSS_AK_SECRET:
                    self.reply(503, b'oss not configured\n', 'text/plain; charset=utf-8')
                    return
                try:
                    manifest = signed_manifest()
                except Exception as exc:  # noqa: BLE001
                    self.reply(502, ('sign failed: %s\n' % exc).encode(), 'text/plain; charset=utf-8')
                    return
                total = sum(meta.get('size', 0) for meta in manifest['files'].values())
                ok, retry = allow(ip, total)
                if not ok:
                    self.reply(429, b'quota exceeded\n', 'text/plain; charset=utf-8',
                               {'Retry-After': str(retry)})
                    return
                body = json.dumps(manifest, indent=2).encode()
                self.reply(200, body)
                return
            self.reply(200, b'{}')
            return

        full = self.translate()
        if not full:
            self.send_error(404)
            return

        size = os.path.getsize(full)
        start, end, status = 0, size - 1, 200
        rng = self.headers.get('Range')
        if rng:
            m = RANGE_RE.fullmatch(rng.strip())
            if m:
                if m.group(1):
                    start = int(m.group(1))
                    end = int(m.group(2)) if m.group(2) else size - 1
                elif m.group(2):
                    start = max(0, size - int(m.group(2)))
                end = min(end, size - 1)
                if start > end or start >= size:
                    self.send_response(416)
                    self.send_header('Content-Range', 'bytes */%d' % size)
                    self.end_headers()
                    return
                status = 206

        length = end - start + 1
        if not head_only:
            ok, retry = allow(ip, length)
            if not ok:
                self.reply(429, b'quota exceeded\n', 'text/plain; charset=utf-8',
                           {'Retry-After': str(retry)})
                return

        self.send_response(status)
        self.send_header('Content-Type', 'application/octet-stream')
        self.send_header('Accept-Ranges', 'bytes')
        self.send_header('Content-Length', str(length))
        if status == 206:
            self.send_header('Content-Range', 'bytes %d-%d/%d' % (start, end, size))
        self.send_header('Cache-Control', 'public, max-age=300')
        self.end_headers()
        if head_only:
            return

        with open(full, 'rb') as handle:
            handle.seek(start)
            remaining = length
            while remaining > 0:
                data = handle.read(min(CHUNK, remaining))
                if not data:
                    break
                try:
                    self.wfile.write(data)
                except (BrokenPipeError, ConnectionResetError):
                    return
                remaining -= len(data)

    def log_message(self, fmt, *args):
        sys.stderr.write('%s - %s\n' % (self.address_string(), fmt % args))


if __name__ == '__main__':
    os.chdir(ROOT)
    server = ThreadingHTTPServer(('0.0.0.0', PORT), Handler)
    server.daemon_threads = True
    server.serve_forever()
