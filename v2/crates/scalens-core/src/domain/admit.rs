use serde::Serialize;

#[derive(Clone, Copy)]
pub enum DataClass { Public, Private }

impl DataClass {
    pub fn parse(raw: Option<&str>) -> Result<Self, &'static str> {
        match raw {
            Some("public") => Ok(Self::Public),
            None | Some("private") => Ok(Self::Private),
            Some(_) => Err("expected --data-class public or private"),
        }
    }
}

pub enum PinSelection {
    None,
    All(String),
    Named(String, String),
}

impl PinSelection {
    pub fn parse(pins: Option<&str>, tools: Option<&str>) -> Result<Self, &'static str> {
        match (pins, tools) {
            (Some(file), Some(names)) => Ok(Self::Named(file.into(), names.into())),
            (Some(file), None) => Ok(Self::All(file.into())),
            (None, None) => Ok(Self::None),
            (None, Some(_)) => Err("--tools requires --pins"),
        }
    }
}

#[derive(Serialize)]
pub struct AdmissionReport {
    admitted: bool,
    block_reason: Option<&'static str>,
    checks: Vec<CheckReport>,
}

#[derive(Serialize)]
struct CheckReport {
    check: &'static str,
    ok: bool,
    failure_class: Option<&'static str>,
}

pub struct Request {
    pub model: String,
    pub effort: Option<String>,
    pub role: Option<String>,
    pub data_class: DataClass,
    pub active_slots: u32,
    pub slot_cap: Option<u32>,
    pub free_qa_headroom: u32,
    pub depth: u32,
}

struct Check {
    name: &'static str,
    failure_class: Option<&'static str>,
    block_reason: &'static str,
    ok: bool,
}

#[derive(Default)]
pub struct Admission {
    checks: Vec<Check>,
}

impl Admission {
    fn check(
        &mut self,
        name: &'static str,
        fc: Option<&'static str>,
        reason: &'static str,
        ok: bool,
    ) {
        self.checks.push(Check {
            name,
            failure_class: fc,
            block_reason: reason,
            ok,
        });
    }

    pub fn pins(&mut self, ok: bool) {
        self.check("pins", Some("FC-14"), "BLOCKED_ENVIRONMENT", ok);
    }

    pub fn scratch(&mut self, ok: bool) {
        self.check("scratch", Some("FC-25"), "BLOCKED_ENVIRONMENT", ok);
    }

    pub fn allowed(&self) -> bool {
        self.checks.iter().all(|check| check.ok)
    }

    pub fn report(&self) -> AdmissionReport {
        let blocked = self.checks.iter().find(|c| !c.ok);
        let checks: Vec<_> = self
            .checks
            .iter()
            .map(|c| {
                CheckReport { check: c.name, ok: c.ok, failure_class: if c.ok { None } else { c.failure_class } }
            })
            .collect();
        AdmissionReport { admitted: blocked.is_none(), block_reason: blocked.map(|c| c.block_reason), checks }
    }
}

pub fn preflight(request: &Request) -> Admission {
    let model = request.model.to_ascii_lowercase();
    let dead = [
        "step-5-preview",
        "minimax-m3.1-flash",
        "glm-5.3-flash-free",
        "inkling-2-small-free",
    ]
    .iter()
    .any(|id| model.ends_with(id));
    let free = model.contains("-free") || model.contains("big-pickle");
    let training = free || model.contains("contributor") || model.contains("muse-spark");
    let free_author = free
        && request
            .role
            .as_deref()
            .is_some_and(|r| r.eq_ignore_ascii_case("author"));
    let cap = request
        .slot_cap
        .unwrap_or(if model.contains("opencode-go") { 8 } else { 6 });
    let terra_effort = !model.contains("terra")
        || request
            .effort
            .as_deref()
            .is_some_and(|e| e.eq_ignore_ascii_case("max"));
    let mut report = Admission::default();
    report.check("availability", Some("FC-17"), "BLOCKED_UNAVAILABLE", !dead);
    report.check(
        "privacy",
        Some("FC-28"),
        "BLOCKED_PRIVACY",
        !training || matches!(request.data_class, DataClass::Public),
    );
    report.check(
        "qa_headroom",
        Some("FC-30"),
        "BLOCKED_QUOTA",
        !free_author || request.free_qa_headroom >= 2,
    );
    report.check(
        "slots",
        Some("FC-21"),
        "RATE_LIMITED",
        request.active_slots < cap,
    );
    report.check("depth", None, "BOUNDARY_VIOLATION", request.depth <= 1);
    report.check("effort", Some("FC-31"), "BOUNDARY_VIOLATION", terra_effort);
    report
}
