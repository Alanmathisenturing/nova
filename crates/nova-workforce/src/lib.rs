use nova_types::Digest;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JobSpec {
    pub title: String,
    pub objective: String,
    pub capabilities: Vec<String>,
    pub tools: Vec<String>,
    pub policies: Vec<String>,
    pub evaluation: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentSpec {
    pub role_digest: Digest,
    pub capabilities: Vec<String>,
    pub tools: Vec<String>,
    pub policies: Vec<String>,
    pub evaluation: Vec<String>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CompileError {
    MissingTitle,
    MissingObjective,
    MissingCapability,
    MissingEvaluation,
    EmptyEntry(&'static str),
}

/// Compile a human-authored role specification into a deterministic agent
/// specification. List order is intentionally preserved and therefore remains
/// part of the role commitment.
pub fn compile(job: &JobSpec) -> Result<AgentSpec, CompileError> {
    if job.title.trim().is_empty() {
        return Err(CompileError::MissingTitle);
    }
    if job.objective.trim().is_empty() {
        return Err(CompileError::MissingObjective);
    }
    if job.capabilities.is_empty() {
        return Err(CompileError::MissingCapability);
    }
    if job.evaluation.is_empty() {
        return Err(CompileError::MissingEvaluation);
    }

    validate_entries("capabilities", &job.capabilities)?;
    validate_entries("tools", &job.tools)?;
    validate_entries("policies", &job.policies)?;
    validate_entries("evaluation", &job.evaluation)?;

    let role_digest = digest_job(job);

    Ok(AgentSpec {
        role_digest,
        capabilities: job.capabilities.clone(),
        tools: job.tools.clone(),
        policies: job.policies.clone(),
        evaluation: job.evaluation.clone(),
    })
}

fn validate_entries(field: &'static str, entries: &[String]) -> Result<(), CompileError> {
    if entries.iter().any(|entry| entry.trim().is_empty()) {
        return Err(CompileError::EmptyEntry(field));
    }
    Ok(())
}

/// Versioned, unambiguous encoding:
/// - every scalar is length-prefixed;
/// - every list has an explicit item count;
/// - each list item is length-prefixed;
/// - field order is fixed by this function.
fn digest_job(job: &JobSpec) -> Digest {
    let mut bytes = Vec::new();
    encode_string(&mut bytes, &job.title);
    encode_string(&mut bytes, &job.objective);
    encode_list(&mut bytes, &job.capabilities);
    encode_list(&mut bytes, &job.tools);
    encode_list(&mut bytes, &job.policies);
    encode_list(&mut bytes, &job.evaluation);
    Digest::of(b"nova.workforce.role.v2", &bytes)
}

fn encode_string(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn encode_list(out: &mut Vec<u8>, values: &[String]) {
    out.extend_from_slice(&(values.len() as u64).to_le_bytes());
    for value in values {
        encode_string(out, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job() -> JobSpec {
        JobSpec {
            title: "Security Researcher".into(),
            objective: "find reproducible defects".into(),
            capabilities: vec!["analyze".into()],
            tools: vec!["repo".into()],
            policies: vec!["sandbox".into()],
            evaluation: vec!["reproduce".into()],
        }
    }

    #[test]
    fn compilation_is_deterministic() {
        assert_eq!(compile(&job()).unwrap(), compile(&job()).unwrap());
    }

    #[test]
    fn missing_evaluation_is_rejected() {
        let mut spec = job();
        spec.evaluation.clear();
        assert_eq!(compile(&spec), Err(CompileError::MissingEvaluation));
    }

    #[test]
    fn capability_is_explicit() {
        let agent = compile(&job()).unwrap();
        assert_eq!(agent.capabilities, vec!["analyze"]);
    }

    #[test]
    fn whitespace_only_title_is_rejected() {
        let mut spec = job();
        spec.title = "  \t ".into();
        assert_eq!(compile(&spec), Err(CompileError::MissingTitle));
    }

    #[test]
    fn empty_list_entries_are_rejected() {
        let mut spec = job();
        spec.tools.push("   ".into());
        assert_eq!(
            compile(&spec),
            Err(CompileError::EmptyEntry("tools"))
        );
    }

    #[test]
    fn list_boundaries_are_cryptographically_committed() {
        let mut left = job();
        left.capabilities = vec!["ab".into(), "c".into()];

        let mut right = job();
        right.capabilities = vec!["a".into(), "bc".into()];

        assert_ne!(
            compile(&left).unwrap().role_digest,
            compile(&right).unwrap().role_digest
        );
    }

    #[test]
    fn list_order_is_part_of_the_role_commitment() {
        let mut forward = job();
        forward.capabilities = vec!["read".into(), "write".into()];

        let mut reversed = job();
        reversed.capabilities = vec!["write".into(), "read".into()];

        assert_ne!(
            compile(&forward).unwrap().role_digest,
            compile(&reversed).unwrap().role_digest
        );
    }
}
