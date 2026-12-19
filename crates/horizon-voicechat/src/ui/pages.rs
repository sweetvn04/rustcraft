//! In-game UI pages registered with `horizon_hooks::pages`.

use std::{collections::HashSet, sync::Mutex};

use horizon_hooks::pages::{self, Act, Label, Page, Place, Row};

use crate::{
    audio::{capture::list_input_devices, dsp::VoiceMode},
    net::VoiceStatus,
    protocol::GroupType,
};

pub const PAGE_SETTINGS_ID: &str = "horizon-voicechat.settings";
pub const PAGE_GROUPS_ID: &str = "horizon-voicechat.groups";
pub const PAGE_CREATE_GROUP_ID: &str = "horizon-voicechat.create_group";
pub const PAGE_JOIN_PASSWORD_ID: &str = "horizon-voicechat.join_password";
pub const PAGE_VOLUMES_ID: &str = "horizon-voicechat.volumes";

pub static SETTINGS_PAGE: VoiceSettingsPage = VoiceSettingsPage;
pub static GROUPS_PAGE: VoiceGroupsPage = VoiceGroupsPage::new();
pub static CREATE_GROUP_PAGE: CreateGroupPage = CreateGroupPage::new();
pub static JOIN_PASSWORD_PAGE: JoinPasswordPage = JoinPasswordPage::new();
pub static VOLUMES_PAGE: PlayerVolumesPage = PlayerVolumesPage::new();

pub fn register() {
    for page in [
        &SETTINGS_PAGE as &'static dyn Page,
        &GROUPS_PAGE as &'static dyn Page,
        &CREATE_GROUP_PAGE as &'static dyn Page,
        &JOIN_PASSWORD_PAGE as &'static dyn Page,
        &VOLUMES_PAGE as &'static dyn Page,
    ] {
        if let Err(err) = pages::register(page) {
            log::warn!("Failed to register voice chat page {}: {err}", page.id());
        }
    }
}

fn db_to_meter(db: f32) -> f32 {
    if db <= -120.0 {
        0.0
    } else {
        ((db + 80.0) / 80.0).clamp(0.0, 1.0)
    }
}

fn cycle_group_type(current: GroupType, back: bool) -> GroupType {
    match (current, back) {
        (GroupType::Normal, false) | (GroupType::Isolated, true) => GroupType::Open,
        (GroupType::Open, false) | (GroupType::Normal, true) => GroupType::Isolated,
        (GroupType::Isolated, false) | (GroupType::Open, true) => GroupType::Normal,
    }
}

pub struct VoiceSettingsPage;

impl VoiceSettingsPage {
    fn device_choices() -> Vec<Option<String>> {
        let mut out = vec![None];
        for name in list_input_devices() {
            out.push(Some(name));
        }
        out
    }
}

