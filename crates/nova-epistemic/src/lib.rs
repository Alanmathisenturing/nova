use nova_types::Digest;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evidence {
    pub source: String,
    pub observation: Vec<u8>,
    pub digest: Digest,
}

impl Evidence {
    pub fn new(source: impl Into<String>, observation: Vec<u8>) -> Self {
        let source = source.into();
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(source.len() as u64).to_le_bytes());
        bytes.extend_from_slice(source.as_bytes());
        bytes.extend_from_slice(&(observation.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&observation);
        let digest = Digest::of(b"nova.epistemic.evidence.v2", &bytes);
        Self { source, observation, digest }
    }

    pub fn validate(&self) -> Result<(), EpistemicError> {
        if self.source.is_empty() || self.observation.is_empty() {
            return Err(EpistemicError::MissingEvidence);
        }
        if self.digest != Self::new(self.source.clone(), self.observation.clone()).digest {
            return Err(EpistemicError::EvidenceIntegrityViolation);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BeliefStatus {
    Unknown,
    Hypothetical,
    Plausible,
    Supported,
    StronglySupported,
    Contradicted,
    Rejected,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Belief {
    pub statement: String,
    pub status: BeliefStatus,
    pub confidence: u8,
    pub evidence: Vec<Digest>,
}

impl Belief {
    pub fn validate(&self) -> Result<(), EpistemicError> {
        if self.statement.is_empty() || self.confidence > 100 {
            return Err(EpistemicError::InvalidBelief);
        }
        if self.status != BeliefStatus::Unknown && self.evidence.is_empty() {
            return Err(EpistemicError::MissingEvidence);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prediction {
    pub belief: Digest,
    pub expected_outcome: Digest,
    pub horizon: u64,
}

impl Prediction {
    pub fn digest(&self) -> Digest {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.belief.0);
        bytes.extend_from_slice(&self.expected_outcome.0);
        bytes.extend_from_slice(&self.horizon.to_le_bytes());
        Digest::of(b"nova.epistemic.prediction.v1", &bytes)
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EpistemicError {
    MissingEvidence,
    EvidenceIntegrityViolation,
    InvalidBelief,
    InvalidObservation,
    InvalidTransition,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_digest_binds_source_and_content() {
        let a = Evidence::new("source-a", b"observation".to_vec());
        let b = Evidence::new("source-b", b"observation".to_vec());
        assert_ne!(a.digest, b.digest);
        assert!(a.validate().is_ok());
    }

    #[test]
    fn tampered_epistemic_evidence_is_rejected() {
        let mut e = Evidence::new("source", b"observation".to_vec());
        e.observation[0] ^= 1;
        assert_eq!(e.validate(), Err(EpistemicError::EvidenceIntegrityViolation));
    }

    #[test]
    fn supported_belief_requires_evidence() {
        let belief = Belief { statement: "x".into(), status: BeliefStatus::Supported, confidence: 80, evidence: vec![] };
        assert_eq!(belief.validate(), Err(EpistemicError::MissingEvidence));
    }

    #[test]
    fn unknown_belief_can_have_no_evidence() {
        let belief = Belief { statement: "x".into(), status: BeliefStatus::Unknown, confidence: 0, evidence: vec![] };
        assert!(belief.validate().is_ok());
    }

    #[test]
    fn confidence_above_100_is_rejected() {
        let belief = Belief { statement: "x".into(), status: BeliefStatus::Unknown, confidence: 101, evidence: vec![] };
        assert_eq!(belief.validate(), Err(EpistemicError::InvalidBelief));
    }
}


// Immutable observation primitive. It stores what a source reported, not what
// the system believes the report means.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation {
    pub id: u64,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub observed_at: u64,
    pub source: String,
}

impl Observation {
    pub fn validate(&self) -> Result<(), EpistemicError> {
        if self.subject.trim().is_empty()
            || self.predicate.trim().is_empty()
            || self.object.trim().is_empty()
            || self.source.trim().is_empty()
        {
            return Err(EpistemicError::InvalidObservation);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevisionStage {
    Observation,
    Belief,
    Prediction,
    Outcome,
    Revision,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevisionEvent {
    Interpret,
    Predict,
    RecordOutcome,
    Revise,
    BeginNextCycle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevisionEngine {
    stage: RevisionStage,
}

impl RevisionEngine {
    pub const fn new() -> Self {
        Self { stage: RevisionStage::Observation }
    }

    pub const fn stage(&self) -> RevisionStage {
        self.stage
    }

    pub fn transition(&mut self, event: RevisionEvent) -> Result<RevisionStage, EpistemicError> {
        let next = match (self.stage, event) {
            (RevisionStage::Observation, RevisionEvent::Interpret) => RevisionStage::Belief,
            (RevisionStage::Belief, RevisionEvent::Predict) => RevisionStage::Prediction,
            (RevisionStage::Prediction, RevisionEvent::RecordOutcome) => RevisionStage::Outcome,
            (RevisionStage::Outcome, RevisionEvent::Revise) => RevisionStage::Revision,
            (RevisionStage::Revision, RevisionEvent::BeginNextCycle) => RevisionStage::Belief,
            _ => return Err(EpistemicError::InvalidTransition),
        };
        self.stage = next;
        Ok(next)
    }
}

impl Default for RevisionEngine {
    fn default() -> Self {
        Self::new()
    }
}


#[cfg(test)]
mod observation_revision_tests {
    use super::*;

    #[test]
    fn observation_rejects_missing_source_or_terms() {
        let observation = Observation {
            id: 1,
            subject: "BTC-PERP".into(),
            predicate: "funding_rate".into(),
            object: "0.00018".into(),
            observed_at: 1_797_105_600,
            source: "Hyperliquid".into(),
        };
        assert!(observation.validate().is_ok());

        let mut invalid = observation;
        invalid.source.clear();
        assert_eq!(invalid.validate(), Err(EpistemicError::InvalidObservation));
    }

    #[test]
    fn revision_cycle_accepts_only_declared_transitions() {
        let mut engine = RevisionEngine::new();
        assert_eq!(engine.stage(), RevisionStage::Observation);
        assert_eq!(engine.transition(RevisionEvent::Interpret), Ok(RevisionStage::Belief));
        assert_eq!(engine.transition(RevisionEvent::Predict), Ok(RevisionStage::Prediction));
        assert_eq!(engine.transition(RevisionEvent::RecordOutcome), Ok(RevisionStage::Outcome));
        assert_eq!(engine.transition(RevisionEvent::Revise), Ok(RevisionStage::Revision));
        assert_eq!(engine.transition(RevisionEvent::BeginNextCycle), Ok(RevisionStage::Belief));
    }

    #[test]
    fn invalid_transition_does_not_mutate_stage() {
        let mut engine = RevisionEngine::new();
        assert_eq!(
            engine.transition(RevisionEvent::Predict),
            Err(EpistemicError::InvalidTransition)
        );
        assert_eq!(engine.stage(), RevisionStage::Observation);
    }
}
