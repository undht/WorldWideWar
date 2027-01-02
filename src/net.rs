//! Deterministic multiplayer command protocol, authoritative dedicated server,
//! reconnectable seat reservation, SHA-256 canonical state verification, and
//! non-blocking TCP client (zero extra dependencies, independent of rendering).
use crate::diplomacy::{
    CountryId, DiplomacyAction, DiplomaticCampaign, END, MAX_CAMPAIGN_HOURS, MIN_CAMPAIGN_HOURS,
    RecordedAction, Theater, ai,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

// Standard FIPS 180-4 SHA-256 initial state and round constants.
const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];
const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Pure-Rust FIPS 180-4 SHA-256 returning lowercase hex.
pub fn sha256_hex(data: &[u8]) -> String {
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut h = SHA256_H0;
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write as _;
        let _ = write!(out, "{word:08x}");
    }
    out
}

pub fn canonical_digest(game: &DiplomaticCampaign) -> String {
    sha256_hex(game.encode().as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioId {
    ThreeValleys,
    ThreeValleysIntel,
    SkerryStrait,
    Narvik1940,
    LowCountries1940,
}

impl ScenarioId {
    pub fn from_slug(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "three_valleys" | "three-valleys" => Some(Self::ThreeValleys),
            "three_valleys_intel" | "three-valleys-intel" | "intel" => {
                Some(Self::ThreeValleysIntel)
            }
            "skerry_strait" | "skerry-strait" | "skerry" => Some(Self::SkerryStrait),
            "narvik_1940" | "narvik-1940" | "narvik" => Some(Self::Narvik1940),
            "low_countries_1940" | "low-countries-1940" | "meuse" => Some(Self::LowCountries1940),
            _ => None,
        }
    }

    pub fn slug(&self) -> &'static str {
        match self {
            Self::ThreeValleys => "three_valleys",
            Self::ThreeValleysIntel => "three_valleys_intel",
            Self::SkerryStrait => "skerry_strait",
            Self::Narvik1940 => "narvik_1940",
            Self::LowCountries1940 => "low_countries_1940",
        }
    }

    pub fn default_intel(&self) -> bool {
        !matches!(self, Self::ThreeValleys | Self::SkerryStrait)
    }

    pub fn load_theater(&self) -> Result<Theater, String> {
        match self {
            Self::ThreeValleys | Self::ThreeValleysIntel => Theater::three_valleys(),
            Self::SkerryStrait => Theater::skerry_strait(),
            Self::Narvik1940 => Theater::narvik_1940(),
            Self::LowCountries1940 => Theater::low_countries_1940(),
        }
    }
}

pub fn write_frame<T: Serialize>(stream: &mut TcpStream, msg: &T) -> io::Result<()> {
    let mut bytes =
        serde_json::to_vec(msg).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "outbound frame exceeds MAX_FRAME_BYTES",
        ));
    }
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()
}