impl Page for VoiceSettingsPage {
    fn id(&self) -> &'static str {
        PAGE_SETTINGS_ID
    }

    fn title(&self) -> &'static str {
        "voicechat.page.settings"
    }

    fn place(&self) -> Place {
        Place::Pause
    }

    fn rows(&self, rows: &mut Vec<Row>) {
        let backend = crate::backend();
        let s = backend.config().snapshot();
        let controls = backend.controls();
        let db = controls.last_db();
        let testing = backend.is_mic_test();
        let transmitting = controls
            .transmitting
            .load(std::sync::atomic::Ordering::Acquire);
        let tx = if transmitting {
            if testing { " [LOOPBACK TX]" } else { " [TX]" }
        } else {
            ""
        };
        let mute_tag = if s.disabled {
            " [VOICE OFF]"
        } else if s.muted {
            " [MUTED]"
        } else {
            ""
        };
        let status_line = if let Some(err) = backend.mic_error()
            && (testing || matches!(backend.status(), VoiceStatus::Udp(_)))
        {
            format!("Mic error: {err}")
        } else if testing {
            let udp_note = if matches!(backend.status(), VoiceStatus::Udp(_)) {
                " (UDP paused)"
            } else {
                ""
            };
            format!("Mic Test | Mic: {db:.1} dB{tx}{mute_tag}{udp_note}")
        } else {
            match backend.status() {
                VoiceStatus::Disconnected => {
                    "Not in multiplayer server (enable Mic Test below to check mic)".to_owned()
                }
                VoiceStatus::AwaitingSecret => "Waiting for server secret...".to_owned(),
                VoiceStatus::Error => "UDP error / timed out".to_owned(),
                VoiceStatus::Udp(phase) => {
                    format!("UDP: {phase:?} | Mic: {db:.1} dB{tx}{mute_tag}")
                }
            }
        };

        let meter_value = if s.muted || s.disabled {
            0.0
        } else {
            db_to_meter(db)
        };
        let vad_marker =
            (s.mode == VoiceMode::VoiceActivation).then(|| db_to_meter(s.vad_threshold_db));

        rows.push(Row::Heading("voicechat.heading.status")); // 0
        rows.push(Row::Note(status_line)); // 1
        rows.push(Row::meter(meter_value, vad_marker, transmitting)); // 2
        rows.push(Row::Toggle {
            label: "voicechat.opt.mic_test",
            on: testing,
        }); // 3
        rows.push(Row::Heading("voicechat.heading.navigation")); // 4
        rows.push(
            Row::button("voicechat.opt.open_groups")
                .half()
                .active(backend.groups_enabled()),
        ); // 5
        rows.push(Row::button("voicechat.opt.open_volumes").half()); // 6
        rows.push(Row::Heading("voicechat.heading.audio")); // 7
        rows.push(Row::Slider {
            label: "voicechat.opt.master_volume",
            value: (s.master_volume / 2.0).clamp(0.0, 1.0),
            text: Label::Value(format!("{}%", (s.master_volume * 100.0).round() as i32)),
        }); // 8
        rows.push(Row::Slider {
            label: "voicechat.opt.mic_gain",
            value: (s.mic_gain / 4.0).clamp(0.0, 1.0),
            text: Label::Value(format!("{}%", (s.mic_gain * 100.0).round() as i32)),
        }); // 9
        rows.push(Row::Cycle {
            label: "voicechat.opt.mode",
            value: Label::Key(match s.mode {
                VoiceMode::VoiceActivation => "voicechat.mode.vad",
                VoiceMode::PushToTalk => "voicechat.mode.ptt",
            }),
        }); // 10
        rows.push(Row::Slider {
            label: "voicechat.opt.vad_threshold",
            value: ((s.vad_threshold_db + 100.0) / 90.0).clamp(0.0, 1.0),
            text: Label::Value(format!("{:.0} dB", s.vad_threshold_db)),
        }); // 11
        rows.push(Row::Toggle {
            label: "voicechat.opt.denoise",
            on: s.denoise,
        }); // 12
        rows.push(Row::Cycle {
            label: "voicechat.opt.input_device",
            value: match &s.input_device {
                Some(name) => Label::Value(name.clone()),
                None => Label::Key("voicechat.device.default"),
            },
        }); // 13
        rows.push(Row::Toggle {
            label: "voicechat.opt.muted",
            on: s.muted,
        }); // 14
        rows.push(Row::Toggle {
            label: "voicechat.opt.disabled",
            on: s.disabled,
        }); // 15
    }

    fn act(&self, row: usize, act: Act) {
        let backend = crate::backend();
        let cfg = backend.config();
        let back = matches!(act, Act::PressBack);
        match (row, act) {
            (3, Act::Press | Act::PressBack) => {
                backend.toggle_mic_test();
            }
            (5, Act::Press) => {
                if backend.groups_enabled() {
                    pages::open(PAGE_GROUPS_ID);
                }
            }
            (6, Act::Press) => pages::open(PAGE_VOLUMES_ID),
            (8, Act::Slide(v)) => {
                let vol = ((v.clamp(0.0, 1.0) * 200.0).round() / 100.0).clamp(0.0, 2.0);
                cfg.update(|s| s.master_volume = vol);
            }
            (9, Act::Slide(v)) => {
                let gain = ((v.clamp(0.0, 1.0) * 400.0).round() / 100.0).clamp(0.0, 4.0);
                cfg.update(|s| s.mic_gain = gain);
            }
            (10, Act::Press | Act::PressBack) => {
                cfg.update(|s| {
                    s.mode = match s.mode {
                        VoiceMode::VoiceActivation => VoiceMode::PushToTalk,
                        VoiceMode::PushToTalk => VoiceMode::VoiceActivation,
                    };
                });
            }
            (11, Act::Slide(v)) => {
                let db = (-100.0 + v.clamp(0.0, 1.0) * 90.0)
                    .round()
                    .clamp(-100.0, -10.0);
                cfg.update(|s| s.vad_threshold_db = db);
            }
            (12, Act::Press | Act::PressBack) => {
                cfg.update(|s| s.denoise = !s.denoise);
            }
            (13, Act::Press | Act::PressBack) => {
                let choices = Self::device_choices();
                cfg.update(|s| {
                    let cur = choices
                        .iter()
                        .position(|c| *c == s.input_device)
                        .unwrap_or(0);
                    let next = if back {
                        (cur + choices.len() - 1) % choices.len()
                    } else {
                        (cur + 1) % choices.len()
                    };
                    s.input_device = choices[next].clone();
                });
            }
            (14, Act::Press | Act::PressBack) => {
                backend.toggle_muted();
            }
            (15, Act::Press | Act::PressBack) => {
                backend.toggle_disabled();
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct GroupsUiMap {
    leave_row: Option<usize>,
    create_row: Option<usize>,
    back_row: Option<usize>,
    group_rows: Vec<(usize, u128)>,
    hint_msg: Option<String>,
}

pub struct VoiceGroupsPage {
    ui: Mutex<GroupsUiMap>,
}

impl VoiceGroupsPage {
    pub const fn new() -> Self {
        Self {
            ui: Mutex::new(GroupsUiMap {
                leave_row: None,
                create_row: None,
                back_row: None,
                group_rows: Vec::new(),
                hint_msg: None,
            }),
        }
    }

    pub(crate) fn set_hint(&self, msg: Option<String>) {
        self.ui.lock().unwrap_or_else(|e| e.into_inner()).hint_msg = msg;
    }
}

impl Default for VoiceGroupsPage {
    fn default() -> Self {
        Self::new()
    }
}

impl Page for VoiceGroupsPage {
    fn id(&self) -> &'static str {
        PAGE_GROUPS_ID
    }

    fn title(&self) -> &'static str {
        "voicechat.page.groups"
    }

    fn place(&self) -> Place {
        Place::HorizonSettings
    }

    fn rows(&self, rows: &mut Vec<Row>) {
        let backend = crate::backend();
        let groups: Vec<_> = backend.groups().into_iter().filter(|g| !g.hidden).collect();
        let own = backend.own_group();
        let states = backend.player_states();

        let current_summary = match &own {
            Some(g) => {
                let members: Vec<&str> = states
                    .iter()
                    .filter(|p| p.group == Some(g.id))
                    .map(|p| p.name.as_str())
                    .collect();
                if members.is_empty() {
                    format!("{} ({:?})", g.name, g.group_type)
                } else {
                    format!("{} ({:?}) - {}", g.name, g.group_type, members.join(", "))
                }
            }
            None => "Not in any group".to_owned(),
        };

        rows.push(Row::Heading("voicechat.heading.current_group"));
        rows.push(Row::Note(current_summary));
        let leave_row = rows.len();
        rows.push(Row::button("voicechat.opt.leave_group").active(own.is_some()));

        rows.push(Row::Heading("voicechat.heading.join_group"));
        let mut group_rows = Vec::with_capacity(groups.len());
        if groups.is_empty() {
            rows.push(Row::Note("No groups on server yet".to_owned()));
        } else {
            for g in &groups {
                let count = states.iter().filter(|p| p.group == Some(g.id)).count();
                let is_mine = own.as_ref().is_some_and(|o| o.id == g.id);
                let lock = if g.has_password { "[PW] " } else { "" };
                let joined = if is_mine { " [Active]" } else { "" };
                let row_idx = rows.len();
                rows.push(
                    Row::label_button(Label::Value(format!(
                        "{lock}{} ({:?}) - {count}{joined}",
                        g.name, g.group_type
                    )))
                    .active(!is_mine && backend.groups_enabled()),
                );
                group_rows.push((row_idx, g.id));
            }
        }

        let mut ui = self.ui.lock().unwrap_or_else(|e| e.into_inner());
        let notice = backend.last_group_error().or_else(|| ui.hint_msg.clone());
        if let Some(msg) = notice {
            rows.push(Row::Note(msg));
        }

        let create_row = rows.len();
        rows.push(
            Row::button("voicechat.opt.new_group")
                .half()
                .active(backend.groups_enabled()),
        );
        let back_row = rows.len();
        rows.push(Row::button("voicechat.opt.back_settings").half());

        ui.leave_row = Some(leave_row);
        ui.create_row = Some(create_row);
        ui.back_row = Some(back_row);
        ui.group_rows = group_rows;
    }

    fn act(&self, row: usize, act: Act) {
        if !matches!(act, Act::Press) {
            return;
        }
        let backend = crate::backend();
        let (leave_row, create_row, back_row, group_id) = {
            let ui = self.ui.lock().unwrap_or_else(|e| e.into_inner());
            (
                ui.leave_row,
                ui.create_row,
                ui.back_row,
                ui.group_rows
                    .iter()
                    .find(|(r, _)| *r == row)
                    .map(|(_, id)| *id),
            )
        };
        if Some(row) == leave_row {
            backend.leave_group();
            self.set_hint(None);
            return;
        }
        if Some(row) == create_row {
            if backend.groups_enabled() {
                CREATE_GROUP_PAGE.prepare(backend.own_name());
                pages::open(PAGE_CREATE_GROUP_ID);
            }
            return;
        }
        if Some(row) == back_row {
            pages::open(PAGE_SETTINGS_ID);
            return;
        }
        if let Some(gid) = group_id
            && let Some(group) = backend.groups().into_iter().find(|g| g.id == gid)
        {
            self.set_hint(None);
            if group.has_password {
                JOIN_PASSWORD_PAGE.prepare(&group);
                pages::open(PAGE_JOIN_PASSWORD_ID);
            } else if let Err(err) = backend.join_group(group.id, None) {
                self.set_hint(Some(err.to_string()));
            }
        }
    }
}

struct CreateGroupState {
    name: String,
    password: String,
    group_type: GroupType,
    error: Option<String>,
}

impl CreateGroupState {
    const fn empty() -> Self {
        Self {
            name: String::new(),
            password: String::new(),
            group_type: GroupType::Normal,
            error: None,
        }
    }
}

pub struct CreateGroupPage {
    state: Mutex<CreateGroupState>,
}

impl CreateGroupPage {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(CreateGroupState::empty()),
        }
    }

    pub fn prepare(&self, player_name: Option<String>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.name = player_name
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty())
            .map_or_else(|| "Squad".to_owned(), |n| format!("{n}'s Group"));
        s.password.clear();
        s.group_type = GroupType::Normal;
        s.error = None;
    }

    fn submit(&self) {
        let backend = crate::backend();
        let (name, password, group_type) = {
            let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (s.name.clone(), s.password.clone(), s.group_type)
        };
        let pw = (!password.trim().is_empty()).then_some(password.as_str());
        match backend.create_group(&name, pw, group_type) {
            Ok(()) => {
                GROUPS_PAGE.set_hint(None);
                pages::open(PAGE_GROUPS_ID);
            }
            Err(err) => {
                self.state.lock().unwrap_or_else(|e| e.into_inner()).error = Some(err.to_string());
            }
        }
    }
}

