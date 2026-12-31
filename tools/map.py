"""Build the offline map. Pass a directory containing the Natural Earth GeoJSON files."""
import json
import pathlib
import struct
import sys

root = pathlib.Path(sys.argv[1])
layers = ['roads', 'rivers_lake_centerlines', 'lakes', 'coastline',
          'admin_1_states_provinces_lines', 'populated_places_simple', 'airports']


def paths(points):
    if not points or not points[0]: return
    if isinstance(points[0][0], (float, int)):
        yield points
    else:
        for part in points:
            yield from paths(part)


with open('assets/earth.bin', 'wb') as out:
    for layer, name in enumerate(layers):
        for item in json.loads((root / (name + '.json')).read_text())['features']:
            prop = item['properties']
            geo = item['geometry']
            if not geo:
                continue
            coords = geo['coordinates']
            if layer >= 5:
                label = prop['nameascii'] if layer == 5 else prop['gps_code']
                if label and label != '-99':
                    raw = label.encode()
                    out.write(struct.pack('<BHff', layer, len(raw), *coords[:2]) + raw)
                continue
            for line in paths(coords):
                # Bound path lengths for cheap viewport rejection.
                for i in range(0, len(line) - 1, 96):
                    chunk = line[i:i+97]
                    x, y = chunk[0][:2]
                    local = -170 < x < -50 and 15 < y < 73
                    if not local and layer == 0:
                        continue
                    reduced = [chunk[0]]
                    for pt in chunk[1:-1]:
                        if max(abs(pt[j] - reduced[-1][j]) for j in (0, 1)) > (0.012 if local else 0.08):
                            reduced.append(pt)
                    reduced.append(chunk[-1])
                    out.write(struct.pack('<BH', layer, len(reduced)))
                    for x, y, *_ in reduced:
                        out.write(struct.pack('<ff', x, y))
