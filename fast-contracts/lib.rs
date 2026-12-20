//! Standalone CPU checks. Keep build artifacts outside `native/`: the engine
//! watches that entire tree for changes to its build revision.
#![cfg(any(test, kani))]

#[path = "../native/src/ar20_kernel_policy.rs"]
mod ar20_kernel_policy;
#[path = "../native/src/cold_ready.rs"]
mod cold_ready;
#[path = "../native/src/compact_hc.rs"]
mod compact_hc;
#[path = "../native/src/flash_draft_budget.rs"]
mod flash_draft_budget;
#[path = "../native/src/flash_expert_scratch.rs"]
mod flash_expert_scratch;
#[path = "../native/src/frame_arena.rs"]
mod frame_arena;
#[path = "../native/src/gpu_greedy_policy.rs"]
mod gpu_greedy_policy;
#[path = "../native/src/gpu_wait_policy.rs"]
mod gpu_wait_policy;
#[path = "../native/src/image_budget.rs"]
mod image_budget;
#[path = "../native/src/inkling2_vision_slot.rs"]
mod inkling2_vision_slot;
#[path = "../native/src/live_cache.rs"]
pub mod live_cache;
#[path = "../native/src/memory_policy.rs"]
pub mod memory_policy;
#[path = "../native/src/metal_capabilities.rs"]
mod metal_capabilities;
#[path = "../native/src/contracts/mia_expert.rs"]
mod mia_expert;
#[path = "../native/src/contracts/mia_gdn.rs"]
mod mia_gdn;
#[path = "../native/src/contracts/mia_hc.rs"]
mod mia_hc;
#[path = "../native/src/pipeline_caps.rs"]
mod pipeline_caps;
#[path = "../native/src/qwen4_mask.rs"]
mod qwen4_mask;
#[path = "../native/src/router_network.rs"]
mod router_network;
#[path = "../native/src/speculation_plan.rs"]
pub mod speculation_plan;
#[path = "../native/src/transaction.rs"]
mod transaction;
