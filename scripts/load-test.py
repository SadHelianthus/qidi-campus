#!/usr/bin/env python3
"""Mixed HTTP benchmark. Only starts loopback servers on fresh temporary databases."""
import argparse
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
from http.client import HTTPConnection
import json
import math
from pathlib import Path
import re
import signal
import sqlite3
import subprocess
import tempfile
from threading import Barrier
from time import perf_counter
from urllib.parse import urlencode

ROOT = Path(__file__).resolve().parents[1]


@contextmanager
def serve(binary, path):
    with subprocess.Popen([str(binary), '--port', '0', '--db', str(path)],
                          cwd=ROOT, stdout=subprocess.PIPE, text=True) as process:
        try:
            address = re.search(r'http://127\.0\.0\.1:(\d+)', process.stdout.readline())
            if not address:
                raise RuntimeError("Local test server did not start")
            yield int(address[1])
        finally:
            process.send_signal(signal.SIGINT)
            try:
                process.wait(timeout=8)
            except subprocess.TimeoutExpired:
                process.kill()


class Client:
    def __init__(self, port, cookie=''):
        self.http = HTTPConnection('127.0.0.1', port, timeout=20)
        self.cookie = cookie
        self.results = defaultdict(list)

    def close(self):
        self.http.close()

    def call(self, method, path, body=None, *, status=200, label=None):
        data = None if body is None else json.dumps(body).encode('utf-8')
        start = perf_counter()
        self.http.request(method, '/api' + path, data, {
            'Content-Type': 'application/json',
            'Cookie': self.cookie,
        })
        response = self.http.getresponse()
        payload = response.read()
        ms = (perf_counter() - start) * 1000
        if response.status != status:
            raise RuntimeError(f'{method} {path}: HTTP {response.status} {payload[:250]!r}')
        if response.getheader('Set-Cookie'):
            self.cookie = response.getheader('Set-Cookie').split(';', 1)[0]
        if label:
            self.results[label].append(ms)
        return json.loads(payload)

    def login(self):
        result = self.call('POST', '/session', {'username': 'admin', 'password': 'admin123'})
        assert result['demo'] and result['user']['role'] == 'admin'
        return self.cookie


def snapshot_check(binary, db):
    with serve(binary, db) as port, closing(Client(port)) as a:
        a.login()
        name = a.call('POST', '/system', {'action': 'save'})['file']
        parcel = {'tracking': 'SNAPSHOT-99999', 'carrier': '顺丰速运', 'recipientId': 2, 'status': 'pending'}
        a.call('POST', '/parcels', parcel, status=201)
    with serve(binary, db) as port, closing(Client(port)) as a:
        a.login()
        query = '/parcels/search?q=snap-shot99999'
        assert a.call('GET', query)['total'] == 1
        a.call('POST', '/system', {'action': 'restore', 'file': name, 'password': 'admin123'})
        assert a.call('GET', '/session')['user'] is None
        a.login()
        assert a.call('GET', query)['total'] == 0
    print('PASS snapshot across restart, validated restore, session revocation and search rollback', flush=True)


def fixture(db, count, rounds):
    with closing(sqlite3.connect(db)) as con, con:
        con.execute('PRAGMA foreign_keys=ON')
        con.execute("INSERT INTO sites VALUES(2,'南校区','入站',540),(3,'北校区','调拨站',540)")
        con.execute("""WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<?)
            INSERT INTO parcels(tracking,carrier,recipient_id,shelf,status,received_at,picked_at)
            SELECT printf('LOAD-%09d',i),
              CASE i%3 WHEN 0 THEN '顺丰速运' WHEN 1 THEN '中通快递' ELSE '圆通速递' END,
              2+i%97,printf('A%02d-%02d',i%6+1,i%18+1),'picked',
              strftime('%Y-%m-%dT%H:%M:%f+08:00','now','+8 hours','-'||(i%365+2)||' days'),
              strftime('%Y-%m-%dT%H:%M:%f+08:00','now','+8 hours','-'||(i%365+1)||' days')
            FROM seq""", (count,))
        start = con.execute('SELECT max(id)+1 FROM parcels').fetchone()[0]
        con.executemany("""INSERT INTO parcels(tracking,carrier,recipient_id,shelf,status,received_at,pickup_code,site_id)
            VALUES(?,'中通快递',2,?,'stored',strftime('%Y-%m-%dT%H:%M:%f+08:00','now','+8 hours'),?,2)""",
                        [(f'WORK-{i:06}', f'S2-{i+1:03}', str(800000+i)) for i in range(rounds*2)])
        total = con.execute('SELECT count(*) FROM parcels').fetchone()[0]
        assert con.execute("SELECT count(*) FROM parcels WHERE tracking GLOB 'LOAD-*'").fetchone()[0] == count
        print(f'Fixture: {count} synthetic picked records across 365 days, {total} parcels incl. demo and work queue', flush=True)
    return start


