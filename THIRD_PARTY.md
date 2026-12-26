# Third-party software

Isora is built with these. Each keeps its own licence; the texts are in `THIRD_PARTY_LICENSES.txt`.

- [Blood](https://github.com/anomalyco/blood) v0.0.21, compiler, standard library and `ui` packages (MIT).
- Six small parts of `engine/page` are translated from Chromium, with notices of The Chromium Authors, Google and Apple: see `engine/page/LICENSE.chromium` (BSD). Those files say so in their first lines.
- Microsoft Edge WebView2, a component of Windows that is not included here.

## Rust crates

| Crate | Version | Licence |
|---|---|---|
| [adler2](https://crates.io/crates/adler2) | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| [aligned-vec](https://crates.io/crates/aligned-vec) | 0.6.4 | MIT |
| [allocator-api2](https://crates.io/crates/allocator-api2) | 0.2.22 | MIT OR Apache-2.0 |
| [alloc-no-stdlib](https://crates.io/crates/alloc-no-stdlib) | 3.0.0 | BSD-3-Clause |
| [arrayref](https://crates.io/crates/arrayref) | 0.3.9 | BSD-2-Clause |
| [arrayvec](https://crates.io/crates/arrayvec) | 0.7.9 | MIT OR Apache-2.0 |
| [async-channel](https://crates.io/crates/async-channel) | 2.5.0 | Apache-2.0 OR MIT |
| [autocfg](https://crates.io/crates/autocfg) | 1.5.2 | Apache-2.0 OR MIT |
| [base64](https://crates.io/crates/base64) | 0.23.1 | MIT OR Apache-2.0 |
| [bitflags](https://crates.io/crates/bitflags) | 2.13.2 | MIT OR Apache-2.0 |
| [block-buffer](https://crates.io/crates/block-buffer) | 0.12.3 | MIT OR Apache-2.0 |
| [boa_ast](https://crates.io/crates/boa_ast) | 0.22.0 | Unlicense OR MIT |
| [boa_engine](https://crates.io/crates/boa_engine) | 0.22.0 | Unlicense OR MIT |
| [boa_gc](https://crates.io/crates/boa_gc) | 0.22.0 | Unlicense OR MIT |
| [boa_interner](https://crates.io/crates/boa_interner) | 0.22.0 | Unlicense OR MIT |
| [boa_macros](https://crates.io/crates/boa_macros) | 0.22.0 | Unlicense OR MIT |
| [boa_parser](https://crates.io/crates/boa_parser) | 0.22.0 | Unlicense OR MIT |
| [boa_string](https://crates.io/crates/boa_string) | 0.22.0 | Unlicense OR MIT |
| [brotli-decompressor](https://crates.io/crates/brotli-decompressor) | 6.4.2 | BSD-3-Clause/MIT |
| [bytemuck](https://crates.io/crates/bytemuck) | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| [bytemuck_derive](https://crates.io/crates/bytemuck_derive) | 1.12.1 | Zlib OR Apache-2.0 OR MIT |
| [byteorder-lite](https://crates.io/crates/byteorder-lite) | 0.1.0 | Unlicense OR MIT |
| [bytes](https://crates.io/crates/bytes) | 1.12.2 | MIT |
| [cfg-if](https://crates.io/crates/cfg-if) | 1.0.5 | MIT OR Apache-2.0 |
| [chacha20](https://crates.io/crates/chacha20) | 0.10.2 | MIT OR Apache-2.0 |
| [color_quant](https://crates.io/crates/color_quant) | 1.1.0 | MIT |
| [concurrent-queue](https://crates.io/crates/concurrent-queue) | 2.5.0 | Apache-2.0 OR MIT |
| [const-oid](https://crates.io/crates/const-oid) | 0.10.3 | Apache-2.0 OR MIT |
| [cow-utils](https://crates.io/crates/cow-utils) | 0.1.3 | MIT |
| [cpufeatures](https://crates.io/crates/cpufeatures) | 0.3.2 | MIT OR Apache-2.0 |
| [crc32fast](https://crates.io/crates/crc32fast) | 1.5.6 | MIT OR Apache-2.0 |
| [crossbeam-utils](https://crates.io/crates/crossbeam-utils) | 0.8.23 | MIT OR Apache-2.0 |
| [crypto-common](https://crates.io/crates/crypto-common) | 0.2.2 | MIT OR Apache-2.0 |
| [cssparser](https://crates.io/crates/cssparser) | 0.38.0 | MPL-2.0 |
| [cssparser-macros](https://crates.io/crates/cssparser-macros) | 0.7.1 | MPL-2.0 |
| [dashmap](https://crates.io/crates/dashmap) | 6.2.1 | MIT |
| [data-url](https://crates.io/crates/data-url) | 0.3.2 | MIT OR Apache-2.0 |
| [deranged](https://crates.io/crates/deranged) | 0.5.9 | MIT OR Apache-2.0 |
| [derive_more](https://crates.io/crates/derive_more) | 2.1.1 | MIT |
| [derive_more-impl](https://crates.io/crates/derive_more-impl) | 2.1.1 | MIT |
| [digest](https://crates.io/crates/digest) | 0.11.3 | MIT OR Apache-2.0 |
| [displaydoc](https://crates.io/crates/displaydoc) | 0.2.7 | MIT OR Apache-2.0 |
| [dtoa](https://crates.io/crates/dtoa) | 1.0.11 | MIT OR Apache-2.0 |
| [dtoa-short](https://crates.io/crates/dtoa-short) | 0.3.5 | MPL-2.0 |
| [dynify](https://crates.io/crates/dynify) | 0.1.2 | MIT OR Apache-2.0 |
| [dynify-macros](https://crates.io/crates/dynify-macros) | 0.1.2 | MIT OR Apache-2.0 |
| [ego-tree](https://crates.io/crates/ego-tree) | 0.11.1 | ISC |
| [either](https://crates.io/crates/either) | 1.19.0 | MIT OR Apache-2.0 |
| [equator](https://crates.io/crates/equator) | 0.4.2 | MIT |
| [equator-macro](https://crates.io/crates/equator-macro) | 0.4.2 | MIT |
| [equivalent](https://crates.io/crates/equivalent) | 1.0.3 | Apache-2.0 OR MIT |
| [euclid](https://crates.io/crates/euclid) | 0.22.14 | MIT OR Apache-2.0 |
| [event-listener](https://crates.io/crates/event-listener) | 5.4.2 | Apache-2.0 OR MIT |
| [event-listener-strategy](https://crates.io/crates/event-listener-strategy) | 0.5.4 | Apache-2.0 OR MIT |
| [fast-float2](https://crates.io/crates/fast-float2) | 0.2.4 | MIT OR Apache-2.0 |
| [fastrand](https://crates.io/crates/fastrand) | 2.5.0 | Apache-2.0 OR MIT |
| [fdeflate](https://crates.io/crates/fdeflate) | 0.3.7 | MIT OR Apache-2.0 |
| [fearless_simd](https://crates.io/crates/fearless_simd) | 1.4.0 | Apache-2.0 OR MIT |
| [filtra](https://crates.io/crates/filtra) | 0.1.1 | Apache-2.0 OR MIT |
| [filtra_core](https://crates.io/crates/filtra_core) | 0.1.1 | Apache-2.0 OR MIT |
| [filtra_kernels](https://crates.io/crates/filtra_kernels) | 0.1.1 | Apache-2.0 OR MIT |
| [filtra_types](https://crates.io/crates/filtra_types) | 0.1.1 | Apache-2.0 OR MIT |
| [fixedbitset](https://crates.io/crates/fixedbitset) | 0.5.9 | MIT OR Apache-2.0 |
| [flate2](https://crates.io/crates/flate2) | 1.1.11 | MIT OR Apache-2.0 |
| [float-cmp](https://crates.io/crates/float-cmp) | 0.9.0 | MIT |
| [foldhash](https://crates.io/crates/foldhash) | 0.2.0 | Zlib |
| [form_urlencoded](https://crates.io/crates/form_urlencoded) | 1.2.3 | MIT OR Apache-2.0 |
| [futures-concurrency](https://crates.io/crates/futures-concurrency) | 7.7.1 | MIT OR Apache-2.0 |
| [futures-core](https://crates.io/crates/futures-core) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-io](https://crates.io/crates/futures-io) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-lite](https://crates.io/crates/futures-lite) | 2.7.0 | Apache-2.0 OR MIT |
| [getopts](https://crates.io/crates/getopts) | 0.2.24 | MIT OR Apache-2.0 |
| [getrandom](https://crates.io/crates/getrandom) | 0.4.4 | MIT OR Apache-2.0 |
| [getrandom](https://crates.io/crates/getrandom) | 0.3.4 | MIT OR Apache-2.0 |
| [gif](https://crates.io/crates/gif) | 0.14.2 | MIT OR Apache-2.0 |
| [hashbrown](https://crates.io/crates/hashbrown) | 0.17.2 | MIT OR Apache-2.0 |
| [hashbrown](https://crates.io/crates/hashbrown) | 0.14.5 | MIT OR Apache-2.0 |
| [heck](https://crates.io/crates/heck) | 0.5.0 | MIT OR Apache-2.0 |
| [html5ever](https://crates.io/crates/html5ever) | 0.40.1 | MIT OR Apache-2.0 |
| [hybrid-array](https://crates.io/crates/hybrid-array) | 0.4.16 | MIT OR Apache-2.0 |
| [icu_collections](https://crates.io/crates/icu_collections) | 2.3.0 | Unicode-3.0 |
| [icu_locale_core](https://crates.io/crates/icu_locale_core) | 2.4.0 | Unicode-3.0 |
| [icu_normalizer](https://crates.io/crates/icu_normalizer) | 2.3.0 | Unicode-3.0 |
| [icu_normalizer_data](https://crates.io/crates/icu_normalizer_data) | 2.3.0 | Unicode-3.0 |
| [icu_properties](https://crates.io/crates/icu_properties) | 2.3.0 | Unicode-3.0 |
| [icu_properties_data](https://crates.io/crates/icu_properties_data) | 2.3.0 | Unicode-3.0 |
| [icu_provider](https://crates.io/crates/icu_provider) | 2.4.0 | Unicode-3.0 |
| [idna](https://crates.io/crates/idna) | 1.1.0 | MIT OR Apache-2.0 |
| [idna_adapter](https://crates.io/crates/idna_adapter) | 1.2.2 | Apache-2.0 OR MIT |
| [image](https://crates.io/crates/image) | 0.25.10 | MIT OR Apache-2.0 |
| [imagesize](https://crates.io/crates/imagesize) | 0.15.0 | MIT |
| [image-webp](https://crates.io/crates/image-webp) | 0.2.5 | MIT OR Apache-2.0 |
| [indexmap](https://crates.io/crates/indexmap) | 2.15.0 | Apache-2.0 OR MIT |
| [intrusive-collections](https://crates.io/crates/intrusive-collections) | 0.10.3 | MIT OR Apache-2.0 |
| [itertools](https://crates.io/crates/itertools) | 0.15.0 | MIT OR Apache-2.0 |
| [itoa](https://crates.io/crates/itoa) | 1.0.19 | MIT OR Apache-2.0 |
| [kurbo](https://crates.io/crates/kurbo) | 0.13.2 | Apache-2.0 OR MIT |
| [litemap](https://crates.io/crates/litemap) | 0.8.3 | Unicode-3.0 |
| [lock_api](https://crates.io/crates/lock_api) | 0.4.14 | MIT OR Apache-2.0 |
| [log](https://crates.io/crates/log) | 0.4.35 | MIT OR Apache-2.0 |
| [markup5ever](https://crates.io/crates/markup5ever) | 0.40.0 | MIT OR Apache-2.0 |
| [memchr](https://crates.io/crates/memchr) | 2.8.4 | Unlicense OR MIT |
| [miniz_oxide](https://crates.io/crates/miniz_oxide) | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| [miniz_oxide](https://crates.io/crates/miniz_oxide) | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| [moxcms](https://crates.io/crates/moxcms) | 0.8.2 | BSD-3-Clause OR Apache-2.0 |
| [new_debug_unreachable](https://crates.io/crates/new_debug_unreachable) | 1.0.6 | MIT |
| [num_enum](https://crates.io/crates/num_enum) | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| [num_enum_derive](https://crates.io/crates/num_enum_derive) | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| [num-bigint](https://crates.io/crates/num-bigint) | 0.5.1 | MIT OR Apache-2.0 |
| [num-conv](https://crates.io/crates/num-conv) | 0.2.2 | MIT OR Apache-2.0 |
| [num-integer](https://crates.io/crates/num-integer) | 0.1.47 | MIT OR Apache-2.0 |
| [num-traits](https://crates.io/crates/num-traits) | 0.2.19 | MIT OR Apache-2.0 |
| [once_cell](https://crates.io/crates/once_cell) | 1.21.4 | MIT OR Apache-2.0 |
| [oneshot](https://crates.io/crates/oneshot) | 0.2.1 | MIT OR Apache-2.0 |
| [parking](https://crates.io/crates/parking) | 2.2.1 | Apache-2.0 OR MIT |
| [parking_lot](https://crates.io/crates/parking_lot) | 0.12.5 | MIT OR Apache-2.0 |
| [parking_lot_core](https://crates.io/crates/parking_lot_core) | 0.9.12 | MIT OR Apache-2.0 |
| [pastey](https://crates.io/crates/pastey) | 0.2.3 | MIT OR Apache-2.0 |
| [percent-encoding](https://crates.io/crates/percent-encoding) | 2.3.2 | MIT OR Apache-2.0 |
| [phf](https://crates.io/crates/phf) | 0.14.0 | MIT |
| [phf_codegen](https://crates.io/crates/phf_codegen) | 0.14.0 | MIT |
| [phf_generator](https://crates.io/crates/phf_generator) | 0.14.0 | MIT |
| [phf_macros](https://crates.io/crates/phf_macros) | 0.14.0 | MIT |
| [phf_shared](https://crates.io/crates/phf_shared) | 0.14.0 | MIT |
| [pico-args](https://crates.io/crates/pico-args) | 0.5.0 | MIT |
| [pin-project](https://crates.io/crates/pin-project) | 1.2.0 | Apache-2.0 OR MIT |
| [pin-project-internal](https://crates.io/crates/pin-project-internal) | 1.2.0 | Apache-2.0 OR MIT |
| [pin-project-lite](https://crates.io/crates/pin-project-lite) | 0.2.19 | Apache-2.0 OR MIT |
| [png](https://crates.io/crates/png) | 0.18.1 | MIT OR Apache-2.0 |
| [polycool](https://crates.io/crates/polycool) | 0.4.0 | MIT OR Apache-2.0 |
| [portable-atomic](https://crates.io/crates/portable-atomic) | 1.15.0 | Apache-2.0 OR MIT |
| [potential_utf](https://crates.io/crates/potential_utf) | 0.1.6 | Unicode-3.0 |
| [powerfmt](https://crates.io/crates/powerfmt) | 0.2.1 | MIT OR Apache-2.0 |
| [precomputed-hash](https://crates.io/crates/precomputed-hash) | 0.1.1 | MIT |
| [proc-macro2](https://crates.io/crates/proc-macro2) | 1.0.107 | MIT OR Apache-2.0 |
| [proc-macro-crate](https://crates.io/crates/proc-macro-crate) | 3.5.0 | MIT OR Apache-2.0 |
| [pxfm](https://crates.io/crates/pxfm) | 0.2.3 | BSD-3-Clause OR Apache-2.0 |
| [quick-error](https://crates.io/crates/quick-error) | 2.0.1 | MIT/Apache-2.0 |
| [quote](https://crates.io/crates/quote) | 1.0.47 | MIT OR Apache-2.0 |
| [rand](https://crates.io/crates/rand) | 0.10.5 | MIT OR Apache-2.0 |
| [rand_core](https://crates.io/crates/rand_core) | 0.10.1 | MIT OR Apache-2.0 |
| [regress](https://crates.io/crates/regress) | 0.12.0 | MIT OR Apache-2.0 |
| [resvg](https://crates.io/crates/resvg) | 0.51.0 | Apache-2.0 OR MIT |
| [rgb](https://crates.io/crates/rgb) | 0.8.53 | MIT |
| [roxmltree](https://crates.io/crates/roxmltree) | 0.21.3 | MIT OR Apache-2.0 |
| [rustc_version](https://crates.io/crates/rustc_version) | 0.4.1 | MIT OR Apache-2.0 |
| [rustc-hash](https://crates.io/crates/rustc-hash) | 2.1.5 | Apache-2.0 OR MIT |
| [rustversion](https://crates.io/crates/rustversion) | 1.0.23 | MIT OR Apache-2.0 |
| [ryu-js](https://crates.io/crates/ryu-js) | 1.0.4 | Apache-2.0 OR BSL-1.0 |
| [scopeguard](https://crates.io/crates/scopeguard) | 1.2.0 | MIT OR Apache-2.0 |
| [scraper](https://crates.io/crates/scraper) | 0.29.0 | ISC |
| [selectors](https://crates.io/crates/selectors) | 0.41.0 | MPL-2.0 |
| [semver](https://crates.io/crates/semver) | 1.0.28 | MIT OR Apache-2.0 |
| [serde](https://crates.io/crates/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_core](https://crates.io/crates/serde_core) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive](https://crates.io/crates/serde_derive) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_json](https://crates.io/crates/serde_json) | 1.0.157 | MIT OR Apache-2.0 |
| [servo_arc](https://crates.io/crates/servo_arc) | 0.5.0 | MIT OR Apache-2.0 |
| [sha2](https://crates.io/crates/sha2) | 0.11.3 | MIT OR Apache-2.0 |
| [simd-adler32](https://crates.io/crates/simd-adler32) | 0.3.10 | MIT |
| [simplecss](https://crates.io/crates/simplecss) | 0.2.2 | Apache-2.0 OR MIT |
| [siphasher](https://crates.io/crates/siphasher) | 1.0.5 | MIT OR Apache-2.0 |
| [small_btree](https://crates.io/crates/small_btree) | 0.1.0 | Unlicense OR MIT |
| [smallvec](https://crates.io/crates/smallvec) | 1.16.7 | MIT OR Apache-2.0 |
| [stable_deref_trait](https://crates.io/crates/stable_deref_trait) | 1.2.1 | MIT OR Apache-2.0 |
| [static_assertions](https://crates.io/crates/static_assertions) | 1.1.0 | MIT OR Apache-2.0 |
| [strict-num](https://crates.io/crates/strict-num) | 0.1.1 | MIT |
| [string_cache](https://crates.io/crates/string_cache) | 0.11.0 | MIT OR Apache-2.0 |
| [string_cache_codegen](https://crates.io/crates/string_cache_codegen) | 0.11.2 | MIT OR Apache-2.0 |
| [strum](https://crates.io/crates/strum) | 0.28.0 | MIT |
| [strum_macros](https://crates.io/crates/strum_macros) | 0.28.0 | MIT |
| [svgtypes](https://crates.io/crates/svgtypes) | 0.16.2 | Apache-2.0 OR MIT |
| [syn](https://crates.io/crates/syn) | 3.0.10 | MIT OR Apache-2.0 |
| [syn](https://crates.io/crates/syn) | 2.0.119 | MIT OR Apache-2.0 |
| [synstructure](https://crates.io/crates/synstructure) | 0.14.0 | MIT |
| [tag_ptr](https://crates.io/crates/tag_ptr) | 0.1.0 | Unlicense OR MIT |
| [tap](https://crates.io/crates/tap) | 1.0.1 | MIT |
| [tendril](https://crates.io/crates/tendril) | 0.5.1 | MIT OR Apache-2.0 |
| [thin-vec](https://crates.io/crates/thin-vec) | 0.2.21 | MIT OR Apache-2.0 |
| [thiserror](https://crates.io/crates/thiserror) | 2.0.24 | MIT OR Apache-2.0 |
| [thiserror-impl](https://crates.io/crates/thiserror-impl) | 2.0.24 | MIT OR Apache-2.0 |
| [time](https://crates.io/crates/time) | 0.3.55 | MIT OR Apache-2.0 |
| [time-core](https://crates.io/crates/time-core) | 0.1.9 | MIT OR Apache-2.0 |
| [time-macros](https://crates.io/crates/time-macros) | 0.2.32 | MIT OR Apache-2.0 |
| [tiny-skia](https://crates.io/crates/tiny-skia) | 0.12.0 | BSD-3-Clause |
| [tiny-skia-path](https://crates.io/crates/tiny-skia-path) | 0.12.0 | BSD-3-Clause |
| [tinystr](https://crates.io/crates/tinystr) | 0.8.5 | Unicode-3.0 |
| [toml_datetime](https://crates.io/crates/toml_datetime) | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_edit](https://crates.io/crates/toml_edit) | 0.25.22+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_parser](https://crates.io/crates/toml_parser) | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 |
| [typenum](https://crates.io/crates/typenum) | 1.20.1 | MIT OR Apache-2.0 |
| [unicode-ident](https://crates.io/crates/unicode-ident) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [unicode-width](https://crates.io/crates/unicode-width) | 0.2.3 | MIT OR Apache-2.0 |
| [url](https://crates.io/crates/url) | 2.5.9 | MIT OR Apache-2.0 |
| [usvg](https://crates.io/crates/usvg) | 0.51.0 | Apache-2.0 OR MIT |
| [utf_types](https://crates.io/crates/utf_types) | 1.0.0 | Apache-2.0 OR MIT |
| [utf16_iter](https://crates.io/crates/utf16_iter) | 1.1.0 | Apache-2.0 OR MIT |
| [utf8_iter](https://crates.io/crates/utf8_iter) | 1.1.0 | Apache-2.0 OR MIT |
| [web_atoms](https://crates.io/crates/web_atoms) | 0.3.0 | MIT OR Apache-2.0 |
| [webview2-com](https://crates.io/crates/webview2-com) | 0.39.1 | MIT |
| [webview2-com-macros](https://crates.io/crates/webview2-com-macros) | 0.8.1 | MIT |
| [webview2-com-sys](https://crates.io/crates/webview2-com-sys) | 0.39.1 | MIT |
| [weezl](https://crates.io/crates/weezl) | 0.1.12 | MIT OR Apache-2.0 |
| [windows](https://crates.io/crates/windows) | 0.101.0 | MIT OR Apache-2.0 |
| [windows](https://crates.io/crates/windows) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-collections](https://crates.io/crates/windows-collections) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-collections](https://crates.io/crates/windows-collections) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-core](https://crates.io/crates/windows-core) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-core](https://crates.io/crates/windows-core) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-future](https://crates.io/crates/windows-future) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-future](https://crates.io/crates/windows-future) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-implement](https://crates.io/crates/windows-implement) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-implement](https://crates.io/crates/windows-implement) | 0.60.2 | MIT OR Apache-2.0 |
| [windows-interface](https://crates.io/crates/windows-interface) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-interface](https://crates.io/crates/windows-interface) | 0.59.3 | MIT OR Apache-2.0 |
| [windows-link](https://crates.io/crates/windows-link) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-link](https://crates.io/crates/windows-link) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-numerics](https://crates.io/crates/windows-numerics) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-numerics](https://crates.io/crates/windows-numerics) | 0.3.1 | MIT OR Apache-2.0 |
| [windows-reference](https://crates.io/crates/windows-reference) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-result](https://crates.io/crates/windows-result) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-result](https://crates.io/crates/windows-result) | 0.4.1 | MIT OR Apache-2.0 |
| [windows-strings](https://crates.io/crates/windows-strings) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-strings](https://crates.io/crates/windows-strings) | 0.5.1 | MIT OR Apache-2.0 |
| [windows-threading](https://crates.io/crates/windows-threading) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-threading](https://crates.io/crates/windows-threading) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-time](https://crates.io/crates/windows-time) | 0.101.0 | MIT OR Apache-2.0 |
| [winnow](https://crates.io/crates/winnow) | 1.0.5 | MIT |
| [write16](https://crates.io/crates/write16) | 1.0.0 | Apache-2.0 OR MIT |
| [writeable](https://crates.io/crates/writeable) | 0.6.4 | Unicode-3.0 |
| [wuff](https://crates.io/crates/wuff) | 0.2.10 | MIT |
| [yoke](https://crates.io/crates/yoke) | 0.8.4 | Unicode-3.0 |
| [yoke-derive](https://crates.io/crates/yoke-derive) | 0.8.4 | Unicode-3.0 |
| [zerofrom](https://crates.io/crates/zerofrom) | 0.1.8 | Unicode-3.0 |
| [zerofrom-derive](https://crates.io/crates/zerofrom-derive) | 0.1.8 | Unicode-3.0 |
| [zerotrie](https://crates.io/crates/zerotrie) | 0.2.5 | Unicode-3.0 |
| [zerovec](https://crates.io/crates/zerovec) | 0.11.9 | Unicode-3.0 |
| [zerovec-derive](https://crates.io/crates/zerovec-derive) | 0.11.7 | Unicode-3.0 |
| [zlib-rs](https://crates.io/crates/zlib-rs) | 0.6.10 | Zlib |
| [zmij](https://crates.io/crates/zmij) | 1.0.23 | MIT |
| [zune-core](https://crates.io/crates/zune-core) | 0.5.6 | MIT OR Apache-2.0 OR Zlib |
| [zune-jpeg](https://crates.io/crates/zune-jpeg) | 0.5.19 | MIT OR Apache-2.0 OR Zlib |
