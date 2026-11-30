use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Baseline,
    R1_10x,
    R2_100x,
    R3_1000x,
    Closed,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub stage: Stage,
    pub input_sha256: Option<String>,
    pub reference: Option<Reference>,
}

#[derive(Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Lower,
    Higher,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub baseline: f64,
    pub observed: f64,
    pub unit: String,
    pub repro_cmd: String,
    pub input_sha256: String,
    pub quality_floor_passed: bool,
    #[serde(default)]
    pub direction: Direction,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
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

fn validate(obs: &Observation) -> Result<(), String> {
    if obs.unit.trim().is_empty()
        || obs.repro_cmd.trim().is_empty()
        || obs.input_sha256.len() != 64
        || !obs.input_sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("unit, repro_cmd and a 64-digit input_sha256 are required".into());
    }
    if !(obs.baseline.is_finite()
        && obs.baseline > 0.
        && obs.observed.is_finite()
        && obs.observed > 0.)
    {
        return Err("baseline and observed must be finite and positive".into());
    }
    if !obs.quality_floor_passed {
        return Err("quality floor failed".into());
    }
    Ok(())
}
pub fn advance(mut state: State, obs: Observation) -> Result<Transition, String> {
    if state.stage != Stage::Baseline
        && (state.input_sha256.is_none() || state.reference.is_none())
    {
        return Err("stages beyond Baseline require frozen input_sha256 and reference".into());
    }
    validate(&obs)?;
    let digest = obs.input_sha256.to_ascii_lowercase();
    let drift = state
        .input_sha256
        .as_ref()
        .is_some_and(|old| old != &digest);
    state.input_sha256 = Some(digest);
    let ratio = match obs.direction {
        Direction::Lower => obs.baseline / obs.observed,
        Direction::Higher => obs.observed / obs.baseline,
    };
    let reference = Reference {
        baseline_bits: obs.baseline.to_bits(),
        unit: obs.unit,
        direction: obs.direction,
    };
    if !drift && state.reference.as_ref().is_some_and(|r| r != &reference) {
        return Err("baseline, direction or unit changed for the same input".into());
    }
    state.reference = Some(reference);
    if drift {
        state.stage = Stage::Baseline;
        return Ok(Transition {
            decision: "HOLD",
            reason: "input_sha256 changed; baseline reset".into(),
            state,
        });
    }
    Ok(progress(state, ratio))
}
fn progress(mut state: State, ratio: f64) -> Transition {
    let (target, next) = match state.stage {
        Stage::Baseline => (1., Stage::R1_10x),
        Stage::R1_10x => (10., Stage::R2_100x),
        Stage::R2_100x => (100., Stage::R3_1000x),
        Stage::R3_1000x => (1000., Stage::Closed),
        Stage::Closed => {
            return Transition {
                decision: "CLOSE",
                reason: "already closed".into(),
                state,
            };
        }
    };
    let decision = if ratio < target {
        "HOLD"
    } else {
        state.stage = next;
        if state.stage == Stage::Closed {
            "CLOSE"
        } else {
            "ESCALATE"
        }
    };
    Transition {
        decision,
        reason: format!("measured {ratio}x against {target}x threshold"),
        state,
    }
}
