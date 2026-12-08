//! The integration tests that need no database: one test program, run with the unit tests (`test-rust`).

mod blackbox;

mod instance;
mod oidc;
mod oidc_callback;
mod sign_in;
mod store_check;