impl Default for CreateGroupPage {
    fn default() -> Self {
        Self::new()
    }
}

impl Page for CreateGroupPage {
    fn id(&self) -> &'static str {
        PAGE_CREATE_GROUP_ID
    }

    fn title(&self) -> &'static str {
        "voicechat.page.create_group"
    }

    fn place(&self) -> Place {
        Place::Subpage
    }

    fn rows(&self, rows: &mut Vec<Row>) {
        let backend = crate::backend();
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        rows.push(Row::field("voicechat.opt.group_name", s.name.clone()).max(24)); // 0
        rows.push(Row::field("voicechat.opt.group_password", s.password.clone()).max(24)); // 1
        rows.push(Row::Cycle {
            label: "voicechat.opt.group_type",
            value: Label::Key(match s.group_type {
                GroupType::Normal => "voicechat.group_type.normal",
                GroupType::Open => "voicechat.group_type.open",
                GroupType::Isolated => "voicechat.group_type.isolated",
            }),
        }); // 2
        let note = s.error.clone().unwrap_or_else(|| match s.group_type {
            GroupType::Normal => "Normal: group audio only, hears nobody outside".to_owned(),
            GroupType::Open => "Open: hears group + nearby players outside".to_owned(),
            GroupType::Isolated => "Isolated: fully separated from outside audio".to_owned(),
        });
        rows.push(Row::Note(note)); // 3
        rows.push(
            Row::button("voicechat.opt.create_group")
                .half()
                .active(backend.groups_enabled()),
        ); // 4
        rows.push(Row::button("gui.cancel").half()); // 5
    }

    fn act(&self, row: usize, act: Act) {
        let back = matches!(act, Act::PressBack);
        match (row, act) {
            (0, Act::Edit(val)) => {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                s.name = val;
                s.error = None;
            }
            (1, Act::Edit(val)) => {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                s.password = val;
                s.error = None;
            }
            (0 | 1, Act::Submit) | (4, Act::Press) => self.submit(),
            (2, Act::Press | Act::PressBack) => {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                s.group_type = cycle_group_type(s.group_type, back);
            }
            (5, Act::Press) => pages::open(PAGE_GROUPS_ID),
            _ => {}
        }
    }
}

