//! The integration tests that need no database: one test program, run with the unit tests (`test-rust`).

mod blackbox;

mod bundle_create;
mod bundle_create_plans;
mod bundle_create_preconditions;
mod bundle_create_refusals;
mod bundle_operator;
mod bundle_signature_form;
mod bundle_signing;
mod bundle_verify;
mod bundle_verify_names;
mod bundle_verify_tar;
mod feed_settings;
mod instance;
mod oidc;
mod oidc_callback;
mod sign_in;
mod signature_settings;
mod store_check;
