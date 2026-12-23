pub fn is_nano(model_type: &str) -> bool {
    matches!(model_type, "mistral_large5" | "nemochonk")
}

/// Nano's text bridge rejects MCP even if no servers are configured.
pub fn mcp_available(model_type: &str) -> bool {
    !is_nano(model_type)
}

/// Keep Nano on the target decoder even if another engine advertises a head.
pub fn mtp_available(model_type: &str, supported: Option<bool>) -> bool {
    let expected = matches!(
        model_type,
        "qwen3_5" | "qwen3_5_moe" | "qwen4_exp" | "qwen4_moe"
    );
    !is_nano(model_type) && supported.unwrap_or(expected)
}

/// The Agent server selects its head at startup. Older servers omit the built-in flag.
pub fn builtin_mtp(model_type: &str, reported: bool, agent: bool, supported: Option<bool>) -> bool {
    reported
        || model_type == "qwen4_exp"
        || (model_type == "qwen4_moe" && (agent || supported.is_none()))
}

pub const LFM3_Q5_DFLASH2_VARIABLE: &str = "MLXL3_LFM3_Q5_DFLASH2";

/// Let the Agent server detect the draft on M5. Preserve explicit overrides.
pub fn lfm3_q5_dflash_env(
    inherited: Option<&std::ffi::OsStr>,
) -> Option<(&'static str, &'static str)> {
    inherited
        .is_none()
        .then_some((LFM3_Q5_DFLASH2_VARIABLE, "1"))
}

/// Omitting the field turns the draft off on the next Agent request.
pub fn agent_dflash_width(
    supported: bool,
    enabled: bool,
    width: i64,
    fixed: Option<i64>,
) -> Option<i64> {
    if !supported || !enabled {
        return None;
    }
    match fixed {
        Some(w) => (1..=6).contains(&w).then_some(w),
        None => (1..=15).contains(&width).then_some(width),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unload {
    Hidden,
    Busy,
    Ready,
}

impl Unload {
    pub fn control(
        resident_or_loading: bool,
        composer_busy: bool,
        server_holds_model: bool,
    ) -> Self {
        if !resident_or_loading {
            Self::Hidden
        } else if composer_busy || server_holds_model {
            Self::Busy
        } else {
            Self::Ready
        }
    }
}

/// Return submits only a ready draft. Clicking Stop is an explicit action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerAction {
    Stop,
    Disabled,
    ChooseModel,
    Send,
}

impl ComposerAction {
    pub fn for_draft(
        busy: bool,
        server: bool,
        has_content: bool,
        attachments_blocked: bool,
        has_model: bool,
    ) -> Self {
        if busy {
            Self::Stop
        } else if server || !has_content || attachments_blocked {
            Self::Disabled
        } else if has_model {
            Self::Send
        } else {
            Self::ChooseModel
        }
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(16)]
fn agent_model_controls() {
    let inherited: bool = kani::any();
    let env = lfm3_q5_dflash_env(inherited.then_some(std::ffi::OsStr::new("0")));
    assert_eq!(env.is_none(), inherited);
    kani::cover!(env.is_none());
    kani::cover!(env.is_some());
    let (capable, enabled, width) = kani::any();
    let sent = agent_dflash_width(capable, enabled, width, None);
    let fixed: i64 = kani::any();
    let blood = agent_dflash_width(capable, enabled, width, Some(fixed));
    assert_eq!(
        blood.is_some(),
        capable && enabled && fixed > 0 && fixed <= 6
    );
    if let Some(w) = blood {
        assert_eq!(w, fixed);
    }
    kani::cover!(blood == Some(3) && width == 15);
    kani::cover!(blood == Some(6));
    kani::cover!(capable && enabled && fixed == 7 && blood.is_none());
    assert_eq!(
        sent.is_some(),
        capable && enabled && width > 0 && width < 16
    );
    if let Some(sent) = sent {
        assert_eq!(sent, width);
    }
    kani::cover!(sent == Some(15));
    kani::cover!(sent == Some(1));
    kani::cover!(capable && !enabled && width == 3 && sent.is_none());
    kani::cover!(!capable && enabled && width == 3 && sent.is_none());
    let (loaded, busy, server) = (kani::any(), kani::any(), kani::any());
    let unload = Unload::control(loaded, busy, server);
    assert_eq!(unload == Unload::Hidden, !loaded);
    assert_eq!(unload == Unload::Ready, loaded && !busy && !server);
    kani::cover!(unload == Unload::Busy);
    kani::cover!(unload == Unload::Ready);
    let (content, blocked, model) = (kani::any(), kani::any(), kani::any());
    let action = ComposerAction::for_draft(busy, server, content, blocked, model);
    let can_submit = content && !blocked && !busy && !server;
    assert_eq!(action == ComposerAction::Stop, busy);
    assert_eq!(action == ComposerAction::Send, can_submit && model);
    assert_eq!(action == ComposerAction::ChooseModel, can_submit && !model);
    assert_eq!(action == ComposerAction::Disabled, !busy && !can_submit);
    kani::cover!(action == ComposerAction::Stop && !content);
    kani::cover!(action == ComposerAction::Disabled && blocked && content);
    kani::cover!(action == ComposerAction::ChooseModel);
    kani::cover!(action == ComposerAction::Send);
    let (reported, agent, supported) = (kani::any(), kani::any(), kani::any::<Option<bool>>());
    let nano = kani::any::<bool>();
    let family = match (nano, kani::any::<bool>()) {
        (true, true) => "nemochonk",
        (true, false) => "mistral_large5",
        _ => "qwen4_moe",
    };
    assert_eq!(is_nano(family), nano);
    assert_eq!(mcp_available(family), !nano);
    assert!(mcp_available(""));
    kani::cover!(mcp_available(family));
    kani::cover!(!mcp_available(family));
    assert!(!mtp_available("mistral_large5", supported));
    assert!(!mtp_available("nemochonk", supported));
    kani::cover!(family == "nemochonk" && !mcp_available(family));
    assert_eq!(
        mtp_available("qwen4_moe", supported),
        supported != Some(false)
    );
    assert_eq!(mtp_available("other", supported), supported == Some(true));
    kani::cover!(supported == Some(true) && !mtp_available("mistral_large5", supported));
    assert!(builtin_mtp("qwen4_exp", reported, agent, supported));
    assert_eq!(
        builtin_mtp("qwen4_moe", reported, agent, supported),
        reported || agent || supported.is_none()
    );
    assert_eq!(builtin_mtp("qwen3_5", reported, agent, supported), reported);
    kani::cover!(agent && supported == Some(true) && !reported);
    kani::cover!(!agent && supported == Some(false) && !reported);
}
