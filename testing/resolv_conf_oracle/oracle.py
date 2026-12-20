"""The test oracle for host/net_stack/src/dns/public/res_state.rs, never shipped.

usage (root, Linux): cc -O1 -o <probe> resprobe.c && python3 -I oracle.py <probe> <cases.py> <out.jsonl>

Runs glibc's res_ninit (resprobe.c) on each case of <cases.py>'s CASES in its own namespaces (run_case.sh) and
writes one JSON line per case: the inputs, every byte string in hex, and what glibc set, null where res_ninit
failed, or "never_returns" where it still spun after a minute. The first line names the glibc version. A case
is (name, resolv.conf, host name, environment): resolv.conf is bytes, None for a missing file, or one of
run_case.sh's other modes in capitals ('READ_FAILED', 'DANGLING_LINK', 'LINK_LOOP', 'THROUGH_FILE',
'NO_PERMISSION').
"""
import json
import os
import subprocess
import sys
import tempfile

here = os.path.dirname(os.path.abspath(__file__))
probe, cases_path, out_path = sys.argv[1:4]
namespace = {}
exec(open(cases_path).read(), namespace)
version = subprocess.run([probe, '--version'], capture_output=True, check=True, text=True).stdout.strip()
names = set()
with tempfile.TemporaryDirectory() as scratch, open(out_path, 'w') as out:
    out.write(json.dumps({'glibc': version}) + '\n')
    conf = os.path.join(scratch, 'resolv.conf')
    for name, content, hostname, env in namespace['CASES']:
        assert name not in names, name
        names.add(name)
        if content is None:
            mode, resolv_conf = 'missing', 'missing'
        elif isinstance(content, str):
            mode = resolv_conf = content.lower()
        else:
            mode, resolv_conf = 'file', content.hex()
            with open(conf, 'wb') as f:
                f.write(content)
        args = [os.path.join(here, 'run_case.sh'), probe, mode, conf, hostname]
        args += [f'{key}={value}' for key, value in env.items()]
        try:
            run = subprocess.run(args, capture_output=True, timeout=5)
        except subprocess.TimeoutExpired:
            # A res_ninit that spins is confirmed with a longer wait before the row says it never returns.
            try:
                run = subprocess.run(args, capture_output=True, timeout=60)
            except subprocess.TimeoutExpired:
                run = None
        if run is not None and run.returncode != 0:
            raise SystemExit(f'{name}: exit {run.returncode}: {run.stderr!r}')
        row = {
            'name': name,
            'resolv_conf': resolv_conf,
            'hostname': hostname.encode().hex(),
            'localdomain': env['LOCALDOMAIN'].encode().hex() if 'LOCALDOMAIN' in env else None,
            'res_options': env['RES_OPTIONS'].encode().hex() if 'RES_OPTIONS' in env else None,
            'expect': 'never_returns' if run is None else json.loads(run.stdout),
        }
        out.write(json.dumps(row) + '\n')
