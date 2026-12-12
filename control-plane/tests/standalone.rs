//! The integration tests that need no database: one test program, run with the unit tests (`test-rust`).

mod blackbox;

mod bundle_create;
mod bundle_create_refusals;
mod bundle_signing;
mod bundle_verify;
mod feed_settings;
mod instance;
mod oidc;
mod oidc_callback;
mod sign_in;
mod store_check;