struct JoinPasswordState {
    group_id: u128,
    group_name: String,
    group_type: GroupType,
    password: String,
    error: Option<String>,
}

impl JoinPasswordState {
    const fn empty() -> Self {
        Self {
            group_id: 0,
            group_name: String::new(),
            group_type: GroupType::Normal,
            password: String::new(),
            error: None,
        }
    }
}

pub struct JoinPasswordPage {
    state: Mutex<JoinPasswordState>,
}

impl JoinPasswordPage {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(JoinPasswordState::empty()),
        }
    }

    pub fn prepare(&self, group: &crate::protocol::ClientGroup) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.group_id = group.id;
        s.group_name.clone_from(&group.name);
        s.group_type = group.group_type;
        s.password.clear();
        s.error = None;
    }

    fn submit(&self) {
        let backend = crate::backend();
        let (group_id, password) = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if s.password.trim().is_empty() {
                s.error = Some("Password cannot be empty".to_owned());
                return;
            }
            (s.group_id, s.password.clone())
        };
        match backend.join_group(group_id, Some(&password)) {
            Ok(()) => {
                GROUPS_PAGE.set_hint(None);
                pages::open(PAGE_GROUPS_ID);
            }
            Err(err) => {
                self.state.lock().unwrap_or_else(|e| e.into_inner()).error = Some(err.to_string());
            }
        }
    }
}

