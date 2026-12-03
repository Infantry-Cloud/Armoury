//! Acceptance test STORY-1.2 VAL-12 (AC-10): `GET /api/v1/instance` reports the air-gap mode from
//! the deployment configuration, and no operation changes it.
//!
//! It needs no database: the mode comes from `ARMOURY_AIR_GAPPED` alone. ATDD red phase: locked at
//! contract approval. Task T3 activates it by removing the `#[ignore]` line only.

mod blackbox;

use blackbox::{Settings, TestResult, s3_stub::S3Stub};

#[test]
#[ignore = "ATDD red phase: task T3 activates this test"]
fn val_12_instance_reports_the_air_gap_mode_read_only() -> TestResult {
    let store = S3Stub::start(true)?;

    for air_gapped in [true, false] {
        let mut settings = Settings::without_database(&store.endpoint())?;
        settings.air_gapped = air_gapped;
        let server = settings.serve()?;

        let response = server.get("/api/v1/instance")?;
        assert_eq!(response.status, 200, "instance body: {}", response.body);
        assert_eq!(
            response.json()?["air_gapped"],
            air_gapped,
            "ARMOURY_AIR_GAPPED={air_gapped}: {}",
            response.body
        );

        for method in ["PUT", "PATCH", "POST", "DELETE"] {
            let refused = server.request(method, "/api/v1/instance")?;
            assert_eq!(refused.status, 405, "{method} /api/v1/instance");
        }
        let unchanged = server.get("/api/v1/instance")?.json()?;
        assert_eq!(
            unchanged["air_gapped"], air_gapped,
            "the mode did not change"
        );
    }
    Ok(())
}
