//! Serial latency probe. Instance reuse is an optimistic bound, not a safe pool.
use colophon_core::modules::plugin::{
    hook::{HookContext, HookData, HookHandler, PostBeforeSaveData},
    sandbox::{WasmHookHandler, WasmRuntime},
};
use extism::{Plugin, PluginBuilder};
use serde_json::json;
use std::{
    path::Path,
    time::{Duration, Instant},
};

const ID: &str = "hello-world-a3f9b2c1";
const HOOK: &str = "post.before_save";

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let percentile = |p: usize| samples[(samples.len() * p).div_ceil(100) - 1].as_nanos();
    println!(
        "{label:22} n={} p50={} ns p95={} ns",
        samples.len(),
        percentile(50),
        percentile(95)
    );
}

fn measure(label: &str, count: usize, expected: &str, mut run: impl FnMut() -> String) {
    let mut samples = Vec::with_capacity(count);
    for i in 0..count + 5 {
        let start = Instant::now();
        let output = run();
        let elapsed = start.elapsed();
        assert_eq!(output, expected);
        if i >= 5 {
            samples.push(elapsed);
        }
    }
    report(label, samples);
}

fn call(plugin: &mut Plugin, input: &str) -> String {
    plugin.call("handle_hook", input).expect("hook failed")
}

fn main() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join(ID)
        .join("plugin.wasm");
    let mut runtime = WasmRuntime::new();
    runtime.load_module(ID, &path).expect("load fixture");
    let manifest = runtime.manifests[ID].clone();
    let data = PostBeforeSaveData {
        title: "Benchmark".into(),
        content_html: "x".repeat(4096),
        excerpt: None,
        slug: "benchmark".into(),
        tags: vec![],
        category_id: None,
        content_type: "post".into(),
        request_ip: None,
        user_agent: None,
    };
    let input = json!({"hook_name": HOOK, "data": data}).to_string();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let start = Instant::now();
    let handler = rt
        .block_on(WasmHookHandler::compile(ID, &path))
        .expect("compile fixture");
    println!("activation: {:?}", start.elapsed());
    rt.block_on(async {
        let mut samples = Vec::new();
        for i in 0..105 {
            let mut ctx = HookContext {
                hook_name: HOOK.into(),
                data: HookData::PostBeforeSave(data.clone()),
            };
            let start = Instant::now();
            handler.run(&mut ctx).await.expect("handler failed");
            let elapsed = start.elapsed();
            if i == 0 {
                println!("first handler: {elapsed:?}");
            }
            if i >= 5 {
                samples.push(elapsed);
            }
            let HookData::PostBeforeSave(result) = ctx.data else {
                panic!("wrong response")
            };
            assert_eq!(result.title, "Benchmark [Wasm Validated]");
        }
        report("handler.run", samples);
    });

    let compiled = PluginBuilder::new(&manifest)
        .with_wasi(true)
        .compile()
        .unwrap();
    let fresh = || Plugin::new_from_compiled(&compiled).unwrap();
    let mut reused = fresh();
    let expected = call(&mut reused, &input);
    assert!(expected.contains("Benchmark [Wasm Validated]"));
    measure("manifest + call", 100, &expected, || {
        call(&mut Plugin::new(&manifest, [], true).unwrap(), &input)
    });
    measure("compiled + call", 1000, &expected, || {
        call(&mut fresh(), &input)
    });
    measure("reuse + call", 1000, &expected, || {
        call(&mut reused, &input)
    });
}
