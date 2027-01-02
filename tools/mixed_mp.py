#!/usr/bin/env python3
"""Repeatable launcher and verifier for Step 22 multiplayer sessions.

Modes:
  --role local  Run dedicated server + 2 mp_client peers locally on loopback
                (one disconnects at H8 and reconnects) and assert byte-identical
                canonical state and SHA-256 across all three processes.
  --role host   Run the dedicated server + Country 1 peer for a mixed
                Windows/Linux session; prints the connect address for --role peer.
  --role peer   Connect to an existing host server as Country 2, disconnect at H8,
                reconnect, and dump final canonical JSON + SHA-256.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def exe_name(base: str, bin_dir: Path) -> Path:
    suffix = ".exe" if os.name == "nt" else ""
    return bin_dir / f"{base}{suffix}"


def run_local(bin_dir: Path, scenario: str, until_hour: int) -> int:
    srv_bin = exe_name("server", bin_dir)
    cli_bin = exe_name("mp_client", bin_dir)
    with tempfile.TemporaryDirectory(prefix="www_mp_") as td:
        tmp = Path(td)
        s_dump = tmp / "server.json"
        c1_dump = tmp / "client1.json"
        c2_dump = tmp / "client2.json"

        srv = subprocess.Popen(
            [
                str(srv_bin),
                "--bind",
                "127.0.0.1:0",
                "--scenario",
                scenario,
                "--seed",
                "4",
                "--mode",
                "lockstep",
                "--min-humans",
                "2",
                "--max-hour",
                str(until_hour),
                "--exit-at-end",
                "--dump-state",
                str(s_dump),
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        ready = srv.stdout.readline().strip()
        if not ready.startswith("READY "):
            err = srv.stderr.read()
            srv.kill()
            print(f"Server failed to start: {ready}\n{err}", file=sys.stderr)
            return 1
        addr = ready.split()[1]
        print(f"[mixed_mp] {ready}")

        s1 = "narvik_norway" if "narvik" in scenario else "alder_demo"
        s2 = "narvik_britain" if "narvik" in scenario else "barrow_demo"

        c1 = subprocess.Popen(
            [
                str(cli_bin),
                "--connect",
                addr,
                "--country",
                "1",
                "--name",
                "LocalHostPeer",
                "--token",
                "tok-host",
                "--script",
                s1,
                "--until-hour",
                str(until_hour),
                "--dump-state",
                str(c1_dump),
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        c2 = subprocess.Popen(
            [
                str(cli_bin),
                "--connect",
                addr,
                "--country",
                "2",
                "--name",
                "LocalReconnectPeer",
                "--token",
                "tok-peer",
                "--script",
                s2,
                "--disconnect-at",
                "8",
                "--reconnect-after-ms",
                "400",
                "--until-hour",
                str(until_hour),
                "--dump-state",
                str(c2_dump),
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )

        c1_out, c1_err = c1.communicate(timeout=60)
        c2_out, c2_err = c2.communicate(timeout=60)
        srv_out, srv_err = srv.communicate(timeout=60)
        print(f"[mixed_mp] c1: {c1_out.strip()}")
        print(f"[mixed_mp] c2: {c2_out.strip()}")
        print(f"[mixed_mp] srv: {srv_out.strip()}")

        if c1.returncode != 0 or c2.returncode != 0 or srv.returncode != 0:
            print(f"stderr c1={c1_err}\nc2={c2_err}\nsrv={srv_err}", file=sys.stderr)
            return 1

        if "reconnected=true" not in c2_out:
            print("Expected reconnected=true on peer 2", file=sys.stderr)
            return 1

        s_txt = s_dump.read_text()
        if c1_dump.read_text() != s_txt or c2_dump.read_text() != s_txt:
            print("FAIL: canonical state mismatch across server/peers", file=sys.stderr)
            return 1

        print(f"PASS: server + 2 peers matched byte-for-byte at H{until_hour} ({scenario})")
        return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--role", choices=["local", "host", "peer"], default="local")
    parser.add_argument("--bin-dir", default="target/release")
    parser.add_argument("--bind", default="0.0.0.0:7878")
    parser.add_argument("--connect", default="")
    parser.add_argument("--scenario", default="narvik_1940")
    parser.add_argument("--until-hour", type=int, default=24)
    parser.add_argument("--dump-state", default="")
    args = parser.parse_args()
    bin_dir = Path(args.bin_dir)

    if args.role == "local":
        return run_local(bin_dir, args.scenario, args.until_hour)

    if args.role == "host":
        srv_bin = exe_name("server", bin_dir)
        cmd = [
            str(srv_bin),
            "--bind",
            args.bind,
            "--scenario",
            args.scenario,
            "--seed",
            "4",
            "--mode",
            "lockstep",
            "--min-humans",
            "2",
            "--max-hour",
            str(args.until_hour),
            "--exit-at-end",
        ]
        if args.dump_state:
            cmd += ["--dump-state", args.dump_state]
        return subprocess.call(cmd)

    if not args.connect:
        print("--connect <host:port> is required for --role peer", file=sys.stderr)
        return 1
    cli_bin = exe_name("mp_client", bin_dir)
    script = "narvik_britain" if "narvik" in args.scenario else "barrow_demo"
    cmd = [
        str(cli_bin),
        "--connect",
        args.connect,
        "--country",
        "2",
        "--name",
        f"MixedPeer-{sys.platform}",
        "--token",
        "tok-mixed-peer",
        "--script",
        script,
        "--disconnect-at",
        "8",
        "--reconnect-after-ms",
        "400",
        "--until-hour",
        str(args.until_hour),
    ]
    if args.dump_state:
        cmd += ["--dump-state", args.dump_state]
    return subprocess.call(cmd)


if __name__ == "__main__":
    raise SystemExit(main())
