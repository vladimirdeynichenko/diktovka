use std::time::Instant;
use fxtranslate::{cache::Cache, engine::Engine, fetch::NetworkFetch, loader};
fn main() -> Result<(), String> {
    let cache = Cache::with_root("models");
    let trg = std::env::args().nth(1).unwrap_or("en".into());
    let mut legs = vec![("ru".to_string(), "en".to_string())];
    if trg != "en" { legs.push(("en".into(), trg)); }
    let mut e = vec![];
    for (a, b) in &legs {
        let f = match cache.cached_model(a, b) { Some(f) => f, None => loader::ensure_files(&NetworkFetch::new(), &cache, a, b)? };
        let t = Instant::now();
        e.push(Engine::load(&f.model, &f.src_vocab, &f.trg_vocab)?);
        println!("load {a}-{b} {:?}", t.elapsed());
    }
    for l in std::io::read_to_string(std::io::stdin()).unwrap().lines().filter(|l| !l.trim().is_empty()) {
        let t = Instant::now();
        let mut s = l.to_string();
        println!("< {l}");
        for e in &e { s = e.translate_long(&s); println!("> {s}"); }
        println!("  {:?}", t.elapsed());
    }
    Ok(())
}
