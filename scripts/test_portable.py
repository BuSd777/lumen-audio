import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import struct
import tempfile
import threading
import unittest
import zipfile
from package_portable import package
from download_webview2 import download_file, runtime_url, validate_cab


def pe(path, machine=0x8664):
    data = bytearray(128)
    data[:2] = b'MZ'
    struct.pack_into('<I', data, 0x3c, 64)
    data[64:68] = b'PE\0\0'
    struct.pack_into('<H', data, 68, machine)
    path.write_bytes(data)


class PortableTests(unittest.TestCase):
    def test_download_resumes_ranges_and_rejects_truncated_cab(self):
        payload = bytearray(180)
        payload[:4] = b'MSCF'
        struct.pack_into('<I', payload, 8, len(payload))
        ranges = []
        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass
            def do_HEAD(self):
                self.send_response(200)
                self.send_header('Content-Length', str(len(payload)))
                self.end_headers()
            def do_GET(self):
                start, end = map(int, self.headers['Range'].removeprefix('bytes=').split('-'))
                ranges.append((start, end))
                self.send_response(206)
                self.send_header('Content-Range', f'bytes {start}-{end}/{len(payload)}')
                self.end_headers()
                self.wfile.write(payload[start:end + 1])
        with ThreadingHTTPServer(('127.0.0.1', 0), Handler) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                with tempfile.TemporaryDirectory() as temp:
                    output = Path(temp) / 'runtime.cab'
                    output.with_suffix('.cab.part').write_bytes(payload[:40])
                    download_file(f'http://127.0.0.1:{server.server_port}/runtime', output, chunk_size=64)
                    self.assertEqual(output.read_bytes(), payload)
                    self.assertEqual(ranges[0][0], 40)
                    validate_cab(output)
                    output.write_bytes(payload[:40])
                    with self.assertRaisesRegex(ValueError, 'Truncated'):
                        validate_cab(output)
            finally:
                server.shutdown()
                thread.join()
    def test_zip_layout_checksums_and_no_existing_data(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            pe(root / 'app.exe')
            runtime = root / 'runtime'
            runtime.mkdir()
            pe(runtime / 'msedgewebview2.exe')
            for name in ['icudtl.dat', 'msedge.dll']:
                (runtime / name).write_bytes(b'test')
            (root / 'data').mkdir()
            (root / 'data/private.json').write_text('must not ship')
            archive = package(root / 'app.exe', runtime, root / 'out.zip')
            with zipfile.ZipFile(archive) as zipped:
                names = zipped.namelist()
                self.assertTrue(any(n.endswith('/portable.flag') for n in names))
                self.assertFalse(any(n.endswith('private.json') for n in names))
                checksums = json.loads(zipped.read(next(n for n in names if n.endswith('SHA256SUMS.json'))))
                self.assertEqual(len(checksums), 4)
            with self.assertRaises(FileExistsError):
                package(root / 'app.exe', runtime, archive)
            pe(root / 'app.exe', 0x14c)
            with self.assertRaises(ValueError):
                package(root / 'app.exe', runtime, root / 'bad.zip')

    def test_official_runtime_discovery_uses_numeric_versions_and_x64(self):
        base = 'https://msedge.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/id/'
        page = ' '.join(base + 'Microsoft.WebView2.FixedVersionRuntime.' + v + '.cab' for v in ['99.0.0.1.x64', '100.0.0.1.x64', '101.0.0.1.arm64'])
        self.assertIn('100.0.0.1.x64', runtime_url(page.replace('/', '\\u002F')))


if __name__ == '__main__':
    unittest.main()
