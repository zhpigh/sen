use sen_core::{
    ingress::{DecodeError, Incoming, decode},
    project,
};
use sen_ir::{ProjectionLoss, Trust};
use serde_json::{Value, json};

fn inputs() -> Vec<Value> {
    serde_json::from_str(include_str!("fixtures/ori-v1.2.json")).unwrap()
}
fn read(value: &Value) -> Result<Incoming, DecodeError> {
    decode(&serde_json::to_vec(value).unwrap())
}

#[test]
fn reference_observations_round_trip() {
    let cases = inputs();
    assert_eq!(cases.len(), 3);
    for (case, kind) in cases.iter().zip(["offset", "segment", "metric"]) {
        let Incoming::Observation(sample) = read(case).unwrap() else {
            panic!("not an observation")
        };
        assert_eq!(sample.time.source_coord.kind(), kind);
        assert!(!sample.may_instruct());
        assert_eq!(serde_json::to_value(&sample).unwrap(), *case);
        assert_eq!(
            decode(&serde_json::to_vec(&sample).unwrap()),
            Ok(Incoming::Observation(sample))
        );
    }
}

#[test]
fn projection_declares_loss_without_mutating_input() {
    let Incoming::Observation(sample) = read(&inputs()[2]).unwrap() else {
        panic!()
    };
    let projected = project(&sample, 1).unwrap();
    assert_eq!(sample.axes.spatial_dims(), 2);
    assert_eq!(projected[0].axes.spatial_dims(), 1);
    assert_eq!(
        projected[0].evidence.projected_from,
        Some(ProjectionLoss::Dimension)
    );
    assert!(projected[0].evidence.projected);
    assert_eq!(projected[0].evidence.dropped_dims, ["y"]);
}

#[test]
fn unfamiliar_modality_has_no_action_authority() {
    let mut s = inputs().remove(0);
    s["trust"] = json!("TrustedUser");
    s["modality"] = json!("FutureModality");
    assert_eq!(
        read(&s),
        Ok(Incoming::Unknown {
            modality: "FutureModality".into(),
            trust: Trust::UntrustedExternal
        })
    );
}

#[test]
fn protected_samples_never_become_observations() {
    let mut s = inputs().remove(0);
    s["evidence"]["redacted"] = json!(true);
    s["trust"] = json!("TrustedUser");
    for modality in ["Text", "FutureModality"] {
        s["modality"] = json!(modality);
        s["payload"] = json!({"Text": "synthetic-canary"});
        assert_eq!(read(&s), Err(DecodeError::ProtectedContent));
        s["payload"] = json!("Empty");
        s["evidence"]["excerpt"] = json!("synthetic-canary");
        assert_eq!(read(&s), Err(DecodeError::ProtectedContent));
        s["evidence"]["excerpt"] = json!("");
        assert_eq!(read(&s), Ok(Incoming::Protected));
    }
}

#[test]
fn negative_offset_cannot_wrap_to_u64() {
    let mut s = inputs().remove(0);
    s["time"]["source_coord"]["Offset"]["offset"] = json!(-1);
    assert_eq!(read(&s), Err(DecodeError::InvalidSample));
}