pub fn read_frame<T: DeserializeOwned>(reader: &mut BufReader<TcpStream>) -> io::Result<Option<T>> {
    let mut buf = Vec::new();
    let limit = (MAX_FRAME_BYTES + 1) as u64;
    let n = reader.take(limit).read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    if buf.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "inbound frame exceeds MAX_FRAME_BYTES",
        ));
    }
    while buf.last().is_some_and(|&b| b == b'\n' || b == b'\r') {
        buf.pop();
    }
    if buf.is_empty() {
        return Ok(None);
    }
    let val =
        serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(val))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeatController {
    Ai,
    Human(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatInfo {
    pub country: CountryId,
    pub name: String,
    pub controller: SeatController,
    pub connected: bool,
    pub platform: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdvanceMode {
    Lockstep { min_humans: usize },
    Realtime { base_ms_per_hour: u64 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMsg {
    Hello {
        protocol: u32,
        player_name: String,
        requested_country: Option<CountryId>,
        session_token: String,
        platform: String,
    },
    SubmitCommand {
        seq: u64,
        action: DiplomacyAction,
    },
    Ready {
        hour: u32,
    },
    SetSpeed {
        speed: usize,
    },
    RequestResync,
    Ping {
        nonce: u64,
    },
    Leave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerMsg {
    Welcome {
        protocol: u32,
        scenario: ScenarioId,
        seed: u32,
        intel: bool,
        assigned_country: CountryId,
        reconnected: bool,
        hour: u32,
        max_hour: u32,
        speed: usize,
        seats: Vec<SeatInfo>,
    },
    SyncSnapshot {
        hour: u32,
        state_json: String,
        state_sha256: String,
        seats: Vec<SeatInfo>,
    },
    CommandAck {
        seq: u64,
        hour: u32,
    },
    CommandRejected {
        seq: u64,
        reason: String,
    },
    TickBundle {
        hour: u32,
        actions: Vec<RecordedAction>,
        next_hour: u32,
        state_sha256: String,
        seats: Vec<SeatInfo>,
    },
    LobbyUpdate {
        seats: Vec<SeatInfo>,
        speed: usize,
    },
    Pong {
        nonce: u64,
    },
    Error {
        code: String,
        message: String,
    },
}

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub bind: String,
    pub scenario: ScenarioId,
    pub seed: u32,
    pub intel: bool,
    pub mode: AdvanceMode,
    pub max_hour: u32,
    pub pause_on_disconnect: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1:7878".into(),
            scenario: ScenarioId::ThreeValleysIntel,
            seed: 4,
            intel: true,
            mode: AdvanceMode::Realtime {
                base_ms_per_hour: 1000,
            },
            max_hour: END,
            pause_on_disconnect: false,
        }
    }
}

struct SeatSlot {
    country: CountryId,
    name: String,
    controller: SeatController,
    token: Option<String>,
    conn_id: Option<u64>,
    stream: Option<TcpStream>,
    platform: Option<String>,
}

impl SeatSlot {
    fn info(&self) -> SeatInfo {
        SeatInfo {
            country: self.country,
            name: self.name.clone(),
            controller: self.controller.clone(),
            connected: self.conn_id.is_some(),
            platform: self.platform.clone(),
        }
    }
}

struct PendingCmd {
    seq: u64,
    actor: CountryId,
    action: DiplomacyAction,
}

enum ServerEvent {
    ClientConnected {
        conn_id: u64,
        stream: TcpStream,
    },
    ClientMessage {
        conn_id: u64,
        msg: ClientMsg,
    },
    ClientDisconnected {
        conn_id: u64,
    },
    Snapshot {
        reply: Sender<(u32, String, String)>,
    },
    Shutdown,
}

struct ServerState {
    cfg: ServerConfig,
    theater: Theater,
    game: DiplomaticCampaign,
    seats: Vec<SeatSlot>,
    conn_to_seat: BTreeMap<u64, usize>,
    pending_streams: BTreeMap<u64, TcpStream>,
    pending_cmds: Vec<PendingCmd>,
    ready_hours: BTreeMap<CountryId, u32>,
    lockstep_started: bool,
    speed: usize,
    last_tick: Instant,
}

impl ServerState {
    fn seat_infos(&self) -> Vec<SeatInfo> {
        self.seats.iter().map(SeatSlot::info).collect()
    }

    fn send_to_seat(&mut self, seat_idx: usize, msg: &ServerMsg) {
        let send_err = match self.seats[seat_idx].stream.as_mut() {
            Some(stream) => write_frame(stream, msg).is_err(),
            None => false,
        };
        if send_err {
            self.disconnect_seat(seat_idx);
        }
    }

    fn broadcast(&mut self, msg: &ServerMsg) {
        for idx in 0..self.seats.len() {
            if self.seats[idx].conn_id.is_some() {
                self.send_to_seat(idx, msg);
            }
        }
    }

    fn disconnect_seat(&mut self, seat_idx: usize) {
        if let Some(conn_id) = self.seats[seat_idx].conn_id.take() {
            self.conn_to_seat.remove(&conn_id);
        }
        self.seats[seat_idx].stream = None;
        let c = self.seats[seat_idx].country;
        self.ready_hours.remove(&c);
        // Seat remains Human + token reserved for seamless reconnect.
    }

    fn connected_human_count(&self) -> usize {
        self.seats.iter().filter(|s| s.conn_id.is_some()).count()
    }

    fn all_human_seats_connected(&self) -> bool {
        self.seats
            .iter()
            .filter(|s| matches!(s.controller, SeatController::Human(_)))
            .all(|s| s.conn_id.is_some())
    }

    fn snapshot_msg(&self) -> ServerMsg {
        let state_json = self.game.encode();
        let state_sha256 = sha256_hex(state_json.as_bytes());
        ServerMsg::SyncSnapshot {
            hour: self.game.hour,
            state_json,
            state_sha256,
            seats: self.seat_infos(),
        }
    }

    fn handle_hello(
        &mut self,
        conn_id: u64,
        protocol: u32,
        player_name: String,
        requested_country: Option<CountryId>,
        session_token: String,
        platform: String,
    ) {
        let Some(mut stream) = self.pending_streams.remove(&conn_id) else {
            return;
        };
        if protocol != PROTOCOL_VERSION {
            let _ = write_frame(
                &mut stream,
                &ServerMsg::Error {
                    code: "BAD_PROTOCOL".into(),
                    message: format!("Expected protocol {PROTOCOL_VERSION}, got {protocol}"),
                },
            );
            return;
        }
        if session_token.trim().is_empty() {
            let _ = write_frame(
                &mut stream,
                &ServerMsg::Error {
                    code: "BAD_TOKEN".into(),
                    message: "Session token cannot be empty".into(),
                },
            );
            return;
        }

        // 1. Check for reconnect matching an existing reserved session token.
        let existing_by_token = self
            .seats
            .iter()
            .position(|s| s.token.as_deref() == Some(session_token.as_str()));
        let (seat_idx, reconnected) = if let Some(idx) = existing_by_token {
            if let Some(req) = requested_country
                && self.seats[idx].country != req
            {
                let _ = write_frame(
                    &mut stream,
                    &ServerMsg::Error {
                        code: "TOKEN_MISMATCH".into(),
                        message: "Session token is bound to another country seat".into(),
                    },
                );
                return;
            }
            if let Some(old_conn) = self.seats[idx].conn_id.take() {
                self.conn_to_seat.remove(&old_conn);
            }
            (idx, true)
        } else {
            // 2. Claim a free AI seat.
            let target = match requested_country {
                Some(cid) => {
                    let Some(idx) = self.seats.iter().position(|s| s.country == cid) else {
                        let _ = write_frame(
                            &mut stream,
                            &ServerMsg::Error {
                                code: "UNKNOWN_COUNTRY".into(),
                                message: format!("Country {} is not in this scenario", cid.0),
                            },
                        );
                        return;
                    };
                    if matches!(self.seats[idx].controller, SeatController::Human(_)) {
                        let _ = write_frame(
                            &mut stream,
                            &ServerMsg::Error {
                                code: "SEAT_TAKEN".into(),
                                message: format!("Country {} is already claimed", cid.0),
                            },
                        );
                        return;
                    }
                    idx
                }
                None => match self
                    .seats
                    .iter()
                    .position(|s| matches!(s.controller, SeatController::Ai))
                {
                    Some(idx) => idx,
                    None => {
                        let _ = write_frame(
                            &mut stream,
                            &ServerMsg::Error {
                                code: "SERVER_FULL".into(),
                                message: "No AI seats remain available".into(),
                            },
                        );
                        return;
                    }
                },
            };
            (target, false)
        };

        let assigned = self.seats[seat_idx].country;
        self.seats[seat_idx].controller = SeatController::Human(player_name);
        self.seats[seat_idx].token = Some(session_token);
        self.seats[seat_idx].conn_id = Some(conn_id);
        self.seats[seat_idx].stream = Some(stream);
        self.seats[seat_idx].platform = Some(platform);
        self.conn_to_seat.insert(conn_id, seat_idx);

        if let AdvanceMode::Lockstep { min_humans } = self.cfg.mode
            && self.connected_human_count() >= min_humans
        {
            self.lockstep_started = true;
        }

        let welcome = ServerMsg::Welcome {
            protocol: PROTOCOL_VERSION,
            scenario: self.cfg.scenario,
            seed: self.cfg.seed,
            intel: self.cfg.intel,
            assigned_country: assigned,
            reconnected,
            hour: self.game.hour,
            max_hour: self.cfg.max_hour,
            speed: self.speed,
            seats: self.seat_infos(),
        };
        let snap = self.snapshot_msg();
        self.send_to_seat(seat_idx, &welcome);
        self.send_to_seat(seat_idx, &snap);
        let lobby = ServerMsg::LobbyUpdate {
            seats: self.seat_infos(),
            speed: self.speed,
        };
        self.broadcast(&lobby);
    }

    fn handle_submit(&mut self, seat_idx: usize, seq: u64, action: DiplomacyAction) {
        let actor = self.seats[seat_idx].country;
        if self.game.hour >= self.cfg.max_hour || self.game.hour >= self.game.end_hour {
            self.send_to_seat(
                seat_idx,
                &ServerMsg::CommandRejected {
                    seq,
                    reason: "Campaign reached max hour".into(),
                },
            );
            return;
        }
        // Validate against current state plus already-queued commands sorted canonically.
        let mut preview = self.game.clone();
        let mut check_list: Vec<_> = self
            .pending_cmds
            .iter()
            .map(|p| (p.actor, p.action.clone(), p.seq))
            .collect();
        check_list.push((actor, action.clone(), seq));
        check_list.sort_by_key(|(act, a, s)| (a.sort_key(), *act, *s));
        let mut rejected_reason = None;
        for (act, a, s) in check_list {
            let res = preview.apply(&self.theater, act, a);
            if s == seq
                && act == actor
                && let Err(e) = res
            {
                rejected_reason = Some(e);
            }
        }
        if let Some(reason) = rejected_reason {
            self.send_to_seat(seat_idx, &ServerMsg::CommandRejected { seq, reason });
            return;
        }
        let hour = self.game.hour;
        self.pending_cmds.push(PendingCmd { seq, actor, action });
        self.send_to_seat(seat_idx, &ServerMsg::CommandAck { seq, hour });
    }

    fn handle_message(&mut self, conn_id: u64, msg: ClientMsg) {
        if let ClientMsg::Hello {
            protocol,
            player_name,
            requested_country,
            session_token,
            platform,
        } = msg
        {
            self.handle_hello(
                conn_id,
                protocol,
                player_name,
                requested_country,
                session_token,
                platform,
            );
            return;
        }
        let Some(&seat_idx) = self.conn_to_seat.get(&conn_id) else {
            return;
        };
        match msg {
            ClientMsg::Hello { .. } => {}
            ClientMsg::SubmitCommand { seq, action } => self.handle_submit(seat_idx, seq, action),
            ClientMsg::Ready { hour } => {
                if hour == self.game.hour {
                    let c = self.seats[seat_idx].country;
                    self.ready_hours.insert(c, hour);
                }
            }
            ClientMsg::SetSpeed { speed } => {
                let clamped = speed.min(2);
                self.speed = clamped;
                self.last_tick = Instant::now();
                let lobby = ServerMsg::LobbyUpdate {
                    seats: self.seat_infos(),
                    speed: self.speed,
                };
                self.broadcast(&lobby);
            }
            ClientMsg::RequestResync => {
                let snap = self.snapshot_msg();
                self.send_to_seat(seat_idx, &snap);
            }
            ClientMsg::Ping { nonce } => {
                self.send_to_seat(seat_idx, &ServerMsg::Pong { nonce });
            }
            ClientMsg::Leave => {
                self.disconnect_seat(seat_idx);
                self.seats[seat_idx].controller = SeatController::Ai;
                self.seats[seat_idx].token = None;
                self.seats[seat_idx].platform = None;
                let lobby = ServerMsg::LobbyUpdate {
                    seats: self.seat_infos(),
                    speed: self.speed,
                };
                self.broadcast(&lobby);
            }
        }
    }

    fn should_tick(&self) -> bool {
        if self.game.hour >= self.cfg.max_hour || self.game.hour >= self.game.end_hour {
            return false;
        }
        match self.cfg.mode {
            AdvanceMode::Lockstep { .. } => {
                if !self.lockstep_started || self.connected_human_count() == 0 {
                    return false;
                }
                self.seats
                    .iter()
                    .filter(|s| s.conn_id.is_some())
                    .all(|s| self.ready_hours.get(&s.country).copied() == Some(self.game.hour))
            }
            AdvanceMode::Realtime { base_ms_per_hour } => {
                if self.speed == 0 || self.connected_human_count() == 0 {
                    return false;
                }
                if self.cfg.pause_on_disconnect && !self.all_human_seats_connected() {
                    return false;
                }
                let div = if self.speed >= 2 { 6 } else { 1 };
                let interval = Duration::from_millis((base_ms_per_hour / div).max(20));
                self.last_tick.elapsed() >= interval
            }
        }
    }

    fn advance_tick(&mut self) {
        let hour = self.game.hour;
        let mut pending = std::mem::take(&mut self.pending_cmds);
        pending.sort_by_key(|p| (p.action.sort_key(), p.actor, p.seq));
        let mut bundle_actions = Vec::new();
        let mut rejects: Vec<(CountryId, u64, String)> = Vec::new();

        for cmd in pending {
            match self
                .game
                .apply(&self.theater, cmd.actor, cmd.action.clone())
            {
                Ok(()) => {
                    bundle_actions.push(RecordedAction {
                        hour,
                        actor: cmd.actor,
                        action: cmd.action,
                    });
                }
                Err(reason) => {
                    rejects.push((cmd.actor, cmd.seq, reason));
                }
            }
        }
        for (actor, seq, reason) in rejects {
            if let Some(idx) = self.seats.iter().position(|s| s.country == actor) {
                self.send_to_seat(idx, &ServerMsg::CommandRejected { seq, reason });
            }
        }

        // Run deterministic AI for all AI-controlled countries in ascending CountryId order.
        let ai_countries: Vec<CountryId> = self
            .seats
            .iter()
            .filter(|s| matches!(s.controller, SeatController::Ai))
            .map(|s| s.country)
            .collect();
        for cpu in ai_countries {
            let decisions = ai::decide(&self.theater, &self.game, cpu);
            for act in decisions {
                if self.game.apply(&self.theater, cpu, act.clone()).is_ok() {
                    bundle_actions.push(RecordedAction {
                        hour,
                        actor: cpu,
                        action: act,
                    });
                }
            }
        }

        self.game.tick(&self.theater);
        self.ready_hours.clear();
        self.last_tick = Instant::now();
        let state_sha256 = canonical_digest(&self.game);
        let bundle = ServerMsg::TickBundle {
            hour,
            actions: bundle_actions,
            next_hour: self.game.hour,
            state_sha256,
            seats: self.seat_infos(),
        };
        self.broadcast(&bundle);
    }
}

pub struct ServerHandle {
    addr: SocketAddr,
    tx: Sender<ServerEvent>,
    thread: Option<JoinHandle<()>>,
}

impl ServerHandle {
    pub fn spawn(cfg: ServerConfig) -> Result<Self, String> {
        let theater = cfg.scenario.load_theater()?;
        let canonical_player = theater.countries()[0].id;
        let end_hour = cfg
            .max_hour
            .max(theater.duration_hours())
            .clamp(MIN_CAMPAIGN_HOURS, MAX_CAMPAIGN_HOURS);
        let game = DiplomaticCampaign::new_with_duration(
            &theater,
            cfg.seed,
            canonical_player,
            cfg.intel,
            end_hour,
        );
        let listener = TcpListener::bind(&cfg.bind).map_err(|e| format!("bind failed: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("set_nonblocking failed: {e}"))?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel::<ServerEvent>();
        let accept_tx = tx.clone();

        let seats = theater
            .countries()
            .iter()
            .map(|c| SeatSlot {
                country: c.id,
                name: c.name.clone(),
                controller: SeatController::Ai,
                token: None,
                conn_id: None,
                stream: None,
                platform: None,
            })
            .collect();

        let mut state = ServerState {
            cfg,
            theater,
            game,
            seats,
            conn_to_seat: BTreeMap::new(),
            pending_streams: BTreeMap::new(),
            pending_cmds: Vec::new(),
            ready_hours: BTreeMap::new(),
            lockstep_started: false,
            speed: 1,
            last_tick: Instant::now(),
        };

        let thread = thread::spawn(move || {
            let mut next_conn_id = 1u64;
            let mut running = true;
            while running {
                loop {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            // Accepted sockets can inherit non-blocking mode from the listener on Windows.
                            if stream.set_nonblocking(false).is_err() {
                                continue;
                            }
                            let _ = stream.set_nodelay(true);
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                            let conn_id = next_conn_id;
                            next_conn_id += 1;
                            if let Ok(reader_stream) = stream.try_clone() {
                                let _ = accept_tx
                                    .send(ServerEvent::ClientConnected { conn_id, stream });
                                let rtx = accept_tx.clone();
                                thread::spawn(move || {
                                    let _ = reader_stream.set_read_timeout(None);
                                    let mut reader = BufReader::new(reader_stream);
                                    while let Ok(Some(msg)) = read_frame::<ClientMsg>(&mut reader) {
                                        if rtx
                                            .send(ServerEvent::ClientMessage { conn_id, msg })
                                            .is_err()
                                        {
                                            break;
                                        }
                                    }
                                    let _ = rtx.send(ServerEvent::ClientDisconnected { conn_id });
                                });
                            }
                        }
                        Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(_) => break,
                    }
                }

                loop {
                    match rx.try_recv() {
                        Ok(ServerEvent::ClientConnected { conn_id, stream }) => {
                            state.pending_streams.insert(conn_id, stream);
                        }
                        Ok(ServerEvent::ClientMessage { conn_id, msg }) => {
                            state.handle_message(conn_id, msg);
                        }
                        Ok(ServerEvent::ClientDisconnected { conn_id }) => {
                            state.pending_streams.remove(&conn_id);
                            if let Some(&seat_idx) = state.conn_to_seat.get(&conn_id) {
                                state.disconnect_seat(seat_idx);
                                let lobby = ServerMsg::LobbyUpdate {
                                    seats: state.seat_infos(),
                                    speed: state.speed,
                                };
                                state.broadcast(&lobby);
                            }
                        }
                        Ok(ServerEvent::Snapshot { reply }) => {
                            let json = state.game.encode();
                            let hash = sha256_hex(json.as_bytes());
                            let _ = reply.send((state.game.hour, json, hash));
                        }
                        Ok(ServerEvent::Shutdown) | Err(TryRecvError::Disconnected) => {
                            running = false;
                            break;
                        }
                        Err(TryRecvError::Empty) => break,
                    }
                }

                if running && state.should_tick() {
                    state.advance_tick();
                } else if running {
                    thread::sleep(Duration::from_millis(5));
                }
            }
        });

        Ok(Self {
            addr,
            tx,
            thread: Some(thread),
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn snapshot(&self) -> (u32, String, String) {
        let (rtx, rrx) = mpsc::channel();
        let _ = self.tx.send(ServerEvent::Snapshot { reply: rtx });
        rrx.recv_timeout(Duration::from_secs(5))
            .expect("server snapshot reply")
    }

    pub fn shutdown(mut self) {
        let _ = self.tx.send(ServerEvent::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(ServerEvent::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Clone, Debug)]
pub enum ClientEvent {
    TickAdvanced {
        hour: u32,
        actions: usize,
    },
    Synced {
        hour: u32,
    },
    CommandAck {
        seq: u64,
        hour: u32,
    },
    CommandRejected {
        seq: u64,
        reason: String,
    },
    DesyncDetected {
        hour: u32,
        expected: String,
        got: String,
    },
    LobbyUpdated {
        speed: usize,
    },
    Disconnected(String),
}

pub struct NetClient {
    scenario: ScenarioId,
    assigned: CountryId,
    reconnected: bool,
    game: DiplomaticCampaign,
    seats: Vec<SeatInfo>,
    speed: usize,
    max_hour: u32,
    connected: bool,
    last_sha256: String,
    desync_count: u32,
    resync_count: u32,
    next_seq: u64,
    write_stream: TcpStream,
    rx: Receiver<Result<ServerMsg, String>>,
    _reader: JoinHandle<()>,
}

impl NetClient {
    pub fn connect(
        addr: SocketAddr,
        player_name: &str,
        requested_country: Option<CountryId>,
        session_token: &str,
    ) -> Result<(Self, Theater), String> {
        let mut stream =
            TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| e.to_string())?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

        write_frame(
            &mut stream,
            &ClientMsg::Hello {
                protocol: PROTOCOL_VERSION,
                player_name: player_name.to_owned(),
                requested_country,
                session_token: session_token.to_owned(),
                platform: std::env::consts::OS.to_owned(),
            },
        )
        .map_err(|e| e.to_string())?;

        let read_clone = stream.try_clone().map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(read_clone);

        let (scenario, assigned, reconnected, max_hour, speed, seats) =
            match read_frame::<ServerMsg>(&mut reader).map_err(|e| e.to_string())? {
                Some(ServerMsg::Welcome {
                    protocol,
                    scenario,
                    assigned_country,
                    reconnected,
                    max_hour,
                    speed,
                    seats,
                    ..
                }) => {
                    if protocol != PROTOCOL_VERSION {
                        return Err(format!("protocol mismatch: {protocol}"));
                    }
                    (
                        scenario,
                        assigned_country,
                        reconnected,
                        max_hour,
                        speed,
                        seats,
                    )
                }
                Some(ServerMsg::Error { code, message }) => {
                    return Err(format!("{code}: {message}"));
                }
                other => return Err(format!("unexpected handshake response: {other:?}")),
            };

        let theater = scenario.load_theater()?;
        let (game, last_sha256, snap_seats) = match read_frame::<ServerMsg>(&mut reader)
            .map_err(|e| e.to_string())?
        {
            Some(ServerMsg::SyncSnapshot {
                state_json,
                state_sha256,
                seats,
                ..
            }) => {
                let loaded = DiplomaticCampaign::load(&theater, &state_json)
                    .ok_or_else(|| "SyncSnapshot failed replay validation".to_owned())?;
                let local_hash = canonical_digest(&loaded);
                if local_hash != state_sha256 {
                    return Err(format!(
                        "SyncSnapshot SHA-256 mismatch: expected {state_sha256}, got {local_hash}"
                    ));
                }
                (loaded, local_hash, seats)
            }
            Some(ServerMsg::Error { code, message }) => {
                return Err(format!("{code}: {message}"));
            }
            other => return Err(format!("missing initial SyncSnapshot: {other:?}")),
        };

        let _ = reader.get_ref().set_read_timeout(None);
        let (tx, rx) = mpsc::channel();
        let reader_handle = thread::spawn(move || {
            loop {
                match read_frame::<ServerMsg>(&mut reader) {
                    Ok(Some(msg)) => {
                        if tx.send(Ok(msg)).is_err() {
                            break;
                        }
                    }
                    Ok(None) => {
                        let _ = tx.send(Err("server closed connection".into()));
                        break;
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e.to_string()));
                        break;
                    }
                }
            }
        });

        let client = Self {
            scenario,
            assigned,
            reconnected,
            game,
            seats: if snap_seats.is_empty() {
                seats
            } else {
                snap_seats
            },
            speed,
            max_hour,
            connected: true,
            last_sha256,
            desync_count: 0,
            resync_count: 0,
            next_seq: 1,
            write_stream: stream,
            rx,
            _reader: reader_handle,
        };
        Ok((client, theater))
    }

    pub fn scenario(&self) -> ScenarioId {
        self.scenario
    }

    pub fn assigned_country(&self) -> CountryId {
        self.assigned
    }

    pub fn reconnected(&self) -> bool {
        self.reconnected
    }

    pub fn game(&self) -> &DiplomaticCampaign {
        &self.game
    }

    pub fn game_mut_for_test(&mut self) -> &mut DiplomaticCampaign {
        &mut self.game
    }

    pub fn seats(&self) -> &[SeatInfo] {
        &self.seats
    }

    pub fn speed(&self) -> usize {
        self.speed
    }

    pub fn max_hour(&self) -> u32 {
        self.max_hour
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn last_sha256(&self) -> &str {
        &self.last_sha256
    }

    pub fn desync_count(&self) -> u32 {
        self.desync_count
    }

    pub fn resync_count(&self) -> u32 {
        self.resync_count
    }

    pub fn connected_countries(&self) -> BTreeSet<CountryId> {
        self.seats
            .iter()
            .filter(|s| s.connected)
            .map(|s| s.country)
            .collect()
    }

    fn send(&mut self, msg: &ClientMsg) -> Result<(), String> {
        if !self.connected {
            return Err("disconnected from server".into());
        }
        write_frame(&mut self.write_stream, msg).map_err(|e| {
            self.connected = false;
            e.to_string()
        })
    }

    pub fn submit_command(&mut self, action: DiplomacyAction) -> Result<u64, String> {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.send(&ClientMsg::SubmitCommand { seq, action })?;
        Ok(seq)
    }

    pub fn send_ready(&mut self, hour: u32) -> Result<(), String> {
        self.send(&ClientMsg::Ready { hour })
    }

    pub fn set_speed(&mut self, speed: usize) -> Result<(), String> {
        self.send(&ClientMsg::SetSpeed { speed })
    }

    pub fn request_resync(&mut self) -> Result<(), String> {
        self.send(&ClientMsg::RequestResync)
    }

    pub fn leave(&mut self) {
        let _ = self.send(&ClientMsg::Leave);
        self.drop_connection();
    }

    pub fn drop_connection(&mut self) {
        self.connected = false;
        let _ = self.write_stream.shutdown(std::net::Shutdown::Both);
    }

    pub fn poll(&mut self, theater: &Theater) -> Vec<ClientEvent> {
        let mut events = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(Ok(ServerMsg::TickBundle {
                    hour,
                    actions,
                    next_hour,
                    state_sha256,
                    seats,
                })) => {
                    self.seats = seats;
                    let mut replay_ok = self.game.hour == hour;
                    let count = actions.len();
                    if replay_ok {
                        for rec in actions {
                            if self.game.apply(theater, rec.actor, rec.action).is_err() {
                                replay_ok = false;
                                break;
                            }
                        }
                    }
                    if replay_ok {
                        self.game.tick(theater);
                    }
                    let got = canonical_digest(&self.game);
                    if replay_ok && self.game.hour == next_hour && got == state_sha256 {
                        self.last_sha256 = got;
                        events.push(ClientEvent::TickAdvanced {
                            hour: next_hour,
                            actions: count,
                        });
                    } else {
                        self.desync_count += 1;
                        let _ = self.request_resync();
                        events.push(ClientEvent::DesyncDetected {
                            hour: next_hour,
                            expected: state_sha256,
                            got,
                        });
                    }
                }
                Ok(Ok(ServerMsg::SyncSnapshot {
                    hour,
                    state_json,
                    state_sha256,
                    seats,
                })) => {
                    self.seats = seats;
                    if let Some(loaded) = DiplomaticCampaign::load(theater, &state_json) {
                        let got = canonical_digest(&loaded);
                        if got == state_sha256 {
                            self.game = loaded;
                            self.last_sha256 = got;
                            self.resync_count += 1;
                            events.push(ClientEvent::Synced { hour });
                            continue;
                        }
                    }
                    self.desync_count += 1;
                    events.push(ClientEvent::DesyncDetected {
                        hour,
                        expected: state_sha256,
                        got: "invalid_snapshot".into(),
                    });
                }
                Ok(Ok(ServerMsg::CommandAck { seq, hour })) => {
                    events.push(ClientEvent::CommandAck { seq, hour });
                }
                Ok(Ok(ServerMsg::CommandRejected { seq, reason })) => {
                    events.push(ClientEvent::CommandRejected { seq, reason });
                }
                Ok(Ok(ServerMsg::LobbyUpdate { seats, speed })) => {
                    self.seats = seats;
                    self.speed = speed;
                    events.push(ClientEvent::LobbyUpdated { speed });
                }
                Ok(Ok(ServerMsg::Error { code, message })) => {
                    events.push(ClientEvent::Disconnected(format!("{code}: {message}")));
                }
                Ok(Ok(ServerMsg::Welcome { .. } | ServerMsg::Pong { .. })) => {}
                Ok(Err(reason)) => {
                    if self.connected {
                        self.connected = false;
                        events.push(ClientEvent::Disconnected(reason));
                    }
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.connected {
                        self.connected = false;
                        events.push(ClientEvent::Disconnected("reader channel closed".into()));
                    }
                    break;
                }
            }
        }
        events
    }

    pub fn wait_for_hour(
        &mut self,
        theater: &Theater,
        target: u32,
        timeout: Duration,
    ) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        while self.game.hour < target {
            if Instant::now() >= deadline {
                return Err(format!(
                    "timed out waiting for H{target} (at H{})",
                    self.game.hour
                ));
            }
            let _ = self.poll(theater);
            if !self.connected {
                return Err("disconnected while waiting for hour".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }
}
