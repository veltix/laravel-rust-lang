//! CLDR data for the `icu_experimental` formatters, baked with only the markers this crate uses.

/// A data provider for the `_unstable` constructors of `icu_experimental`.
#[derive(Debug)]
pub(super) struct Data;

extern crate alloc;

#[allow(unused_imports)]
const _: () = {
    use icu_experimental_data::*;
    // The baked data names its types through an `icu` crate.
    mod icu {
        pub use icu_decimal as decimal;
        pub use icu_experimental as experimental;
    }
    make_provider!(Data);
    __impl_decimal_percent_v1!(Data);
};
