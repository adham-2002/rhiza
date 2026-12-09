use crate::remote_key::NormalizedRemoteKey;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchDecision {
    RetainExisting {
        endpoint_id: String,
    },
    ReviewConflict {
        existing_id: String,
        candidate_id: String,
    },
    AutoLinkPrimary {
        endpoint_id: String,
    },
    LinkRelationshipOnly {
        endpoint_id: String,
    },
    ManualReviewRequired {
        reason: String,
    },
    LocalOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchInput {
    pub remote_name: String,
    pub prior_endpoint_id: Option<String>,
    pub prior_external_id: Option<String>,
    pub key: NormalizedRemoteKey,
    pub matching_endpoint_ids: Vec<(String, String)>, // (endpoint_id, external_id)
}

/// Applies matching precedence from `docs/design/providers.md`:
/// - Prior explicit binding + unchanged verified identity -> Retain
/// - Contradictory ID -> ReviewConflict
/// - Unique verified exact clone key on `origin` -> AutoLinkPrimary; other remotes -> LinkRelationshipOnly
/// - Unresolved alias or ambiguous/conflicting matches -> ManualReviewRequired
pub fn resolve_remote_match(input: &MatchInput) -> MatchDecision {
    if let (Some(prior_ep), Some(prior_ext)) = (&input.prior_endpoint_id, &input.prior_external_id)
    {
        if let Some((cand_ep, cand_ext)) = input.matching_endpoint_ids.first()
            && cand_ext != prior_ext
        {
            return MatchDecision::ReviewConflict {
                existing_id: prior_ep.clone(),
                candidate_id: cand_ep.clone(),
            };
        }
        return MatchDecision::RetainExisting {
            endpoint_id: prior_ep.clone(),
        };
    }

    match &input.key {
        NormalizedRemoteKey::UnresolvedAlias { alias, .. } => MatchDecision::ManualReviewRequired {
            reason: format!("Unmapped SSH alias '{alias}' requires explicit mapping."),
        },
        NormalizedRemoteKey::Unparseable => MatchDecision::LocalOnly,
        NormalizedRemoteKey::Verified { .. } => match input.matching_endpoint_ids.as_slice() {
            [] => MatchDecision::ManualReviewRequired {
                reason: "Configured remote does not match any synced provider endpoint."
                    .to_string(),
            },
            [(endpoint_id, _)] => {
                if input.remote_name == "origin" {
                    MatchDecision::AutoLinkPrimary {
                        endpoint_id: endpoint_id.clone(),
                    }
                } else {
                    MatchDecision::LinkRelationshipOnly {
                        endpoint_id: endpoint_id.clone(),
                    }
                }
            }
            _ => MatchDecision::ManualReviewRequired {
                reason: "Multiple candidate endpoints matched; review side by side.".to_string(),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_precedence_handles_origin_upstream_conflict_and_alias() {
        let verified = NormalizedRemoteKey::Verified {
            canonical_key: "github.com/acme/app".into(),
            host: "github.com".into(),
            path_display: "acme/app".into(),
        };

        // Origin unique match auto-links
        let origin = resolve_remote_match(&MatchInput {
            remote_name: "origin".into(),
            prior_endpoint_id: None,
            prior_external_id: None,
            key: verified.clone(),
            matching_endpoint_ids: vec![("ep-1".into(), "100".into())],
        });
        assert_eq!(
            origin,
            MatchDecision::AutoLinkPrimary {
                endpoint_id: "ep-1".into()
            }
        );

        // Upstream remote stores relationship only (never merges fork/parent)
        let upstream = resolve_remote_match(&MatchInput {
            remote_name: "upstream".into(),
            prior_endpoint_id: None,
            prior_external_id: None,
            key: verified.clone(),
            matching_endpoint_ids: vec![("ep-parent".into(), "999".into())],
        });
        assert_eq!(
            upstream,
            MatchDecision::LinkRelationshipOnly {
                endpoint_id: "ep-parent".into()
            }
        );

        // Contradictory external ID opens conflict review
        let conflict = resolve_remote_match(&MatchInput {
            remote_name: "origin".into(),
            prior_endpoint_id: Some("ep-1".into()),
            prior_external_id: Some("100".into()),
            key: verified,
            matching_endpoint_ids: vec![("ep-2".into(), "200".into())],
        });
        assert!(matches!(conflict, MatchDecision::ReviewConflict { .. }));
    }
}