impl Default for JoinPasswordPage {
    fn default() -> Self {
        Self::new()
    }
}

impl Page for JoinPasswordPage {
    fn id(&self) -> &'static str {
        PAGE_JOIN_PASSWORD_ID
    }

    fn title(&self) -> &'static str {
        "voicechat.page.join_password"
    }

    fn place(&self) -> Place {
        Place::Subpage
    }

    fn rows(&self, rows: &mut Vec<Row>) {
        let backend = crate::backend();
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        rows.push(Row::Note(format!("{} ({:?})", s.group_name, s.group_type))); // 0
        rows.push(Row::field("voicechat.opt.group_password", s.password.clone()).max(24)); // 1
        rows.push(Row::Note(s.error.clone().unwrap_or_default())); // 2
        rows.push(
            Row::button("voicechat.opt.join_group")
                .half()
                .active(backend.groups_enabled()),
        ); // 3
        rows.push(Row::button("gui.cancel").half()); // 4
    }

    fn act(&self, row: usize, act: Act) {
        match (row, act) {
            (1, Act::Edit(val)) => {
                let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                s.password = val;
                s.error = None;
            }
            (1, Act::Submit) | (3, Act::Press) => self.submit(),
            (4, Act::Press) => pages::open(PAGE_GROUPS_ID),
            _ => {}
        }
    }
}

