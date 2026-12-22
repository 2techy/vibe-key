use super::transform::Candidate;
use crate::phonology::{self, SyllableAnalysis, Validation};

pub(crate) struct ResolvedCandidate {
    pub(crate) candidate: Candidate,
    pub(crate) analysis: Option<SyllableAnalysis>,
}

/// Evaluates method-neutral transformation candidates in priority order.
/// If none are `Valid`, returns the first `ValidPrefix`.
/// If none are `ValidPrefix`, returns the first `Invalid`.
/// Caller is responsible for ordering candidates by priority.
pub(crate) fn resolve_candidate(candidates: Vec<Candidate>) -> Option<ResolvedCandidate> {
    let mut first_prefix = None;
    let mut first_invalid = None;
    for candidate in candidates {
        let analysis = phonology::analyze(&candidate.buffer);
        let validation = analysis.map_or(Validation::Invalid, |analysis| analysis.validation());
        let resolved = ResolvedCandidate {
            candidate,
            analysis,
        };
        match validation {
            Validation::Valid => return Some(resolved),
            Validation::ValidPrefix if first_prefix.is_none() => {
                first_prefix = Some(resolved);
            }
            Validation::Invalid if first_invalid.is_none() => {
                first_invalid = Some(resolved);
            }
            _ => {}
        }
    }
    first_prefix.or(first_invalid)
}
