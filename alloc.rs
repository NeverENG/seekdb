// Copyright (c) 2026 OceanBase.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use sql_function::{with_standalone_context, CallDescription, FunctionManager};
use sql_types::{
    postgres::{builtins::procedure::PG_TRGM_SIMILARITY, routines::NullBehavior},
    Oid,
};
use std::{
    alloc::{GlobalAlloc, Layout},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};
use tikv_jemallocator::Jemalloc;
use values::ScalarValue;
static N: AtomicUsize = AtomicUsize::new(0);
static B: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct Count;
#[global_allocator]
static A: Count = Count;
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let ptr = Jemalloc.alloc(l);
        if !ptr.is_null() {
            N.fetch_add(1, Relaxed);
            B.fetch_add(l.size(), Relaxed);
            PEAK.fetch_max(LIVE.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        Jemalloc.dealloc(p, l)
    }
}
fn main() {
    let f = FunctionManager::prepare(CallDescription {
        function_oid: PG_TRGM_SIMILARITY,
        operator_oid: None,
        variadic_array: false,
        argument_types: Box::new([Oid::TEXT.sql_type(), Oid::TEXT.sql_type()]),
        return_type: Oid::FLOAT4.sql_type(),
        input_collation: None,
        null_behavior: NullBehavior::Strict,
    })
    .unwrap();
    let shops: Vec<_> = (1..=100000).map(|i| format!("Ocean Cafe {i}")).collect();
    let mut state = 42u32;
    let random: String = (0..200000)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            b"abcdefghijklmnopqrstuvwxyz0123456789"[(state >> 8) as usize % 36] as char
        })
        .collect();
    with_standalone_context(|ctx| {
        for (label, items, b) in [
            ("empty_rhs", vec!["ocean".repeat(1000000)], ""),
            ("sep_rhs", vec!["ocean".repeat(1000000)], "---"),
            ("both", vec![random.clone()], random.as_str()),
            ("shops", shops, "Ocen Cafe 512"),
            ("short", vec!["cat".into()], "cats"),
            ("repeat", vec!["ocean".repeat(1000000)], "ocean"),
            ("diverse", vec![random.clone()], "ocean"),
            ("punct", vec!["-".repeat(1000000)], "abc"),
            ("empty", vec!["".into()], "abc"),
        ] {
            let rhs = ScalarValue::binary(b.as_bytes().into());
            let mut sum = 0.;
            let mut n = 0;
            let mut bytes = 0;
            let mut peak = 0;
            for a in &items {
                let args = [ScalarValue::binary(a.as_bytes().into()), rhs.clone()];
                let live = LIVE.load(Relaxed);
                PEAK.store(live, Relaxed);
                N.store(0, Relaxed);
                B.store(0, Relaxed);
                sum += f.invoke(&args, &ctx).unwrap().as_float().unwrap().unwrap();
                n += N.load(Relaxed);
                bytes += B.load(Relaxed);
                peak = peak.max(PEAK.load(Relaxed) - live);
                assert_eq!(LIVE.load(Relaxed), live);
            }
            println!(
                "{label} calls={} allocs={n} bytes={bytes} max_live={peak} sum={sum}",
                items.len()
            );
        }
    });
}
