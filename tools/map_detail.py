"""Build the optional map layers from public-domain Natural Earth and OurAirports data."""
import argparse
import csv
import gzip
import json
import math
from collections import defaultdict
from pathlib import Path
from datetime import datetime, timezone
from shutil import copyfileobj
from urllib.request import urlopen

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('directory', nargs='?', type=Path, default=Path('target/map-data'))
parser.add_argument('--refresh', action='store_true', help='Download current source files first')
args = parser.parse_args()
root = args.directory
assets = Path(__file__).resolve().parents[1] / 'assets'
air = 'https://davidmegginson.github.io/ourairports-data/'
earth = 'https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_10m_'
sources = {'airports.csv': air + 'airports.csv', 'runways.csv': air + 'runways.csv',
           'borders.json': earth + 'admin_0_boundary_lines_land.geojson',
           'counties.json': earth + 'admin_2_counties.geojson'}
if args.refresh:
    root.mkdir(parents=True, exist_ok=True)
    for name, url in sources.items():
        print('Downloading', name, flush=True)
        temp = root / (name + '.part')
        with urlopen(url, timeout=90) as response, temp.open('wb') as dest:
            copyfileobj(response, dest)
        temp.replace(root / name)


def paths(coords):
    if coords and isinstance(coords[0][0], (int, float)):
        yield coords
    else:
        for part in coords:
            yield from paths(part)


def boundaries(file, counties=False):
    # Keep short chunks for panning. Keep one copy of shared county edges
    # and omit the exterior coastline.
    edges = set()
    data = json.loads((root / file).read_text())
    for item in data['features']:
        for line in paths(item['geometry']['coordinates']):
            chunk = []
            for a, b in zip(line, line[1:]):
                if counties:
                    edge = tuple(sorted((tuple(a), tuple(b))))
                    if edge not in edges:
                        edges.add(edge)
                        if chunk:
                            yield chunk
                            chunk = []
                        continue
                if not chunk:
                    chunk.append(a)
                chunk.append(b)
                if len(chunk) == 64:
                    yield chunk
                    chunk = []
            if chunk:
                yield chunk


def rows(name):
    with (root / name).open(encoding='utf-8-sig', newline='') as src:
        yield from csv.DictReader(src)


def point(row, prefix=''):
    try:
        lat, lon = (float(row[prefix + key + '_deg']) for key in ('latitude', 'longitude'))
        if abs(lat) <= 90 and abs(lon) <= 180:
            return [round(lat, 6), round(lon, 6)]
    except ValueError:
        return None


def distance(a, b):
    dy = b[0] - a[0]
    dx = ((b[1] - a[1] + 180) % 360 - 180) * math.cos(math.radians(a[0]))
    return math.hypot(dx, dy) * 60


def airports():
    strips = defaultdict(list)
    for r in rows('runways.csv'):
        a, b = point(r, 'le_'), point(r, 'he_')
        if r['closed'] != '0' or not a or not b or not 0.02 < distance(a, b) < 5:
            continue
        strips[r['airport_ref']].append(dict(a=a, b=b, low=r['le_ident'], high=r['he_ident'],
            length=int(r['length_ft'] or 0), width=int(r['width_ft'] or 0)))
    ranks = {'large_airport': 0, 'medium_airport': 1, 'small_airport': 2}
    for r in rows('airports.csv'):
        pos = point(r)
        if not pos or r['type'] not in ranks:
            continue
        runways = [s for s in strips[r['id']] if distance(pos, s['a']) < 6]
        yield dict(code=r['icao_code'] or r['ident'], iata=r['iata_code'], rank=ranks[r['type']],
                   name=r['name'], region=r['iso_region'], pos=pos, runways=runways)


data = dict(borders=list(boundaries('borders.json')),
            counties=list(boundaries('counties.json', True)),
            airports=sorted(airports(), key=lambda a: (a['rank'], a['code'])))
count = sum(len(a['runways']) for a in data['airports'])
if not all(data.values()) or not count:
    raise ValueError('Incomplete data, keeping the previous map')
raw = json.dumps(data, ensure_ascii=False, separators=(',', ':'), allow_nan=False).encode()
temp = assets / 'map-detail.tmp'
with temp.open('wb') as dest, gzip.GzipFile(filename='', fileobj=dest, mode='wb', mtime=0) as out:
    out.write(raw)
temp.replace(assets / 'map-detail.json.gz')
downloaded = min((root / name).stat().st_mtime for name in sources)
date = datetime.fromtimestamp(downloaded, timezone.utc).date()
(assets / 'map-date.txt').write_text(f'{date}\n')
print(len(data['airports']), 'airports,', count, 'runways, snapshot', date)
