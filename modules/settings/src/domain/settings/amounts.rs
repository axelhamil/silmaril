/// Declares settings that are all numbers, each with its default value and its range, which is also a constant.
macro_rules! amounts {
    (
        $(#[$about:meta])*
        $name:ident {
            $($(#[$doc:meta])* $field:ident, $range:ident: $default:literal in $low:literal..=$high:literal;)+
        }
    ) => {
        $(#[$about])*
        #[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        #[serde(default, rename_all = "kebab-case")]
        pub struct $name {
            $($(#[$doc])* pub $field: f32,)+
        }

        impl $name {
            $(pub const $range: std::ops::RangeInclusive<f32> = $low..=$high;)+

            pub(crate) fn sanitize(&mut self) {
                $(crate::domain::settings::fix(&mut self.$field, Self::$range, $default);)+
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)+ }
            }
        }
    };
}

pub(crate) use amounts;
