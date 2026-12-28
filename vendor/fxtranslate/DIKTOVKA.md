fxtranslate 0.5.1 from crates.io (MPL-2.0), changed for Diktovka:
- src/gemmology_shim.cpp: _aligned_malloc/_aligned_free on Windows, which has no aligned_alloc;
- build.rs: unaligned AVX moves with GCC for Windows (GCC bug 54412), static libstdc++;
- examples and tests removed.
- aarch64 uses the baseline NEON kernel instead of i8mm, which Apple M1 lacks.
- src/remote.rs: models and their list come from github.com/vladimirdeynichenko/diktovka-models, not from Firefox servers.
