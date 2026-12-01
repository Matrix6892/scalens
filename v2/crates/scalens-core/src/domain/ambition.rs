use super::{
    receipt::VerifiedGateReceipt,
    types::{InputDigest, NonEmpty, NonNegativeFinite, PacketDigest, PositiveFinite, ReceiptDigest},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Baseline,
    R1_10x,
    R2_100x,
    R3_1000x,
    Closed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawAmbitionState", into = "RawAmbitionState")]
pub enum State {
    #[default]
    Baseline,
    Frozen(FrozenState),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenState {
    stage: Stage,
    input_sha256: InputDigest,
    reference: Reference,
    packet_sha256: Option<PacketDigest>,
    seen_receipts: Vec<ReceiptDigest>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawAmbitionState {
    stage: Stage,
    input_sha256: Option<InputDigest>,
    reference: Option<Reference>,
    #[serde(default)]
    packet_sha256: Option<PacketDigest>,
    #[serde(default)]
    seen_receipts: Vec<ReceiptDigest>,
}

impl TryFrom<RawAmbitionState> for State {
    type Error = String;
    fn try_from(raw: RawAmbitionState) -> Result<Self, String> {
        if raw.packet_sha256.is_some() && raw.seen_receipts.is_empty() {
            return Err("packet_sha256 requires receipt history".into());
        }
        let mut seen = BTreeSet::new();
        if raw.seen_receipts.iter().any(|digest| !seen.insert(digest.as_str())) {
            return Err("duplicate digest in receipt history".into());
        }
        match (raw.input_sha256, raw.reference) {
            (Some(input_sha256), Some(reference)) => {
                PositiveFinite::try_from(f64::from_bits(reference.baseline_bits))?;
                if reference.unit.trim().is_empty() {
                    return Err("frozen reference requires a unit".into());
                }
                Ok(Self::Frozen(FrozenState {
                    stage: raw.stage,
                    input_sha256,
                    reference,
                    packet_sha256: raw.packet_sha256,
                    seen_receipts: raw.seen_receipts,
                }))
            }
            (None, None)
                if raw.stage == Stage::Baseline && raw.packet_sha256.is_none() && raw.seen_receipts.is_empty() =>
            {
                Ok(Self::Baseline)
            }
            _ => Err("ambition state requires both frozen input_sha256 and reference".into()),
        }
    }
}

impl From<State> for RawAmbitionState {
    fn from(state: State) -> Self {
        match state {
            State::Baseline => Self {
                stage: Stage::Baseline,
                input_sha256: None,
                reference: None,
                packet_sha256: None,
                seen_receipts: Vec::new(),
            },
            State::Frozen(s) => Self {
                stage: s.stage,
                input_sha256: Some(s.input_sha256),
                reference: Some(s.reference),
                packet_sha256: s.packet_sha256,
                seen_receipts: s.seen_receipts,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Lower,
    Higher,
}

impl Direction {
    pub(super) fn at_least_as_good(self, observed: f64, baseline: f64) -> bool {
        match self {
            Self::Lower => observed <= baseline,
            Self::Higher => observed >= baseline,
        }
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub baseline: PositiveFinite,
    pub observed: NonNegativeFinite,
    pub unit: String,
    pub repro_cmd: NonEmpty,
    pub input_sha256: InputDigest,
    pub quality_floor_passed: bool,
    #[serde(default)]
    pub direction: Direction,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    baseline_bits: u64,
    unit: String,
    direction: Direction,
}

#[derive(Serialize)]
pub struct Transition {
    pub decision: &'static str,
    pub reason: String,
    pub state: State,
}

pub fn advance(state: State, obs: Observation) -> Result<Transition, String> {
    if obs.unit.trim().is_empty() {
        return Err("unit is required".into());
    }
    if !obs.quality_floor_passed {
        return Err("quality floor failed".into());
    }
    let (baseline, observed) = (f64::from(obs.baseline), f64::from(obs.observed));
    let ratio = match obs.direction {
        Direction::Lower if observed == 0. => f64::INFINITY,
        Direction::Lower => baseline / observed,
        Direction::Higher => observed / baseline,
    };
    let mut new = FrozenState {
        stage: Stage::Baseline,
        input_sha256: obs.input_sha256,
        reference: Reference { baseline_bits: baseline.to_bits(), unit: obs.unit, direction: obs.direction },
        packet_sha256: None,
        seen_receipts: Vec::new(),
    };
    if let State::Frozen(old) = state {
        new.seen_receipts = old.seen_receipts;
        if old.input_sha256 != new.input_sha256 {
            return Ok(Transition {
                decision: "HOLD",
                reason: "input_sha256 changed; baseline reset".into(),
                state: State::Frozen(new),
            });
        }
        if old.reference != new.reference {
            return Err("baseline, direction or unit changed for the same input".into());
        }
        new.stage = old.stage;
        new.packet_sha256 = old.packet_sha256;
    }
    Ok(progress(new, ratio))
}

/// ```compile_fail
/// use scalens_core::domain::{ambition, receipt::GateReceipt};
/// fn wrong(receipt: GateReceipt) {
///     let _ = ambition::advance_receipt(ambition::State::default(), receipt);
/// }
/// ```
pub fn advance_receipt(state: State, receipt: VerifiedGateReceipt) -> Result<Transition, String> {
    let (r, digest) = receipt.into_parts();
    if let State::Frozen(old) = &state {
        if old.seen_receipts.contains(&digest) {
            return Ok(Transition { decision: "HOLD_DUPLICATE", reason: "receipt_already_applied".into(), state });
        }
        if old.input_sha256 != r.input_sha256 {
            return Err("receipt input_sha256 differs from frozen input".into());
        }
    }
    let mut transition = advance(
        state,
        Observation {
            baseline: r.baseline,
            observed: r.observed.try_into()?,
            unit: r.unit,
            repro_cmd: r.tool.try_into()?,
            input_sha256: r.input_sha256,
            quality_floor_passed: true,
            direction: r.direction,
        },
    )?;
    if let State::Frozen(new) = &mut transition.state {
        new.packet_sha256 = Some(r.packet_sha256);
        new.seen_receipts.push(digest);
    }
    Ok(transition)
}

fn progress(mut state: FrozenState, ratio: f64) -> Transition {
    let (target, next) = match state.stage {
        Stage::Baseline => (1., Stage::R1_10x),
        Stage::R1_10x => (10., Stage::R2_100x),
        Stage::R2_100x => (100., Stage::R3_1000x),
        Stage::R3_1000x => (1000., Stage::Closed),
        Stage::Closed => {
            return Transition { decision: "CLOSE", reason: "already closed".into(), state: State::Frozen(state) };
        }
    };
    let decision = if ratio < target {
        "HOLD"
    } else {
        state.stage = next;
        if next == Stage::Closed { "CLOSE" } else { "ESCALATE" }
    };
    Transition {
        decision,
        reason: format!("measured {ratio}x against {target}x threshold"),
        state: State::Frozen(state),
    }
}
