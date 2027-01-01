"""Run with two distinct, empty local seekdb test databases and psql on PATH."""
import json
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path


def sample_text():
    state = 42
    while True:
        state = (state * 1664525 + 1013904223) & 0xffffffff
        yield "abcdefghijklmnopqrstuvwxyz0123456789"[(state >> 8) % 36]


def prepare(client):
    stream = sample_text()
    first = "".join(next(stream) for _ in range(200000))
    second = "".join(next(stream) for _ in range(200000))
    sql = f"""
CREATE EXTENSION pg_trgm;
CREATE TABLE shops AS SELECT 'Ocean Cafe ' || i::text AS name FROM generate_series(1,100000) AS g(i);
CREATE TABLE big AS SELECT repeat('ocean',1000000) AS t;
CREATE EXTENSION pgcrypto;
CREATE TABLE mixed AS SELECT '{first}'::text AS t, '{second}'::text AS u;
CREATE TABLE runa AS SELECT repeat('a',5000000) AS a;
CREATE TABLE runb AS SELECT repeat('This is text. 123!!!',250000) AS b;
CREATE TABLE mini AS SELECT CASE WHEN i%2=0 THEN 'a' ELSE 'b' END AS x FROM generate_series(1,100000) AS g(i);
"""
    subprocess.run(client, input=sql, text=True, stdout=subprocess.DEVNULL, check=True)


def measure(client, sql):
    args = client + ["-c", r"\timing on", "-c", sql]
    output = subprocess.check_output(args, text=True, env=dict(os.environ, LC_ALL="C"))
    timing = re.search(r"Time: ([0-9.]+) ms", output)
    if not timing:
        raise ValueError(output)
    return output.splitlines()[1], float(timing[1])


def main():
    if len(sys.argv) != 3 or sys.argv[1] == sys.argv[2]:
        raise SystemExit("Usage: python3 bench.py BASE_PORT PACKED_PORT")
    queries = json.loads(Path(__file__).with_name("queries.json").read_text())
    clients = {}
    for name, port in zip(("baseline", "packed"), sys.argv[1:]):
        clients[name] = ["psql", "-X", "-h", "127.0.0.1", "-p", str(int(port)),
                         "-U", "root", "-d", "test", "-At", "-v", "ON_ERROR_STOP=1"]
        prepare(clients[name])
    data = {v: {k: [] for k in queries} for v in clients}
    for i in range(13):
        order = list(clients) if i % 2 else list(reversed(clients))
        for key, sql in queries.items():
            results = []
            for name in order:
                result, ms = measure(clients[name], sql)
                results.append(result)
                if i:
                    data[name][key].append(ms)
            if results[0] != results[1]:
                raise ValueError((key, results))
    for key in queries:
        print(key, *(statistics.median(data[v][key]) for v in clients), file=sys.stderr)
    print(json.dumps(data, indent=2))


if __name__ == "__main__":
    main()
