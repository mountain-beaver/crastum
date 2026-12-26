//! Gate probe (gate 03, `fault_hook_debug_only`): this program uses the failure-injection
//! hook. It builds in debug and test builds and must fail to build in release, where the
//! hook does not exist.

use atlas_core::model::UtcMillis;
use atlas_store::{FailPoint, Store};

fn main() {
    let mut store = Store::open_in_memory(UtcMillis(0)).expect("in-memory store");
    store.inject_failure(Some(FailPoint::BeforeCommit));
    println!("fault armed");
}