def benchmark(port, start, count, rounds):
    with closing(Client(port)) as admin:
        cookie = admin.login()
        admin.call('GET', '/parcels/search?status=stored')
    # Four readers, two intake clerks, one pickup clerk and one transfer operator.
    gate = Barrier(8, timeout=30)

    def worker(n):
        with closing(Client(port, cookie)) as c:
            gate.wait()
            for i in range(rounds):
                if n < 4:
                    serial = 1 + (i*1543+n*8191) % count
                    lookup = f'LOAD-{serial:09}'
                    mode = (i+n) % 6
                    params = [{'q': lookup}, {'status': 'stored'}, {'q': '17000000002'},
                              {'q': lookup[-7:]}, {'filter': 'received'}, {'page': 3}][mode]
                    page = c.call('GET', '/parcels/search?'+urlencode(params), label='search')
                    assert 0 < len(page['items']) <= 10 and page['total'] >= len(page['items'])
                    if mode == 0:
                        assert page['total'] == 1 and page['items'][0]['tracking'] == lookup
                elif n < 6:
                    p = c.call('POST', '/parcels', {'tracking': f'IN-{n}-{i:06}', 'carrier':'顺丰速运',
                               'recipientId': 2+i%97, 'shelf': 'auto:S' if n == 4 else 'auto:M'},
                               status=201, label='intake')
                    assert p['status'] == 'stored' and p['shelf'] and p['pickupCode'] is None
                elif n == 6:
                    p = c.call('PATCH', f'/parcels/{start+i}',
                               {'status':'picked','pickupCode':str(800000+i)}, label='pickup')
                    assert p['status'] == 'picked'
                else:
                    job = c.call('POST','/network',{'action':'transfer','id':start+rounds+i,'dest':3},
                                 label='transfer.request')
                    c.call('POST','/network',{'action':'confirm','id':job['id']},label='transfer.confirm')
            return c.results

    metrics = defaultdict(list)
    started = perf_counter()
    with ThreadPoolExecutor(max_workers=8) as pool:
        for result in pool.map(worker,range(8)):
            for key,times in result.items():
                metrics[key].extend(times)
    elapsed = perf_counter()-started
    metrics['all'] = [ms for values in metrics.values() for ms in values]
    assert len(metrics['all']) == 9*rounds
    print(f'8 concurrent HTTP clients, {rounds} rounds each, {9*rounds} successful requests, 0 errors')
    print(f'{elapsed:.3f} s, {9*rounds/elapsed:.1f} req/s. Client latency in ms, nearest rank, loopback keep-alive.')
    print('Operation           Count       P50       P95       P99       Max')
    for name,times in metrics.items():
        times.sort()
        stats = [times[math.ceil(len(times)*q)-1] for q in (.5,.95,.99,1)]
        print(f'{name:18} {len(times):6d}' + ''.join(f'{v:10.2f}' for v in stats))


def verify(db, rounds):
    with closing(sqlite3.connect(db)) as con:
        assert con.execute("PRAGMA integrity_check").fetchone() == ('ok',)
        assert not con.execute('PRAGMA foreign_key_check').fetchall()
        con.execute("INSERT INTO parcel_terms(parcel_terms) VALUES('integrity-check')")
        assert con.execute("SELECT count(*),count(distinct shelf) FROM parcels WHERE tracking GLOB 'IN-*' AND status='stored'").fetchone() == (2*rounds,2*rounds)
        assert con.execute("SELECT count(*) FROM parcels WHERE site_id=2 AND status='picked'").fetchone()[0] == rounds
        assert con.execute("SELECT count(*),count(distinct shelf) FROM parcels WHERE site_id=3 AND status='stored' AND shelf GLOB 'S3-*'").fetchone() == (rounds,rounds)
        assert con.execute("SELECT count(*) FROM jobs WHERE kind='transfer' AND stage='done'").fetchone()[0] == rounds
    print('PASS SQLite integrity, foreign keys, text index, distinct assigned slots, pickups and transfer settlement')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT/'target/release/qidi')
    parser.add_argument('--history', type=int, default=100000)
    parser.add_argument('--rounds', type=int, default=60)
    args = parser.parse_args()
    if not (1 <= args.rounds <= 100 and args.history >= 1000):
        parser.error('Use 1–100 rounds and at least 1000 historical records')
    binary = args.binary.resolve(strict=True)
    print('Server:', binary.name, '·', binary.parent.name, '·', binary.stat().st_size, 'bytes')
    with tempfile.TemporaryDirectory(prefix='qidi-load-') as directory:
        path = Path(directory)/'load.sqlite3'
        snapshot_check(binary,path)
        start = fixture(path,args.history,args.rounds)
        with serve(binary,path) as port:
            benchmark(port,start,args.history,args.rounds)
        verify(path,args.rounds)


if __name__ == '__main__':
    main()
