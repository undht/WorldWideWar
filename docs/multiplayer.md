# Multiplayer, Dedicated Server & Reconnect (Step 22)

WorldWideWar ships a zero-dependency, authoritative TCP multiplayer stack (`src/net.rs`), a headless dedicated server (`server`), a headless verification peer (`mp_client`), desktop `--connect` support, and a repeatable mixed-OS launcher (`tools/mixed_mp.py`). All networking logic lives in the library without graphics dependencies (`--no-default-features`).

## Protocol & Determinism Contract

- **Transport**: TCP with newline-delimited JSON (`NDJSON`) frames bounded at `MAX_FRAME_BYTES = 4 MiB` (`PROTOCOL_VERSION = 1`).
- **Canonical state digest**: Pure-Rust FIPS 180-4 SHA-256 (`sha256_hex` / `canonical_digest`) over `DiplomaticCampaign::encode()`.
- **Canonical player perspective**: The dedicated server instantiates the campaign with `theater.countries()[0].id` as the serialized `player` field. Every client loads snapshots from that same canonical perspective while keeping its own assigned `CountryId` seat for input authority and UI display (`TheaterDesk::local_player()`). This ensures serialized state and SHA-256 digests match byte-for-byte across the server and all peers regardless of which country each player commands.
- **Authority & validation**: `ServerHandle` accepts `ClientMsg::SubmitCommand` only for the seat's assigned country, dry-run validates every order against the current simulation state, rejects illegal or unauthorized commands with `CommandRejected`, and sorts all accepted human commands plus AI actions canonically via `DiplomacyAction::sort_key()` before executing the tick.
- **Tick synchronization**: Each simulated hour broadcasts `ServerMsg::TickBundle` containing `hour`, the canonically sorted `actions`, `next_hour`, `state_sha256`, and updated `seats`. Each client replays the bundle locally and compares its resulting SHA-256 against `state_sha256`. On mismatch, the client increments its desync counter and sends `ClientMsg::RequestResync`; the server responds with `SyncSnapshot`, which is validated via `DiplomaticCampaign::load` and SHA-256 before replacing local state.

## Messages

- **Client → Server (`ClientMsg`)**: `Hello` (protocol, player name, optional requested country, session token, platform), `SubmitCommand` (`seq`, `action`), `Ready` (`hour`), `SetSpeed` (`speed`), `RequestResync`, `Ping` (`nonce`), `Leave`.
- **Server → Client (`ServerMsg`)**: `Welcome`, `SyncSnapshot`, `CommandAck`, `CommandRejected`, `TickBundle`, `LobbyUpdate`, `Pong`, `Error`.

## Advance Modes & Reconnect

- **`lockstep`** (`AdvanceMode::Lockstep { min_humans }`): Advances when at least `min_humans` human seats are connected and every connected human seat has acknowledged the current hour via `Ready`.
- **`realtime`** (`AdvanceMode::Realtime { base_ms_per_hour }`): Advances on wall-clock interval scaled by session speed (`speed` controls playback rate only, never simulation rules).
- **Abrupt disconnect vs explicit leave**:
  - Dropping the TCP socket reserves the seat and its `session_token` for reconnection (and pauses if `--pause-on-disconnect` is enabled). Reconnecting with the matching `session_token` returns `Welcome { reconnected: true }` followed by a verified `SyncSnapshot` at the current authoritative hour.
  - Sending `ClientMsg::Leave` releases the seat back to `SeatController::Ai`.

## Supported Scenarios

`three_valleys`, `three_valleys_intel`, `skerry_strait`, `narvik_1940`, and `low_countries_1940` (`v5`–`v7` campaign rules preserved unchanged).

## Running a Dedicated Server

```bash
cargo run --locked --release --no-default-features --bin server -- \
  --bind 127.0.0.1:7878 \
  --scenario narvik_1940 \
  --seed 4 \
  --mode lockstep \
  --min-humans 2 \
  --max-hour 24 \
  --exit-at-end \
  --dump-state server.json
```

Useful flags: `--bind`, `--scenario`, `--seed`, `--mode realtime|lockstep`, `--min-humans`, `--ms-per-hour`, `--max-hour`, `--pause-on-disconnect`, `--exit-at-end`, `--dump-state`. On readiness the server prints `READY <addr> scenario=<slug> seed=<seed> mode=<mode>`; on completion with `--exit-at-end` it flushes the final `TickBundle` and prints `SERVER_DONE os=<os> hour=<h> sha256=<hex>`.

## Connecting Clients

**Desktop client**:

```bash
cargo run --locked --release -- \
  --connect 127.0.0.1:7878 \
  --country 1 \
  --name NorwayDesktop \
  --token tok-desk
```

In multiplayer mode, the footer shows `MP · SYNCED · <sha8>` (or `MP · DISCONNECTED`) and replaces **Restart** with **Reconnect** (reusing the same `addr`, `country`, `name`, and `token`). All diplomacy, maritime/air, and intel commands route through `ServerHandle`; client-side prediction is intentionally omitted so authoritative state remains strictly consistent.

**Headless verification peer (`mp_client`)**:

```bash
cargo run --locked --release --no-default-features --bin mp_client -- \
  --connect 127.0.0.1:7878 \
  --country 2 \
  --name BritainPeer \
  --token tok-peer \
  --script narvik_britain \
  --disconnect-at 8 \
  --reconnect-after-ms 400 \
  --until-hour 24 \
  --dump-state peer.json
```

Built-in scripts: `alder_demo`, `barrow_demo`, `narvik_norway`, `narvik_britain`.

## Verification & Mixed Windows/Linux Sessions

Run the automated Rust integration suite (`tests/multiplayer.rs`):

```bash
cargo test --locked --no-default-features --test multiplayer -- --nocapture
```

Run the loopback multi-process verifier (dedicated server + 2 `mp_client` peers, peer 2 disconnects at H8 and reconnects):

```bash
python3 tools/mixed_mp.py --role local --bin-dir target/release
```

For a true mixed Windows ↔ Linux session across two hosts (or a host + VM):

```bash
# Machine A (host, e.g. Linux)
python3 tools/mixed_mp.py --role host --bind 0.0.0.0:7878 --scenario narvik_1940 --until-hour 24 --dump-state host.json

# Machine A (local peer for Country 1)
./target/release/mp_client --connect 127.0.0.1:7878 --country 1 --name HostPeer --token tok-host --script narvik_norway --until-hour 24 --dump-state p1.json

# Machine B (remote peer, e.g. Windows)
python3 tools/mixed_mp.py --role peer --connect <HOST_IP>:7878 --scenario narvik_1940 --until-hour 24 --dump-state p2.json
```

Compare `host.json`, `p1.json`, and `p2.json` byte-for-byte and verify identical `sha256` digests reported by `SERVER_DONE` and both `MP_DONE` lines (with `reconnected=true` on the reconnecting peer).

## Scope & Known Limitations

- Verified on Linux loopback (`tests/multiplayer.rs`, `tools/mixed_mp.py --role local`, and live Xvfb desktop `--connect`). A live cross-host Windows ↔ Linux session and Windows CI remain pending.
- Protocol is unencrypted TCP without NAT traversal, TLS, account authentication, or matchmaking; intended for trusted LAN/loopback/VPN sessions.
- Custom mod packs (`--mod`) and Kestrel local/regional maps (`v1`–`v4`) are single-player only; multiplayer uses the five built-in `v5`–`v7` theater scenarios.
