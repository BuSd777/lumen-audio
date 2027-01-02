"""Package a real x64 PE and a fixed WebView2 runtime; never include user data."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import zipfile


def sha256(path):
    with Path(path).open('rb') as source:
        return hashlib.file_digest(source, 'sha256').hexdigest()


def pe_machine(path):
    with Path(path).open('rb') as source:
        if source.read(2) != b'MZ':
            raise ValueError(f'Not a PE executable: {path}')
        source.seek(0x3C)
        offset = struct.unpack('<I', source.read(4))[0]
        source.seek(offset)
        if source.read(4) != b'PE\0\0':
            raise ValueError(f'Invalid PE signature: {path}')
        return struct.unpack('<H', source.read(2))[0]


def package(executable, runtime, output, version='0.2.0'):
    executable, runtime, output = map(Path, (executable, runtime, output))
    if pe_machine(executable) != 0x8664 or pe_machine(runtime / 'msedgewebview2.exe') != 0x8664:
        raise ValueError('Portable package requires x64 application and WebView2')
    if not (runtime / 'icudtl.dat').is_file() or not (runtime / 'msedge.dll').is_file():
        raise ValueError('Incomplete fixed WebView2 runtime')
    if output.exists():
        raise FileExistsError(output)
    output.parent.mkdir(parents=True, exist_ok=True)
    prefix = f'Lumen-Audio-{version}-windows-x64-portable'
    if '/' in version or '\\' in version or '..' in version:
        raise ValueError('Invalid version')
    checksums = {}
    with zipfile.ZipFile(output, 'x', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
        def add(path, name):
            archive.write(path, f'{prefix}/{name}')
            checksums[name] = sha256(path)
        add(executable, 'Lumen-Audio-Portable.exe')
        archive.writestr(f'{prefix}/portable.flag', 'Lumen Audio portable v1\n')
        archive.writestr(f'{prefix}/data/', '')
        for path in sorted(runtime.rglob('*')):
            if path.is_symlink():
                raise ValueError(f'Runtime symlink is not allowed: {path}')
            if path.is_file():
                add(path, 'WebView2/' + path.relative_to(runtime).as_posix())
        archive.writestr(f'{prefix}/README.txt',
            'Lumen Audio Portable\n\nExtract the entire folder to a writable drive.\n'
            'Run Lumen-Audio-Portable.exe. No setup or administrator rights are required.\n'
            'Keep portable.flag, data and WebView2 next to the executable.\n'
            'Settings, library, playlists, artwork, lyrics, WebView2 profile and logs stay in data.\n'
            'Original music files stay in their selected folders; drive paths must remain reachable.\n'
            'The fixed Microsoft WebView2 runtime is included. Update the whole portable package\n'
            'for runtime security updates; preserve your existing data folder.\n'
            'The application is unsigned. Windows may show SmartScreen.\n')
        archive.writestr(f'{prefix}/SHA256SUMS.json', json.dumps(checksums, indent=2))
    with zipfile.ZipFile(output) as archive:
        if archive.testzip():
            raise ValueError('ZIP CRC verification failed')
        names = archive.namelist()
        assert f'{prefix}/data/' in names
        assert all('/data/' not in name or name.endswith('/data/') for name in names)
    digest = sha256(output)
    output.with_suffix('.zip.sha256').write_text(f'{digest}  {output.name}\n')
    return output


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--webview2', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--version', default='0.2.0')
    args = parser.parse_args()
    print(package(args.exe, args.webview2, args.output, args.version))