#[derive(Clone)]
enum VolumeTarget {
    Player(u128),
    Category(String),
}

pub struct PlayerVolumesPage {
    targets: Mutex<Vec<(usize, VolumeTarget)>>,
}

impl PlayerVolumesPage {
    pub const fn new() -> Self {
        Self {
            targets: Mutex::new(Vec::new()),
        }
    }
}

impl Default for PlayerVolumesPage {
    fn default() -> Self {
        Self::new()
    }
}

impl Page for PlayerVolumesPage {
    fn id(&self) -> &'static str {
        PAGE_VOLUMES_ID
    }

    fn title(&self) -> &'static str {
        "voicechat.page.volumes"
    }

    fn place(&self) -> Place {
        Place::HorizonSettings
    }

    fn rows(&self, rows: &mut Vec<Row>) {
        let backend = crate::backend();
        let cfg = backend.config().snapshot();
        let own = backend.own_uuid();

        let mut players: Vec<(u128, String, bool)> = Vec::new();
        let mut seen = HashSet::new();
        for ps in backend.player_states() {
            if Some(ps.uuid) == own {
                continue;
            }
            seen.insert(ps.uuid);
            players.push((ps.uuid, ps.name, !ps.disconnected));
        }
        for (uuid, name) in &cfg.known_players {
            if Some(*uuid) == own || seen.contains(uuid) {
                continue;
            }
            players.push((*uuid, name.clone(), false));
        }
        players.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
        });

        let categories = backend.categories();

        let mut mapping = Vec::new();
        rows.push(Row::Heading("voicechat.heading.players"));
        if players.is_empty() {
            rows.push(Row::Note("No other players recorded yet".to_owned()));
        } else {
            for (uuid, name, online) in players {
                let vol = cfg.player_volume(uuid);
                let tag = if online { "" } else { " (offline)" };
                let row_idx = rows.len();
                rows.push(Row::Slider {
                    label: "voicechat.opt.player_volume",
                    value: (vol / 2.0).clamp(0.0, 1.0),
                    text: Label::Value(format!("{name}{tag}: {}%", (vol * 100.0).round() as i32)),
                });
                mapping.push((row_idx, VolumeTarget::Player(uuid)));
            }
        }

        if !categories.is_empty() {
            rows.push(Row::Heading("voicechat.heading.categories"));
            for cat in categories {
                let vol = cfg.category_volumes.get(&cat.id).copied().unwrap_or(1.0);
                let row_idx = rows.len();
                rows.push(Row::Slider {
                    label: "voicechat.opt.category_volume",
                    value: (vol / 2.0).clamp(0.0, 1.0),
                    text: Label::Value(format!("{}: {}%", cat.name, (vol * 100.0).round() as i32)),
                });
                mapping.push((row_idx, VolumeTarget::Category(cat.id)));
            }
        }

        rows.push(Row::button("voicechat.opt.back_settings"));
        *self.targets.lock().unwrap_or_else(|e| e.into_inner()) = mapping;
    }

    fn act(&self, row: usize, act: Act) {
        let backend = crate::backend();
        match act {
            Act::Slide(v) => {
                let target = self
                    .targets
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .find(|(idx, _)| *idx == row)
                    .map(|(_, t)| t.clone());
                let Some(target) = target else {
                    return;
                };
                let vol = ((v.clamp(0.0, 1.0) * 200.0).round() / 100.0).clamp(0.0, 2.0);
                match target {
                    VolumeTarget::Player(uuid) => {
                        backend.config().update(|s| s.set_player_volume(uuid, vol));
                    }
                    VolumeTarget::Category(cat) => {
                        backend
                            .config()
                            .update(|s| s.set_category_volume(&cat, vol));
                    }
                }
            }
            Act::Press => {
                // Back button sits right after the last target row.
                let is_back = self
                    .targets
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .all(|(idx, _)| *idx != row);
                if is_back {
                    pages::open(PAGE_SETTINGS_ID);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::PlayerState;
    use horizon_hooks::voice::{Backend, ServerJoin};

    #[test]
    fn settings_page_updates_voice_config_cleanly() {
        let page = VoiceSettingsPage;
        let mut rows = Vec::new();
        page.rows(&mut rows);
        assert!(rows.len() >= 16);

        page.act(8, Act::Slide(0.75)); // 150% master volume
        page.act(10, Act::Press); // switch VAD -> PTT
        page.act(12, Act::Press); // toggle denoise
        let snap = crate::backend().config().snapshot();
        assert!((snap.master_volume - 1.5).abs() < 1e-3);
        assert_eq!(snap.mode, VoiceMode::PushToTalk);
        assert!(!snap.denoise);
    }

    #[test]
    fn groups_and_create_form_support_custom_names_passwords_and_one_click_join() {
        use crate::protocol::{ClientGroup, SecretPacket, VoiceCodec, channels};
        use horizon_hooks::pages::engine as pages_engine;

        let backend = crate::backend();
        backend.on_play_login(&ServerJoin {
            peer_ip: Some("127.0.0.1".into()),
            address: "127.0.0.1:25565".into(),
            player_uuid: 1,
        });
        let player = PlayerState {
            disabled: false,
            disconnected: false,
            uuid: 1,
            name: "sweetvn2004".into(),
            group: None,
        };
        backend.on_custom_payload(channels::CHANNEL_PLAYER_STATE, &player.encode().unwrap());
        backend.on_custom_payload(
            channels::CHANNEL_SECRET,
            &SecretPacket {
                secret: crate::protocol::VoiceSecret::new([7; 16]),
                server_port: 24454,
                player_uuid: 1,
                codec: VoiceCodec::Voip,
                mtu_size: 1024,
                voice_chat_distance: 48.0,
                keep_alive: 1000,
                groups_enabled: true,
                voice_host: "127.0.0.1".into(),
                allow_recording: true,
            }
            .encode()
            .unwrap(),
        );
        let public_grp = ClientGroup {
            id: 10,
            name: "Alpha".into(),
            has_password: false,
            persistent: false,
            hidden: false,
            group_type: GroupType::Open,
        };
        let locked_grp = ClientGroup {
            id: 20,
            name: "Vault".into(),
            has_password: true,
            persistent: false,
            hidden: false,
            group_type: GroupType::Isolated,
        };
        backend.on_custom_payload(channels::CHANNEL_ADD_GROUP, &public_grp.encode().unwrap());
        backend.on_custom_payload(channels::CHANNEL_ADD_GROUP, &locked_grp.encode().unwrap());

        let groups_page = VoiceGroupsPage::new();
        let mut rows = Vec::new();
        groups_page.rows(&mut rows);

        let alpha_row = rows
            .iter()
            .position(|r| matches!(r, Row::LabelButton { label: Label::Value(t), .. } if t.starts_with("Alpha")))
            .unwrap();
        let vault_row = rows
            .iter()
            .position(|r| matches!(r, Row::LabelButton { label: Label::Value(t), .. } if t.starts_with("[PW] Vault")))
            .unwrap();

        let _ = pages_engine::take_open();
        groups_page.act(alpha_row, Act::Press);
        let mut sent = Vec::new();
        backend.tick(&mut |p| sent.push(p));
        assert!(
            sent.iter()
                .any(|p| p.channel == channels::CHANNEL_SET_GROUP)
        );

        groups_page.act(vault_row, Act::Press);
        assert_eq!(pages_engine::take_open(), Some(PAGE_JOIN_PASSWORD_ID));

        let mut pw_rows = Vec::new();
        JOIN_PASSWORD_PAGE.rows(&mut pw_rows);
        assert!(matches!(pw_rows[1], Row::Field { .. }));
        JOIN_PASSWORD_PAGE.act(1, Act::Edit("secret12".into()));
        JOIN_PASSWORD_PAGE.act(1, Act::Submit);
        assert_eq!(pages_engine::take_open(), Some(PAGE_GROUPS_ID));

        CREATE_GROUP_PAGE.prepare(backend.own_name());
        let mut create_rows = Vec::new();
        CREATE_GROUP_PAGE.rows(&mut create_rows);
        assert!(matches!(
            &create_rows[0],
            Row::Field { text, .. } if text == "sweetvn2004's Group"
        ));
        CREATE_GROUP_PAGE.act(0, Act::Edit("My Custom Squad".into()));
        CREATE_GROUP_PAGE.act(1, Act::Edit("pass".into()));
        CREATE_GROUP_PAGE.act(2, Act::Press); // Normal -> Open
        CREATE_GROUP_PAGE.act(4, Act::Press); // Create Group
        assert_eq!(pages_engine::take_open(), Some(PAGE_GROUPS_ID));

        sent.clear();
        backend.tick(&mut |p| sent.push(p));
        assert!(
            sent.iter()
                .any(|p| p.channel == channels::CHANNEL_CREATE_GROUP)
        );

        backend.on_disconnect();
    }

    #[test]
    fn player_volumes_page_maps_dynamic_slider_rows_to_player_uuids() {
        let backend = crate::backend();
        backend.on_play_login(&ServerJoin {
            peer_ip: Some("127.0.0.1".into()),
            address: "127.0.0.1:25565".into(),
            player_uuid: 1,
        });
        let p = PlayerState {
            disabled: false,
            disconnected: false,
            uuid: 999,
            name: "Zoe".into(),
            group: None,
        };
        backend.on_custom_payload(
            crate::protocol::channels::CHANNEL_PLAYER_STATE,
            &p.encode().unwrap(),
        );

        let page = PlayerVolumesPage::new();
        let mut rows = Vec::new();
        page.rows(&mut rows);
        let zoe_row = rows
            .iter()
            .position(
                |r| matches!(r, Row::Slider { text: Label::Value(t), .. } if t.starts_with("Zoe")),
            )
            .unwrap();
        page.act(zoe_row, Act::Slide(0.25)); // 50%
        assert!((backend.config().snapshot().player_volume(999) - 0.5).abs() < 1e-3);

        backend.on_disconnect();
    }
}
