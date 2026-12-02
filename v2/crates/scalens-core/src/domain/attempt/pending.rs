use super::{AttemptRecord, Event, Phase};

impl AttemptRecord {
    pub fn check_pending_intent(
        &self,
        event: &Event,
        existing: Option<&Self>,
    ) -> Result<(), String> {
        let Some(prior) = existing else {
            return Err("pending finish intent missing attempt journal".into());
        };
        let terminal = match &self.phase {
            Phase::Completed(t) | Phase::Quarantined(t) => t,
            Phase::Started | Phase::Ambiguous => {
                return Err("pending finish intent must be terminal".into());
            }
        };
        if !self.matches_event(event, terminal.outcome)
            || event.wall_secs != Some(terminal.wall_secs)
            || event.task_class != self.task_class
            || event.rework_count != Some(self.rework_count)
            || event.pending_questions != Some(self.pending_questions)
            || event.fplint_clean != self.fplint_clean
            || event.end_to_end_verified != self.end_to_end_verified
            || event.failure_class != self.failure_class
            || event.verified_bugs != self.verified_bugs
            || event.paranoia_cut != self.paranoia_cut
            || event.multiplier != self.multiplier
        {
            return Err("pending finish record mismatches intent event".into());
        }
        match prior.phase {
            Phase::Completed(_) | Phase::Quarantined(_) if prior != self => {
                Err("pending finish conflicts with terminal attempt journal".into())
            }
            Phase::Started | Phase::Ambiguous
                if prior.attempt_id != self.attempt_id
                    || prior.project != self.project
                    || prior.profile_sha256 != self.profile_sha256
                    || (prior.profile_sha256.is_some() && prior.task_class != self.task_class)
                    || prior.packet_sha256 != self.packet_sha256
                    || prior.input_sha256 != self.input_sha256
                    || prior.model != self.model
                    || prior.effort != self.effort
                    || prior.role != self.role
                    || prior.worktree != self.worktree
                    || prior.started_unix_ms != self.started_unix_ms =>
            {
                Err("pending finish record mismatches stored attempt".into())
            }
            Phase::Started | Phase::Ambiguous | Phase::Completed(_) | Phase::Quarantined(_) => {
                Ok(())
            }
        }
    }
}
