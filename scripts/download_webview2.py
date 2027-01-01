"""Resolve Microsoft's currently offered fixed x64 runtime and extract its CAB."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import urllib.request
from package_portable import sha256

SOURCE = 'https://developer.microsoft.com/en-us/microsoft-edge/webview2/'
PATTERN = r'https://msedge\.sf\.dl\.delivery\.mp\.microsoft\.com/filestreamingservice/files/[^"\s<>]+/Microsoft\.WebView2\.FixedVersionRuntime\.(\d+\.\d+\.\d+\.\d+)\.x64\.cab'
HEADERS = {'User-Agent': 'Lumen-Audio-Portable-Builder/1.0', 'Accept-Encoding': 'identity'}


def download_file(url, destination, chunk_size=8 * 1024 * 1024):
    """Resume interrupted responses, then validate the complete HTTP entity."""
    destination = Path(destination)
    partial = destination.with_suffix(destination.suffix + '.part')
    with urllib.request.urlopen(urllib.request.Request(url, method='HEAD', headers=HEADERS), timeout=45) as response:
        size = int(response.headers['Content-Length'])
    if not 0 < size <= 2_000_000_000:
        raise ValueError('Unexpected runtime download size')
    offset = partial.stat().st_size if partial.exists() else 0
    if offset > size:
        raise ValueError('Partial runtime is larger than the server entity')
    deadline, failures = time.monotonic() + 1200, 0
    while offset < size:
        if time.monotonic() > deadline:
            raise TimeoutError('Runtime download exceeded 20 minutes; rerun to resume')
        start, end = offset, min(offset + chunk_size, size) - 1
        request = urllib.request.Request(url, headers={**HEADERS, 'Range': f'bytes={start}-{end}'})
        try:
            with urllib.request.urlopen(request, timeout=45) as response:
                if response.status == 206:
                    content_range = re.fullmatch(r'bytes (\d+)-(\d+)/(\d+)', response.headers.get('Content-Range', ''))
                    if not content_range or tuple(map(int, content_range.groups())) != (start, end, size):
                        raise ValueError('Server returned an unexpected byte range')
                    remaining = end - start + 1
                elif response.status == 200 and start == 0:
                    remaining = size
                else:
                    raise ValueError('Server did not honor the resumed download range')
                with partial.open('ab') as output:
                    while remaining:
                        data = response.read(min(1024 * 1024, remaining))
                        if not data:
                            raise EOFError('Runtime response ended before Content-Length')
                        output.write(data)
                        remaining -= len(data)
            offset = partial.stat().st_size
            failures = 0
        except (OSError, EOFError) as error:
            offset = partial.stat().st_size if partial.exists() else 0
            failures = 0 if offset > start else failures + 1
            if failures >= 5:
                raise RuntimeError('Runtime download failed repeatedly; rerun to resume') from error
            print(f'Resuming WebView2 at {offset}/{size} bytes: {error}', file=sys.stderr, flush=True)
            time.sleep(min(failures + 1, 3))
    if partial.stat().st_size != size:
        raise ValueError('Runtime Content-Length mismatch')
    partial.rename(destination)


def validate_cab(path):
    import struct
    with Path(path).open('rb') as source:
        header = source.read(36)
    if len(header) != 36 or header[:4] != b'MSCF':
        raise ValueError('Download is not a Microsoft cabinet')
    cabinet_size = struct.unpack_from('<I', header, 8)[0]
    # Signed CABs may append an Authenticode signature after the cabinet.
    if not 36 <= cabinet_size <= Path(path).stat().st_size:
        raise ValueError('Truncated Microsoft cabinet')


def runtime_url(page):
    page = page.replace('\\u002F', '/').replace('\\/', '/')
    matches = [(tuple(map(int, match.group(1).split('.'))), match.group()) for match in re.finditer(PATTERN, page)]
    if not matches:
        raise ValueError('No Microsoft fixed x64 runtime found on official download page')
    return max(matches)[1]


def download(destination):
    destination = Path(destination).resolve()
    destination.mkdir(parents=True, exist_ok=True)
    page = urllib.request.urlopen(SOURCE, timeout=30).read(2_000_000).decode('utf-8')
    url = runtime_url(page)
    receipt = destination / 'download.json'
    if receipt.exists() and json.loads(receipt.read_text())['url'] != url:
        raise ValueError('Offered runtime changed; use a new destination')
    receipt.write_text(json.dumps({'url': url}))
    cab = destination / 'runtime.cab'
    if not cab.exists():
        download_file(url, cab)
    validate_cab(cab)
    digest = sha256(cab)
    unpacked = destination / 'unpacked'
    if unpacked.exists():
        raise FileExistsError(f'Extraction already exists; use a clean destination: {unpacked}')
    unpacked.mkdir()
    if sys.platform == 'win32':
        subprocess.run(['expand.exe', str(cab), '-F:*', str(unpacked)], check=True, timeout=180)
    else:
        if shutil.which('cabextract'):
            command = ['cabextract', '-q', '-d', str(unpacked), str(cab)]
        else:
            command = ['7zz', 'x', '-y', '-o' + str(unpacked), str(cab)]
        subprocess.run(command, check=True, stdout=subprocess.DEVNULL, timeout=180)
    candidates = list(unpacked.rglob('msedgewebview2.exe'))
    if len(candidates) != 1:
        raise ValueError('Fixed runtime must have one root executable')
    root = candidates[0].parent
    metadata = {'page': SOURCE, 'url': url, 'cab_sha256': digest}
    (root / 'LUMEN-RUNTIME-SOURCE.json').write_text(json.dumps(metadata, indent=2))
    print(root)
    return root


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('destination', type=Path)
    download(parser.parse_args().destination)
